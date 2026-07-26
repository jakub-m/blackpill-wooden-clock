//! For default 8Mhz clock, for 800kHz PWM, max duty is 10

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::OutputType;
use embassy_stm32::rcc::*;
use embassy_stm32::time::{khz, mhz};
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::Channel;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

/// Clock the STM32F103 at its 72 MHz maximum off the 8 MHz HSE crystal.
///
/// APB1 has a 36 MHz ceiling so it must run at /2, but APB2 (where TIM1 sits)
/// stays at the full 72 MHz, giving the PWM its finest timer-tick resolution.
fn max_clock_config() -> embassy_stm32::Config {
    let mut config = embassy_stm32::Config::default();
    // Oscillator drives a crystal; switch to HseMode::Bypass if the board is
    // fed an external clock signal instead. With no crystal at all, drop the
    // hse/sys lines and PLL off HSI (PllSource::HSI, MUL16) for 64 MHz max.
    config.rcc.hse = Some(Hse {
        freq: mhz(8),
        mode: HseMode::Oscillator,
    });
    config.rcc.pll = Some(Pll {
        src: PllSource::HSE,
        prediv: PllPreDiv::DIV1,
        mul: PllMul::MUL9, // 8 MHz * 9 = 72 MHz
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
    info!("complementary timer demo: TIM1 CH3 / CH3N");

    // TIM1 is the only advanced-control timer on the STM32F103, so it is the
    // one that can drive a complementary output pair. On the default (no AFIO
    // remap) mapping CH3 is PA10 and its inverted output CH3N is PB15.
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
        mhz(1),
        CountingMode::EdgeAlignedUp,
    );

    pwm.set_dead_time(1);

    let max = pwm.get_max_duty();
    pwm.enable(Channel::Ch3);

    info!("max duty {}", max);
    pwm.set_duty(Channel::Ch3, max / 2);
    loop {
        Timer::after_millis(100).await;
    }
}
