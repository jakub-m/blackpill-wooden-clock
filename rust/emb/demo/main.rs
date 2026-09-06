//! This is a demo of all the capabilities of the board.
//!
//! # Tested
//! - Humidity
//! - OLED display
//! - Setting RTC
//! - Temperature
//! - Encoder knob
//!
//! # Missing essentials
//! - Setting alarm in RTC
//! - Audio, any sound
//! - Battery wake up
//! - Storing settings in EEPROM
//! - Wake-on-knob
//!
//! ## Missing extras
//! - Composable code
//! - Fluent update of the screen on encoder
//! - Navigable menu
//! - Battery estimate
//! - Battery level measurement
//! - Battery unplug detection
//! - Volume control
//! - Display brightness control
//! - Dynamic power on and off of the peripherals
//! - Power on self test
//! - Display log
//! - Register temp, humid, pressure, over time
//! - DMA for SPI (display) and I2C (env. sensor)

#![no_std]
#![no_main]

use core::cell::Cell;

use defmt::*;
use defmt_rtt as _;
use display_interface_spi::SPIInterfaceNoCS;
use embassy_executor::Spawner;
use embassy_futures::join::join;
use embassy_futures::select::{select, Either};
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::interrupt::typelevel;
use embassy_stm32::time::Hertz;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyleBuilder},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};
use panic_probe as _;
use ssd1309::{prelude::*, Builder};

use defmt::debug;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::Config;
use embassy_time::{Delay, Timer};
use heapless::String;
use ufmt::{self, uwrite};

mod environ_sensor;
use environ_sensor::*;
mod rtc;
use embassy_stm32::gpio::{Input, Pull};
use rtc::*;
//use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(struct Irqs {
    // This is needed for RTC.
    EXTI0 => InterruptHandler<typelevel::EXTI0>;
    // This is needed for encoder.
    // CLK is on PB7 (EXTI line 7) and the reset button on PB5 (EXTI line 5). On
    // STM32F1 lines 5..=9 are multiplexed onto the single EXTI9_5 NVIC vector, so
    // one handler binding covers both.
    EXTI9_5 => InterruptHandler<typelevel::EXTI9_5>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    debug!("hello");

    let mut config = Config::default();
    {
        use embassy_stm32::rcc::*;
        config.rcc.sys = Sysclk::HSI;
    }
    let p = embassy_stm32::init(config);

    // OLED initialization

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

    display.flush().unwrap();
    debug!("entering blink loop");

    // humidity reader part

    // PA2 LOW powers the humidity module.
    let _env_sensor_enable = Output::new(p.PA2, Level::Low, Speed::Low);

    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = Hertz(100_000);
    debug!("initialise i2c");
    let mut i2c = I2c::new_blocking(p.I2C2, p.PB10, p.PB11, i2c_config);

    let env_sensor_init_succeeded: bool;
    if let Err(e) = aht20_init(&mut i2c).await {
        error!("aht20 init failed: {}", e);
        env_sensor_init_succeeded = false;
    } else {
        debug!("ht20 init succeeded");
        env_sensor_init_succeeded = true;
    }

    // Pressure sensor shares the same bus; keep it optional so a missing or
    // unpopulated part does not stop the rest of the demo.
    let bmp280 = match bmp280_init(&mut i2c) {
        Ok(dev) => {
            debug!("bmp280 init succeeded at addr {:#x}", dev.addr());
            Some(dev)
        }
        Err(e) => {
            error!("bmp280 init failed: {}", e);
            None
        }
    };

    // RTC part

    let initial = rtc::DateTime {
        year: 26,
        month: 5,
        day: 23,
        weekday: 6,
        hour: 23,
        minute: 35,
        second: 0,
    };
    match ds3231_set_time(&mut i2c, &initial) {
        Ok(()) => info!("Time set"),
        Err(e) => error!("Failed to set time: {:?}", e),
    }

    // Encoder part
    let mut encoder_clk = ExtiInput::new(p.PB7, p.EXTI7, Pull::Up, Irqs);
    let encoder_dt = Input::new(p.PB6, Pull::Up);
    let mut encoder_butt = ExtiInput::new(p.PB5, p.EXTI5, Pull::Up, Irqs);

    let count: Cell<i32> = Cell::new(0);
    let encoder_fut = async {
        loop {
            match select(
                encoder_clk.wait_for_falling_edge(),
                encoder_butt.wait_for_falling_edge(),
            )
            .await
            {
                Either::First(()) => {
                    if encoder_dt.is_high() {
                        count.set(count.get() + 1);
                    } else {
                        count.set(count.get() - 1);
                    }
                    info!("count = {}", count.get());
                }
                Either::Second(()) => {
                    count.set(0);
                    info!("count reset = {}", count.get());
                }
            }
        }
    };

    let sensor_fut = async {
        if env_sensor_init_succeeded {
            let mut string_buf = String::<30>::new();
            debug!("loop on readings");
            loop {
                debug!("read time");
                display.clear();

                string_buf.clear();
                if let Ok(_) = uwrite!(string_buf, "count={}", count.get()) {
                    Text::with_baseline(
                        &string_buf,
                        Point::new(0, 16 * 3),
                        text_style,
                        Baseline::Top,
                    )
                    .draw(&mut display)
                    .unwrap();
                }

                match ds3231_read_time(&mut i2c) {
                    Ok(d) => {
                        debug!("TIME={:02}:{:02}:{:02}", d.hour, d.minute, d.second);
                        string_buf.clear();
                        if let Ok(_) = uwrite!(string_buf, "{}:{}:{}", d.hour, d.minute, d.second,)
                        {
                            Text::with_baseline(
                                &string_buf,
                                Point::new(0, 16 * 2),
                                text_style,
                                Baseline::Top,
                            )
                            .draw(&mut display)
                            .unwrap();
                        } else {
                            error!("failed to format time");
                        }
                    }
                    Err(_) => error!("failed to read time"),
                }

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
                        Text::with_baseline(
                            &string_buf,
                            Point::new(0, 16 * 1),
                            text_style,
                            Baseline::Top,
                        )
                        .draw(&mut display)
                        .unwrap();
                    }
                    Err(e) => error!("aht20 read failed: {}", e),
                }

                if let Some(dev) = &bmp280 {
                    match bmp280_read(&mut i2c, dev).await {
                        Ok(pressure_pa) => {
                            info!("P= {} Pa", pressure_pa);
                            string_buf.clear();
                            let _ = uwrite!(
                                string_buf,
                                "P= {} hPa",
                                ufloat::Uf32(pressure_pa / 100.0, 1)
                            );
                            Text::with_baseline(
                                &string_buf,
                                Point::new(0, 16 * 0),
                                text_style,
                                Baseline::Top,
                            )
                            .draw(&mut display)
                            .unwrap();
                        }
                        Err(e) => error!("bmp280 read failed: {}", e),
                    }
                }

                display.flush().unwrap();
                Timer::after_millis(900).await; // meh this sucks
            }
        } else {
            debug!("loop");
            loop {
                Timer::after_secs(1).await;
            }
        }
    };
    join(sensor_fut, encoder_fut).await;

    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}
