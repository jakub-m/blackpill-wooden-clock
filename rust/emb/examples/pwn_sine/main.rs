//! Play a [SINE_HZ] sine on TIM1 CH3 (PA10) / CH3N (PB15) as a 1-bit
//! sigma-delta stream, with the CPU feeding the compare register.
//!
//! PA10 is active low and connects the speaker to VCC. PB15 is active high and
//! connects it to GND. There is [DEAD_TIME_US] between them.
//!
//! Each PWM period is one sigma-delta bit: "1" keeps CH3 enabled for the whole
//! period, "0" keeps CH3N enabled. Consecutive equal bits give no edges, so
//! the dead time is only inserted when the bit changes. The external LC filter
//! turns the bit stream into the sine.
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
const DEAD_TIME_US: u32 = 2;

/// set_dead_time() counts CPU cycles. 144 is above 127, so embassy uses the
/// DTG "64 + n, step 2" range, which still gives 144 exactly.
const DEAD_TIME_CYCLES: u16 = (DEAD_TIME_US * CYCLES_PER_US) as u16;

const SINE_HZ: u32 = 1_000;

/// Length of one sigma-delta bit. Shorter bits push the quantization noise
/// higher, away from the audio band, but each bit change costs a dead time
/// where neither transistor conducts: at 10 µs that is up to 20% of a bit.
const PERIOD_US: u32 = 10;
const PERIOD_CYCLES: u32 = PERIOD_US * CYCLES_PER_US;

/// Bits per sine period: 100 kHz / 1 kHz = 100. The table holds exactly one
/// sine period, so it must divide evenly, or the loop would jump in phase.
const N_SAMPLES: usize = (1_000_000 / (PERIOD_US * SINE_HZ)) as usize;
const _: () = core::assert!(1_000_000 % (PERIOD_US * SINE_HZ) == 0);

/// Peak of the sine relative to full scale (100% VCC .. 100% GND). Below 1.0
/// so the modulator still toggles at the peaks instead of saturating.
const AMPLITUDE: f64 = 0.9;

/// In PWM mode 1, OCref is high while CNT < CCR3. CCR3 > ARR keeps it high
/// for the whole period (CH3 on), CCR3 = 0 keeps it low (CH3N on).
const BIT_HIGH: u16 = PERIOD_CYCLES as u16;
const BIT_LOW: u16 = 0;

/// sin() is not a const fn, so use a Taylor series. The argument stays in
/// [-π, π), where 12 terms give an error far below one sigma-delta bit.
const fn sin(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n < 12 {
        term = -term * x2 / ((2 * n) * (2 * n + 1)) as f64;
        sum += term;
        n += 1;
    }
    sum
}

/// One sine period as a first-order sigma-delta bit stream, in CCR3 values.
///
/// The modulator first runs a few sine periods without recording, so the
/// stored period starts from a settled integrator. Then the state at the end
/// of the table is close to the state at its start and the DMA loop joins
/// without a click.
static SAMPLES: [u16; N_SAMPLES] = {
    const WARMUP_PERIODS: usize = 8;
    let mut s = [BIT_LOW; N_SAMPLES];
    let mut integrator = 0.0f64;
    let mut k = 0;
    while k < (WARMUP_PERIODS + 1) * N_SAMPLES {
        let i = k % N_SAMPLES;
        // Phase runs over [-π, π) to stay in the range of sin(). The start
        // phase of a looping tone does not matter.
        let pi = core::f64::consts::PI;
        let phase = 2.0 * pi * i as f64 / N_SAMPLES as f64 - pi;
        let target = AMPLITUDE * sin(phase);
        let v = integrator + target;
        let bit = v >= 0.0;
        integrator = v - if bit { 1.0 } else { -1.0 };
        if k >= WARMUP_PERIODS * N_SAMPLES {
            s[i] = if bit { BIT_HIGH } else { BIT_LOW };
        }
        k += 1;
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
