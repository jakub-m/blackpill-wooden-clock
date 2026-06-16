#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::OutputType;
use embassy_stm32::time::khz;
use embassy_stm32::timer::complementary_pwm::{ComplementaryPwm, ComplementaryPwmPin};
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::PwmPin;
use embassy_stm32::timer::Channel;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("complementary timer demo: TIM1 CH3 / CH3N");

    // TIM1 is the only advanced-control timer on the STM32F103, so it is the
    // one that can drive a complementary output pair. On the default (no AFIO
    // remap) mapping CH3 is PA10 and its inverted output CH3N is PB15.
    let ch3 = PwmPin::new(p.PA10, OutputType::PushPull);
    let ch3n = ComplementaryPwmPin::new(p.PB15, OutputType::PushPull);

    let mut pwm = ComplementaryPwm::new(
        p.TIM1,
        None,
        None,
        None,
        None,
        Some(ch3),
        Some(ch3n),
        None,
        None,
        khz(10),
        CountingMode::EdgeAlignedUp,
    );

    // Insert dead time between CH1 going low and CH1N going high (and vice
    // versa) so a half-bridge driven by these pins never shoots through. The
    // value is in dead-time generator clock units; the driver picks the CKD
    // prescaler that best approximates it.
    pwm.set_dead_time(40);

    let max = pwm.get_max_duty();
    pwm.enable(Channel::Ch3);

    // Sweep the duty cycle so the complementary pair is easy to see on a scope:
    // CH3 follows the ramp while CH3N is its dead-time-shifted inverse.
    let mut duty = 0u32;
    let mut rising = true;
    loop {
        pwm.set_duty(Channel::Ch3, duty);
        info!("duty = {}/{}", duty, max);

        let step = max / 20;
        if rising {
            duty += step;
            if duty >= max {
                duty = max;
                rising = false;
            }
        } else {
            duty = duty.saturating_sub(step);
            if duty == 0 {
                rising = true;
            }
        }

        Timer::after_millis(100).await;
    }
}
