//! Complementary PWM on TIM1 CH3 (PA10) / CH3N (PB15), with DMA feeding the
//! compare register, so the pulse width changes every period without CPU
//! work.
//!
//! PA10 is active low, PB15 is active high. There is [DEAD_TIME_US] between
//! them.
//!
//! The PA10 pulse width steps through 1, 2, 3, ..., 10 µs, one width per PWM
//! period, and then starts again. The period is fixed, so PB15 gets the rest
//! of the period minus the two dead times.
//!
//! On each update event (start of a PWM period) the TIM1_UP DMA request copies
//! the next sample into CCR3. The DMA runs in circular mode, so it loops over
//! `SAMPLES` forever. CCR3 is preloaded, so the new value takes effect at the
//! start of the next period and pulses are never cut in the middle.

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, OutputType, Speed};
use embassy_stm32::pac;
use embassy_stm32::rcc::*;
use embassy_stm32::time::{hz, mhz};
use embassy_stm32::timer::complementary_pwm::{
    ComplementaryPwm, ComplementaryPwmPin, IdlePolarity, Ossi,
};
use embassy_stm32::timer::low_level::{CountingMode, OutputPolarity};
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::Channel;
use embassy_stm32::timer::UpDma;
use embassy_stm32::{bind_interrupts, dma, peripherals};
use embassy_time::{Duration, Instant, Timer};
use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(struct Irqs {
    DMA1_CHANNEL5 => dma::InterruptHandler<peripherals::DMA1_CH5>;
});

const CPU_HZ: u32 = 72_000_000;
const CYCLES_PER_US: u32 = CPU_HZ / 1_000_000;

/// Gap between CH3 and CH3N, so a bridge driven by them never has both
/// transistors enabled at once.
const DEAD_TIME_US: u32 = 2;

/// set_dead_time() counts CPU cycles. 144 is above 127, so embassy uses the
/// DTG "64 + n, step 2" range, which still gives 144 exactly.
const DEAD_TIME_CYCLES: u16 = (DEAD_TIME_US * CYCLES_PER_US) as u16;

const N_SAMPLES: usize = 4;
const MAX_WIDTH_US: u32 = 10 as u32;

/// The period must hold the widest CH3 pulse, both dead times and a CH3N
/// pulse. Same split as before: two halves of max width plus dead time.
/// 24 µs = 1728 cycles, fits into ARR with no prescaler.
const PERIOD_CYCLES: u32 = 2 * (MAX_WIDTH_US + DEAD_TIME_US) * CYCLES_PER_US;

/// CCR3 for CH3 pulse widths of 1, 2, ..., 10 µs.
///
/// Dead time delays the rising edge of CH3 (the start of its enabled time),
/// so it is added to each value to keep the visible pulse at the intended
/// width. CH3N is enabled for `PERIOD_CYCLES - value - DEAD_TIME_CYCLES`,
/// which must stay above zero.
static SAMPLES: [u16; N_SAMPLES] = {
    let mut s = [0u16; N_SAMPLES];
    // set width in us
    s = [1, 5, 1, 10];
    let mut i = 0;
    while i < N_SAMPLES {
        // translate the samples from us to cycles
        s[i] = ((s[i] as u32) * CYCLES_PER_US) as u16 + DEAD_TIME_CYCLES;
        core::assert!(((s[i] + DEAD_TIME_CYCLES) as u32) < PERIOD_CYCLES);
        i += 1;
    }
    s
};

