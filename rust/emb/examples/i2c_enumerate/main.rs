#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_stm32::time::Hertz;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

// Names for the devices used in this project, so the log is easier to read.
fn known_device(addr: u8) -> &'static str {
    match addr {
        0x38 => "AHT20",
        0x3C | 0x3D => "SSD1306 OLED",
        0x50..=0x57 => "AT24C32 EEPROM",
        0x68 => "DS3231 RTC",
        0x76 | 0x77 => "BMP280",
        _ => "unknown",
    }
}

fn scan(i2c: &mut I2c<'static, Blocking, Master>, bus: &str) -> u32 {
    info!("{}: scanning 0x08..0x77", bus);
    let mut found = 0;
    // 7-bit addressable range; 0x00..0x07 and 0x78..0x7F are reserved.
    for addr in 0x08u8..=0x77 {
        // A 1-byte read either ACKs (device present) or NACKs (nothing there).
        // A read is used instead of a write so no device register is changed.
        let mut buf = [0u8; 1];
        match i2c.blocking_read(addr, &mut buf) {
            Ok(()) => {
                info!("{}: probe 0x{=u8:02X}: FOUND ({})", bus, addr, known_device(addr));
                found += 1;
            }
            Err(e) => info!("{}: probe 0x{=u8:02X}: {}", bus, addr, e),
        }
    }
    info!("{}: scan done, {} device(s) found", bus, found);
    found
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("I2C enumerate example starting");

    // Blue Pill onboard LED on PC13 is active-low: drive LOW to light it.
    let mut led = Output::new(p.PC13, Level::High, Speed::Low);

    let _pa2 = Output::new(p.PA2, Level::Low, Speed::Low); // power for the connected device

    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = Hertz(100_000);
    // Scan both buses: the RTC/EEPROM module is on I2C1, the AHT20 on I2C2.
    let mut i2c1 = I2c::new_blocking(p.I2C1, p.PB6, p.PB7, i2c_config);
    let mut i2c2 = I2c::new_blocking(p.I2C2, p.PB10, p.PB11, i2c_config);

    // Scan again periodically so devices can be connected while it runs.
    loop {
        let found = scan(&mut i2c1, "I2C1") + scan(&mut i2c2, "I2C2");
        if found > 0 {
            led.set_low();
        } else {
            led.set_high();
        }
        Timer::after_secs(5).await;
    }
}
