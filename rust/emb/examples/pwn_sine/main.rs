//! Drive PA10 and PB15 as plain GPIOs through a fixed sequence of states, to
//! check the wiring of the two transistors.
//!
//! PA10 is active low, PB15 is active high.

#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let peri = embassy_stm32::init(Default::default());
    info!("pwn_sine: GPIO test PA10 / PB15");

    // Start inactive, so no transistor turns on before the sequence.
    let mut a10 = Output::new(peri.PA10, Level::High, Speed::Low);
    let mut b15 = Output::new(peri.PB15, Level::Low, Speed::Low);

    // Shows on the board that the firmware has started. The PC13 LED is
    // active low.
    let mut led = Output::new(peri.PC13, Level::High, Speed::Low);
    for _ in 0..4 {
        led.set_low();
        Timer::after_millis(500).await;
        led.set_high();
        Timer::after_millis(500).await;
    }

    // (a10 active, b15 active)
    let sequence = [
        (false, false),
        (true, false),
        (false, false),
        (false, true),
        (false, false),
    ];

    for (a10_active, b15_active) in sequence {
        info!("now a10 active: {}, b15 active: {}", a10_active, b15_active);
        Timer::after_secs(1).await;
        a10.set_level(if a10_active { Level::Low } else { Level::High });
        b15.set_level(if b15_active { Level::High } else { Level::Low });
        info!(
            "DONE a10 active: {}, b15 active: {}",
            a10_active, b15_active
        );
        Timer::after_secs(1).await;
    }

    for _ in 0..2 {
        led.set_low();
        Timer::after_millis(500).await;
        led.set_high();
        Timer::after_millis(500).await;
    }

    info!("done");
    loop {
        Timer::after_secs(1).await;
    }
}