/// Clock the STM32F103 at its 72 MHz maximum off the 8 MHz HSE crystal.
///
/// APB2 (TIM1) stays at the full 72 MHz, so the timer's input clock is the
/// CPU clock.
fn max_clock_config() -> embassy_stm32::Config {
    let mut config = embassy_stm32::Config::default();
    config.rcc.hse = Some(Hse {
        freq: mhz(8),
        mode: HseMode::Oscillator,
    });
    config.rcc.pll = Some(Pll {
        src: PllSource::HSE,
        prediv: PllPreDiv::DIV1,
        mul: PllMul::MUL9,
    });
    config.rcc.sys = Sysclk::PLL1_P;
    config.rcc.ahb_pre = AHBPrescaler::DIV1;
    config.rcc.apb1_pre = APBPrescaler::DIV2;
    config.rcc.apb2_pre = APBPrescaler::DIV1;
    config
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let peri = embassy_stm32::init(max_clock_config());
    info!("pwn_sine: TIM1 CH3 (PA10) / CH3N (PB15), DMA1_CH5 on TIM1_UP");
    for (i, s) in SAMPLES.iter().enumerate() {
        info!("sample {} {}", i, s);
    }

    // Shows on the board that the firmware has started. The PC13 LED is
    // active low, so Level::High keeps it off.
    {
        let mut led = Output::new(peri.PC13, Level::High, Speed::Low);
        for _ in 0..3 {
            led.set_low();
            Timer::after_millis(500).await;
            led.set_high();
            Timer::after_millis(500).await;
        }
    }

    let ch3 = PwmPin::new(peri.PA10, OutputType::PushPull);
    let ch3n = ComplementaryPwmPin::new(peri.PB15, OutputType::PushPull);

    let mut pwm = ComplementaryPwm::new(
        peri.TIM1,
        None,
        None,
        None,
        None,
        Some(ch3),
        Some(ch3n),
        None,
        None,
        hz(CPU_HZ / PERIOD_CYCLES),
        CountingMode::EdgeAlignedUp,
    );

    // Convention: CH3 is "enabled" when low, CH3N is "enabled" when high. The
    // two transistors must never be enabled at the same time.
    //
    // The dead-time generator keeps the two internal "active" signals apart,
    // and the polarity bits only map "active" to a pin level. So with "active"
    // equal to "enabled" on both pins, dead time also keeps the pins apart.
    // Set before pwm.enable(), so the pins never show the wrong level.
    pwm.set_main_polarity(Channel::Ch3, OutputPolarity::ActiveLow);
    pwm.set_complementary_polarity(Channel::Ch3, OutputPolarity::ActiveHigh);
    pwm.set_dead_time(DEAD_TIME_CYCLES);

    // While MOE = 0 the default (OSSI = 0) leaves both pins floating, so the
    // transistors could switch on. Drive them to the disabled levels instead:
    // OIS3 = 1 (CH3 high), OIS3N = 0 (CH3N low). OisActive sets exactly that.
    pwm.set_off_state_selection_idle(Ossi::IDLE_LEVEL);
    pwm.set_output_idle_state(&[Channel::Ch3], IdlePolarity::OisActive);

    // The timing above assumes one timer tick is one CPU cycle, so check that
    // embassy chose PSC = 0 and ARR = PERIOD_CYCLES - 1.
    let max = pwm.get_max_duty();
    info!(
        "ARR {}, PSC {}, DTG {}",
        pac::TIM1.arr().read().arr(),
        pac::TIM1.psc().read(),
        pac::TIM1.bdtr().read().dtg()
    );
    defmt::assert!(max == PERIOD_CYCLES);

    // The first period runs before the first DMA request, so start it with a
    // valid sample too.
    pwm.set_duty(Channel::Ch3, SAMPLES[0] as u32);

    // ComplementaryPwm::waveform() is one-shot, so set up the circular
    // transfer to CCR3 directly. In circular mode the DMA restarts from the
    // first sample in hardware, with no gap between loops. TIM1_UP is
    // hard-wired to DMA1 channel 5 on the F103.
    let request = peri.DMA1_CH5.request();
    let mut dma_ch = dma::Channel::new(peri.DMA1_CH5, Irqs);
    let mut options = dma::TransferOptions::default();
    options.circular = true;
    // The transfer never ends, so a complete interrupt would only fire once
    // per loop and wake nobody.
    options.complete_transfer_ir = false;
    // Safety: SAMPLES is 'static and CCR3 is a valid 16-bit register. The
    // transfer lives until the end of main, which never returns.
    let _transfer = unsafe {
        dma_ch.write(
            request,
            &SAMPLES,
            pac::TIM1.ccr(Channel::Ch3.index()).as_ptr() as *mut u16,
            options,
        )
    };
    pac::TIM1.dier().modify(|w| w.set_ude(true));

    pwm.enable(Channel::Ch3);
    info!("output on");

    // Dropping the transfer would stop the DMA, so keep main alive.
    //
    // A single NDT read once per second aliases with the 240 µs sequence, so
    // busy-poll NDT for a short window instead. With one DMA step per 24 µs
    // period, ~1 ms gives ~41 changes and every NDT value 1..=10 is seen.
    loop {
        Timer::after_millis(1234).await;

        let mut changes = 0u32;
        let mut seen_mask = 0u16;
        let mut last = pac::DMA1.ch(4).ndtr().read().ndt();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(1) {
            let ndt = pac::DMA1.ch(4).ndtr().read().ndt();
            if ndt != last {
                changes += 1;
                last = ndt;
            }
            seen_mask |= 1 << ndt;
        }
        let elapsed_us = start.elapsed().as_micros();

        info!(
            "NDT changes {} in {} us (expect ~{}), NDT seen {=u16:b}, UDE {}, EN {}",
            changes,
            elapsed_us,
            elapsed_us as u32 * CYCLES_PER_US / PERIOD_CYCLES,
            seen_mask,
            pac::TIM1.dier().read().ude(),
            pac::DMA1.ch(4).cr().read().en()
        );
    }
}
