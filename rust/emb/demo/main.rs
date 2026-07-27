//! This is a demo of all the capabilities of the board.
//!
//! # Tested
//! - Humidity
//! - Temperature
//! - Oled display
//!
//! # Missing yet
//! - Pressure
//! - Battery wake up
//! - Battery estimate
//! - Battery level measurement
//! - Audio
//! - Encoder knob
//! - Navigable menu
//! - Setting alarm in RTC
//! - Battery unplug detection
//! - Wake-on-knob
//! - Storing settings in EEPROM
//! - Volume control
//! - Display brightness control
//! - Dynamic power on and off of the peripherals
//! - Power on self test
//! - Display log
//! - Register temp, humid, pressure, over time

#![no_std]
#![no_main]
use defmt::*;
use defmt_rtt as _;
use display_interface_spi::SPIInterfaceNoCS;
use embassy_executor::Spawner;
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_stm32::time::Hertz;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyleBuilder},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};
use panic_probe as _;
use ssd1309::{prelude::*, Builder};
use {defmt_rtt as _, panic_probe as _};

use defmt::debug;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::Config;
use embassy_time::{Delay, Timer};
use heapless::String;
use ufmt::{self, uwrite};

const AHT20_ADDR: u8 = 0x38;

// Calibrate once at startup. Bit3 of the status byte reports whether the
// sensor is calibrated; if not we issue the init command and wait for it.
async fn aht20_init(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(), embassy_stm32::i2c::Error> {
    let mut status = [0u8; 1];
    i2c.blocking_read(AHT20_ADDR, &mut status)?;
    if status[0] & 0x08 == 0 {
        i2c.blocking_write(AHT20_ADDR, &[0xBE, 0x08, 0x00])?;
        Timer::after_millis(10).await;
    }
    Ok(())
}

// Returns (temperature_celsius, humidity_percent).
async fn aht20_read(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(f32, f32), embassy_stm32::i2c::Error> {
    i2c.blocking_write(AHT20_ADDR, &[0xAC, 0x33, 0x00])?;
    // Conversion needs ~80ms; bit7 of the status byte stays high until done.
    Timer::after_millis(80).await;

    let mut d = [0u8; 7];
    i2c.blocking_read(AHT20_ADDR, &mut d)?;

    // Humidity is the top 20 bits, temperature the bottom 20, sharing d[3].
    let raw_hum = ((d[1] as u32) << 12) | ((d[2] as u32) << 4) | ((d[3] as u32) >> 4);
    let raw_tmp = (((d[3] & 0x0F) as u32) << 16) | ((d[4] as u32) << 8) | (d[5] as u32);

    let humidity_pct = raw_hum as f32 * 100.0 / 1_048_576.0;
    let temp_c = raw_tmp as f32 * 200.0 / 1_048_576.0 - 50.0;
    Ok((temp_c, humidity_pct))
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    debug!("hello");

    let mut config = Config::default();
    {
        use embassy_stm32::rcc::*;
        config.rcc.sys = Sysclk::HSI;
    }
    let p = embassy_stm32::init(config);

    // Hold the panel in reset while its supply comes up, so it never sees a
    // floating NRST during power-on. NRST PA4.
    let mut reset = Output::new(p.PA4, Level::Low, Speed::VeryHigh);

    // OLED circuit is powered by making PB0 low.
    let _oled_enable = Output::new(p.PB0, Level::Low, Speed::Low);

    let di = {
        use embassy_stm32::time::khz;

        // DC PA3
        let dc = Output::new(p.PA3, Level::Low, Speed::VeryHigh);
        let mut spi_config = embassy_stm32::spi::Config::default();
        spi_config.frequency = khz(400);
        // ssd1309 is a blocking driver, so no DMA is involved. MISO is not
        // wired: the panel is write-only, and CS is tied low on the board.
        let spi = embassy_stm32::spi::Spi::new_blocking_txonly(
            p.SPI1,     // peri
            p.PA5,      // sck
            p.PA7,      // mosi
            spi_config, // config
        );
        SPIInterfaceNoCS::new(spi, dc)
    };

    let mut delay = Delay;
    let mut display: GraphicsMode<_> = Builder::new().connect(di).into();

    display.reset(&mut reset, &mut delay).unwrap();
    debug!("display reset");
    display.init().unwrap();
    display.clear();
    display.flush().unwrap();

    display.display_on(true).unwrap();
    display.set_contrast(0xff).unwrap();
    debug!("display initialised");

    let text_style = MonoTextStyleBuilder::new()
        .font(&FONT_6X10)
        .text_color(BinaryColor::On)
        .build();

    Text::with_baseline("Hello world!", Point::zero(), text_style, Baseline::Top)
        .draw(&mut display)
        .unwrap();

    Text::with_baseline("Hello Rust!", Point::new(0, 16), text_style, Baseline::Top)
        .draw(&mut display)
        .unwrap();

    display.flush().unwrap();
    debug!("entering blink loop");

    // humidity reader part

    // PA2 LOW powers the humidity module.
    let _pa2 = Output::new(p.PA2, Level::Low, Speed::Low);

    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = Hertz(100_000);
    debug!("initialise i2c");
    let mut i2c = I2c::new_blocking(p.I2C2, p.PB10, p.PB11, i2c_config);

    let succeeded: bool;
    if let Err(e) = aht20_init(&mut i2c).await {
        error!("aht20 init failed: {}", e);
        succeeded = false;
    } else {
        debug!("ht20 init succeeded");
        succeeded = true;
    }

    let mut string_buf = String::<30>::new();

    if succeeded {
        debug!("loop on readings");
        loop {
            match aht20_read(&mut i2c).await {
                Ok((temp_c, humidity_pct)) => {
                    info!("T= {} C, H= {} %", temp_c, humidity_pct);
                    string_buf.clear();
                    let _ = uwrite!(
                        string_buf,
                        "T= {} C H= {}%",
                        ufloat::Uf32(temp_c, 1),
                        ufloat::Uf32(humidity_pct, 1)
                    );
                    display.clear();
                    Text::with_baseline(&string_buf, Point::zero(), text_style, Baseline::Top)
                        .draw(&mut display)
                        .unwrap();
                    display.flush().unwrap();
                }
                Err(e) => error!("aht20 read failed: {}", e),
            }
            Timer::after_secs(1).await;
        }
    } else {
        debug!("loop");
        loop {
            Timer::after_secs(1).await;
        }
    };

    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}
