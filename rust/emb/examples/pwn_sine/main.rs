//! Play a [SINE_HZ] sine on TIM1 CH3 (PA10) / CH3N (PB15) as sine PWM, with
//! the CPU feeding the compare register.
//!
//! PA10 is active low and connects the speaker to VCC. PB15 is active high and
//! connects it to GND. There is [DEAD_TIME_US] between them.
//!
//! Each PWM period is one sample: its width sets the mean speaker voltage over
//! that period. The external LC filter turns the pulses into the sine.
//!
//! On each update event (start of a PWM period) the TIM1_UP interrupt copies
//! the next sample from `SAMPLES` into CCR3 and wraps at the end of the table.
//! CCR3 is preloaded, so the new value takes effect at the start of the next
//! period and pulses are never cut in the middle. The interrupt only has to
//! finish within one period (10 µs = 720 cycles), so its latency does not
//! show on the output.

#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, OutputType, Speed};
use embassy_stm32::interrupt::{self, InterruptExt, Priority};
use embassy_stm32::pac;
use embassy_stm32::rcc::*;
use embassy_stm32::time::{hz, mhz};
use embassy_stm32::timer::complementary_pwm::{
    ComplementaryPwm, ComplementaryPwmPin, IdlePolarity, Ossi,
};
use embassy_stm32::timer::low_level::{CountingMode, OutputPolarity};
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::Channel;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

/// Index of the sample the next TIM1_UP interrupt writes to CCR3.
static NEXT_SAMPLE: AtomicUsize = AtomicUsize::new(0);

/// Number of TIM1_UP interrupts, so main can check that none is missed.
static UPDATE_COUNT: AtomicU32 = AtomicU32::new(0);

#[embassy_stm32::pac::interrupt]
fn TIM1_UP() {
    // UIF must be cleared, or the interrupt fires again at once. SR bits are
    // "write 0 to clear", so the read-modify-write could also clear a CCx
    // flag that sets in between; no CCx flag is used here.
    pac::TIM1.sr().modify(|w| w.set_uif(false));

    // Single core and this is the only writer, so load/store is enough. The
    // atomics are only there to share the statics safely with main.
    let i = NEXT_SAMPLE.load(Ordering::Relaxed);
    pac::TIM1
        .ccr(Channel::Ch3.index())
        .write(|w| w.set_ccr(SAMPLES[i]));
    NEXT_SAMPLE.store(
        if i + 1 == N_SAMPLES { 0 } else { i + 1 },
        Ordering::Relaxed,
    );

    UPDATE_COUNT.store(UPDATE_COUNT.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
}

const CPU_HZ: u32 = 72_000_000;
const CYCLES_PER_US: u32 = CPU_HZ / 1_000_000;

/// Gap between CH3 and CH3N, so a bridge driven by them never has both
/// transistors enabled at once.
const DEAD_TIME_US: u32 = 1;

/// set_dead_time() counts CPU cycles. 72 is below 128, so DTG holds it
/// directly in 1-cycle steps.
const DEAD_TIME_CYCLES: u16 = (DEAD_TIME_US * CYCLES_PER_US) as u16;

const SINE_HZ: u32 = 1_000;

/// Length of one sample. Each period has two edges, and each edge costs a
/// dead time where neither transistor conducts: at 10 µs that is 20% of it.
const PERIOD_US: u32 = 10;
const PERIOD_CYCLES: u32 = PERIOD_US * CYCLES_PER_US;

/// Samples per sine period: 100 kHz / 1 kHz = 100. The table holds exactly one
/// sine period, so it must divide evenly, or the loop would jump in phase.
const N_SAMPLES: usize = (1_000_000 / (PERIOD_US * SINE_HZ)) as usize;
const _: () = core::assert!(1_000_000 % (PERIOD_US * SINE_HZ) == 0);

/// One sine period in CCR3 values (0..=PERIOD_CYCLES), centered on 50% duty.
///
/// Dead time eats DEAD_TIME_CYCLES of each pulse, so values below that never
/// turn CH3 on, and values above PERIOD_CYCLES - DEAD_TIME_CYCLES never turn
/// CH3N on. The sine is flattened at its peaks there.
static SAMPLES: [u16; N_SAMPLES] = [
    360, 383, 405, 427, 450, 471, 493, 513, 533, 553, 572, 589, 606, 622, 637, 651, 664, 675, 686,
    695, 702, 709, 714, 717, 719, 720, 719, 717, 714, 709, 702, 695, 686, 675, 664, 651, 637, 622,
    606, 589, 572, 553, 533, 513, 493, 471, 450, 427, 405, 383, 360, 337, 315, 293, 270, 249, 227,
    207, 187, 167, 148, 131, 114, 98, 83, 69, 56, 45, 34, 25, 18, 11, 6, 3, 1, 0, 1, 3, 6, 11, 18,
    25, 34, 45, 56, 69, 83, 98, 114, 131, 148, 167, 187, 207, 227, 249, 270, 293, 315, 337,
];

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
    info!("pwn_sine: TIM1 CH3 (PA10) / CH3N (PB15), CCR3 from TIM1_UP interrupt");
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

    // The first period runs before the first interrupt, so start it with a
    // valid sample. The interrupt then continues from SAMPLES[1].
    pwm.set_duty(Channel::Ch3, SAMPLES[0] as u32);
    NEXT_SAMPLE.store(1, Ordering::Relaxed);

    // Highest priority, above the embassy time driver (TIM2), so a time
    // driver interrupt cannot delay the CCR3 write past the 10 µs period.
    // Clear UIF first: the update event that embassy generated in
    // ComplementaryPwm::new() left it set.
    pac::TIM1.sr().modify(|w| w.set_uif(false));
    pac::TIM1.dier().modify(|w| w.set_uie(true));
    interrupt::TIM1_UP.set_priority(Priority::P0);
    // Safety: the TIM1_UP handler above only touches TIM1 registers and
    // the atomics, so enabling it cannot break embassy's state.
    unsafe { interrupt::TIM1_UP.enable() };

    pwm.enable(Channel::Ch3);
    info!("output on");

    // The update rate is 100 kHz, so each second must count ~100_000
    // interrupts. Fewer means the interrupt is too slow or blocked.
    let mut last_count = UPDATE_COUNT.load(Ordering::Relaxed);
    loop {
        Timer::after_secs(1).await;
        let count = UPDATE_COUNT.load(Ordering::Relaxed);
        info!(
            "TIM1_UP interrupts in last second: {} (expect {})",
            count.wrapping_sub(last_count),
            CPU_HZ / PERIOD_CYCLES
        );
        last_count = count;
    }
}
