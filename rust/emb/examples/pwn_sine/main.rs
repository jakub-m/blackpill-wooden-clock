//! Play a waveform from memory on TIM1 CH3 / CH3N, with DMA feeding the
//! compare register.
//!
//! For now the DMA part is commented out: TIM1 runs a plain complementary PWM
//! that changes state every [HALF_PERIOD_MS], slow enough to see on a LED or a
//! slow probe.
//!
//! Each sample in `SAMPLES` is the number of CPU cycles the output stays high
//! (1) in one PWM period. For the rest of the period the output is low (0).
//! TIM1 runs at the CPU clock (72 MHz), so one timer tick is one CPU cycle.
//!
//! On each update event (start of a PWM period) the TIM1_UP DMA request copies
//! the next sample into CCR3. The DMA runs in circular mode, so it loops over
//! `SAMPLES` forever without CPU work. CCR3 is preloaded, so the new value takes effect
//! at the start of the next period and pulses are never cut in the middle.

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, OutputType, Speed};
use embassy_stm32::rcc::*;
use embassy_stm32::time::{hz, mhz};
use embassy_stm32::timer::complementary_pwm::{
    ComplementaryPwm, ComplementaryPwmPin, IdlePolarity, Ossi,
};
use embassy_stm32::timer::low_level::{CountingMode, OutputPolarity};
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::Channel;
// use embassy_stm32::timer::UpDma;
use embassy_stm32::pac;
// use embassy_stm32::{bind_interrupts, dma, peripherals};
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

// bind_interrupts!(struct Irqs {
//     DMA1_CHANNEL5 => dma::InterruptHandler<peripherals::DMA1_CH5>;
// });
//
// const CPU_HZ: u32 = 72_000_000;
//
// /// Length of one PWM period (one sample slot) in CPU cycles. It must be
// /// larger than the longest sample, else the output never goes low. It must
// /// also leave enough time for the DMA to write CCR3 before the next update.
// const PERIOD_CYCLES: u32 = 40;
//
// const N_SAMPLES: usize = 20;
//
// /// High time of CH3 in each period in CPU cycles: 1, 2, 3, ..., 20.
// /// Placeholder waveform until the sine table is ready.
// ///
// /// Dead time delays the rising edge of CH3, so it is added to each value to
// /// keep the visible CH3 pulse at the intended width. CH3N stays high for
// /// `PERIOD_CYCLES - value - DEAD_TIME_CYCLES`, which must stay above zero.
// static SAMPLES: [u16; N_SAMPLES] = {
//     let mut s = [0u16; N_SAMPLES];
//     let mut i = 0;
//     while i < N_SAMPLES {
//         s[i] = (i + 1) as u16 + DEAD_TIME_CYCLES;
//         core::assert!((s[i] + DEAD_TIME_CYCLES) < PERIOD_CYCLES as u16);
//         i += 1;
//     }
//     s
// };

/// Gap between CH3 and CH3N edges, so a bridge driven by them never has both
/// sides on at once. Values below 128 are counted in ticks of the timer's
/// input clock before the prescaler, that is in CPU cycles.
///
/// 1 µs at 72 MHz: long enough for the transistor to turn off, plus the
/// delay of its gate driver.
const DEAD_TIME_CYCLES: u16 = 72;

/// Time each output stays in one state. A full PWM period is twice this.
const HALF_PERIOD_MS: u32 = 10;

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
    info!("pwn_sine: TIM1 CH3 (PA10) / CH3N (PB15)");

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
        hz(1000 / (2 * HALF_PERIOD_MS)),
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

    // A 20 ms period does not fit into 16-bit ARR at 72 MHz, so embassy also
    // sets the prescaler (PSC). One timer tick is then PSC + 1 CPU cycles.
    let max = pwm.get_max_duty();
    info!(
        "ARR {}, PSC {}",
        pac::TIM1.arr().read().arr(),
        pac::TIM1.psc().read()
    );

    pwm.set_duty(Channel::Ch3, max / 2);
    pwm.enable(Channel::Ch3);

    // // ComplementaryPwm has no ring-buffer helper (only SimplePwm has one), so
    // // set up the circular transfer to CCR3 directly. In circular mode the DMA
    // // restarts from the first sample in hardware, with no gap between loops.
    // // TIM1_UP is hard-wired to DMA1 channel 5 on the F103.
    // let request = peri.DMA1_CH5.request();
    // let mut dma_ch = dma::Channel::new(peri.DMA1_CH5, Irqs);
    // let mut options = dma::TransferOptions::default();
    // options.circular = true;
    // // The transfer never ends, so a complete interrupt would only fire once
    // // per loop and wake nobody.
    // options.complete_transfer_ir = false;
    // // Safety: SAMPLES is 'static and CCR3 is a valid 16-bit register. The
    // // transfer lives until the end of main, which never returns.
    // let _transfer = unsafe {
    //     dma_ch.write(
    //         request,
    //         &SAMPLES,
    //         pac::TIM1.ccr(Channel::Ch3.index()).as_ptr() as *mut u16,
    //         options,
    //     )
    // };
    // pac::TIM1.dier().modify(|w| w.set_ude(true));

    // Turn the output off and on again, e.g. to mute it.
    //
    // With DMA: the DMA channel itself stays enabled. It only moves when TIM1
    // asks, so gating the requests pauses it and keeps its position in
    // SAMPLES. Disabling the channel (EN) instead would lose that position.
    {
        // Off. MOE first, so the pins go to their idle levels at once and do
        // not freeze in the middle of a pulse when the counter stops.
        pwm.set_master_output_enable(false);
        pac::TIM1.cr1().modify(|w| w.set_cen(false));
        // With the counter stopped there are no update events anyway. Clear
        // UDE too, so a software update (EGR.UG) cannot move the DMA either.
        // pac::TIM1.dier().modify(|w| w.set_ude(false));
        info!("output off");

        Timer::after_millis(500).await;

        // On, in reverse order: the DMA must listen before the counter runs,
        // and the pins come back only when the waveform is running again.
        // pac::TIM1.dier().modify(|w| w.set_ude(true));
        pac::TIM1.cr1().modify(|w| w.set_cen(true));
        pwm.set_master_output_enable(true);
        info!("output on");
    }

    // With DMA: dropping the transfer would stop it, so keep main alive.
    loop {
        Timer::after_secs(1).await;
    }
}
