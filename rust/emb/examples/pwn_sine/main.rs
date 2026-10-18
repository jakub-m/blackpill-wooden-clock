//! Play a waveform from memory on TIM1 CH3 / CH3N, with DMA feeding the
//! compare register.
//!
//! Each sample in [SAMPLES] is the number of CPU cycles the output stays high
//! (1) in one PWM period. For the rest of the period the output is low (0).
//! TIM1 runs at the CPU clock (72 MHz), so one timer tick is one CPU cycle.
//!
//! On each update event (start of a PWM period) the TIM1_UP DMA request copies
//! the next sample into CCR3. The DMA runs in circular mode, so it loops over
//! [SAMPLES] forever without CPU work. CCR3 is preloaded, so the new value takes effect
//! at the start of the next period and pulses are never cut in the middle.

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::OutputType;
use embassy_stm32::rcc::*;
use embassy_stm32::time::{hz, mhz};
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::{Channel, UpDma};
use embassy_stm32::{bind_interrupts, dma, pac, peripherals};
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(struct Irqs {
    DMA1_CHANNEL5 => dma::InterruptHandler<peripherals::DMA1_CH5>;
});

const CPU_HZ: u32 = 72_000_000;

/// Length of one PWM period (one sample slot) in CPU cycles. It must be
/// larger than the longest sample, else the output never goes low. It must
/// also leave enough time for the DMA to write CCR3 before the next update.
const PERIOD_CYCLES: u32 = 40;

/// Gap between CH3 and CH3N edges, so a bridge driven by them never has both
/// sides on at once. Values below 128 are counted in timer ticks, that is in
/// CPU cycles.
const DEAD_TIME_CYCLES: u16 = 2;

const N_SAMPLES: usize = 20;

/// High time of CH3 in each period in CPU cycles: 1, 2, 3, ..., 20.
/// Placeholder waveform until the sine table is ready.
///
/// Dead time delays the rising edge of CH3, so it is added to each value to
/// keep the visible CH3 pulse at the intended width. CH3N stays high for
/// `PERIOD_CYCLES - value - DEAD_TIME_CYCLES`, which must stay above zero.
static SAMPLES: [u16; N_SAMPLES] = {
    let mut s = [0u16; N_SAMPLES];
    let mut i = 0;
    while i < N_SAMPLES {
        s[i] = (i + 1) as u16 + DEAD_TIME_CYCLES;
        core::assert!((s[i] + DEAD_TIME_CYCLES) < PERIOD_CYCLES as u16);
        i += 1;
    }
    s
};

/// Clock the STM32F103 at its 72 MHz maximum off the 8 MHz HSE crystal.
///
/// APB2 (TIM1) stays at the full 72 MHz, so one timer tick is one CPU cycle.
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

    pwm.set_dead_time(DEAD_TIME_CYCLES);

    let max = pwm.get_max_duty();
    info!("period {} cycles, max duty {}", PERIOD_CYCLES, max);
    defmt::assert!(max == PERIOD_CYCLES);

    pwm.set_duty(Channel::Ch3, 0);
    pwm.enable(Channel::Ch3);

    // ComplementaryPwm has no ring-buffer helper (only SimplePwm has one), so
    // set up the circular transfer to CCR3 directly. In circular mode the DMA
    // restarts from the first sample in hardware, with no gap between loops.
    // TIM1_UP is hard-wired to DMA1 channel 5 on the F103.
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

    // Turn the output off and on again, e.g. to mute it.
    //
    // The DMA channel itself stays enabled: it only moves when TIM1 asks, so
    // gating the requests pauses it and keeps its position in SAMPLES.
    // Disabling the channel (EN) instead would lose that position.
    {
        // Off. MOE first, so the pins go to their idle levels at once and do
        // not freeze in the middle of a pulse when the counter stops.
        pwm.set_master_output_enable(false);
        pac::TIM1.cr1().modify(|w| w.set_cen(false));
        // With the counter stopped there are no update events anyway. Clear
        // UDE too, so a software update (EGR.UG) cannot move the DMA either.
        pac::TIM1.dier().modify(|w| w.set_ude(false));
        info!("output off");

        Timer::after_millis(500).await;

        // On, in reverse order: the DMA must listen before the counter runs,
        // and the pins come back only when the waveform is running again.
        pac::TIM1.dier().modify(|w| w.set_ude(true));
        pac::TIM1.cr1().modify(|w| w.set_cen(true));
        pwm.set_master_output_enable(true);
        info!("output on");
    }

    // Dropping the transfer would stop the DMA, so keep main alive.
    loop {
        Timer::after_secs(1).await;
    }
}
