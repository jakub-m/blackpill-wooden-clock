//! This is a demo of all the capabilities of the board.
//!
//! # Tested
//! - Humidity, temperature, pressure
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
use core::future::pending;

use defmt::*;
use defmt_rtt as _;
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

mod oled_display;
use oled_display::*;
mod environ_sensor;
use environ_sensor::*;
mod encoder;
use encoder::*;
mod rtc;
use rtc::*;

bind_interrupts!(struct Irqs {
    // This is needed for RTC.
    EXTI0 => InterruptHandler<typelevel::EXTI0>;
    // This is needed for encoder.
    // CLK is on PB7 (EXTI line 7) and the reset button on PB5 (EXTI line 5). On
    // STM32F1 lines 5..=9 are multiplexed onto the single EXTI9_5 NVIC vector, so
    // one handler binding covers both.
    EXTI9_5 => InterruptHandler<typelevel::EXTI9_5>;
});

/// Overall system status, might be displayed to the user.
#[derive(Clone, Copy)]
struct SystemStatusDeprecated {
    clock_read_failed: bool,
    humidity_read_failed: bool,
    pressure_read_failed: bool,
    dirty: bool,
}

impl Default for SystemStatusDeprecated {
    fn default() -> Self {
        Self {
            clock_read_failed: false,
            humidity_read_failed: false,
            pressure_read_failed: false,
            dirty: false,
        }
    }
}

impl SystemStatusDeprecated {
    fn set_clock_read_failed(mut self) -> Self {
        self.clock_read_failed = true;
        self.dirty = true;
        self
    }
    fn set_humidity_read_failed(mut self) -> Self {
        self.humidity_read_failed = true;
        self.dirty = true;
        self
    }
    fn set_pressure_read_failed(mut self) -> Self {
        self.pressure_read_failed = true;
        self.dirty = true;
        self
    }
    fn clean(&mut self) {
        self.dirty = true
    }
}

struct SystemState {
    humidity_pct: Cell<f32>,
    pressure_pa: Cell<f32>,
    temp_c: Cell<f32>,
    time: Cell<DateTime>,
    flags: Cell<u32>,
}

impl Default for SystemState {
    fn default() -> Self {
        Self {
            humidity_pct: Default::default(),
            pressure_pa: Default::default(),
            temp_c: Default::default(),
            time: Default::default(),
            flags: Default::default(),
        }
    }
}

impl SystemState {
    fn set_temp_c(&self, v: f32) {
        self.temp_c.set(v);
    }
    fn get_temp_c(&self) -> f32 {
        self.temp_c.get()
    }
    fn set_time(&self, v: &DateTime) {
        self.time.set(*v);
    }
    fn get_time(&self) -> DateTime {
        self.time.get()
    }
    fn set_humidity(&self, v: f32) {
        self.humidity_pct.set(v)
    }
    fn get_humidity(&self) -> f32 {
        self.humidity_pct.get()
    }
    fn set_pressure(&self, v: f32) {
        self.pressure_pa.set(v)
    }
    fn get_pressure(&self) -> f32 {
        self.pressure_pa.get()
    }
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

    let mut oled_display = init_oled_display(OledDisplayPins {
        oled_reset: p.PA4,
        oled_enable: p.PB0,
        oled_dc: p.PA3,
        spi_peri: p.SPI1,
        spi_sck: p.PA5,
        spi_mosi: p.PA7,
    });

    let mut delay = Delay;
    let mut display: GraphicsMode<_> = Builder::new()
        .connect(oled_display.display_interface)
        .into();

    display
        .reset(&mut oled_display.oled_reset_pin, &mut delay)
        .unwrap();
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
        year: 0,
        month: 1,
        day: 1,
        weekday: 1,
        hour: 12,
        minute: 0,
        second: 0,
    };
    match ds3231_set_time(&mut i2c, &initial) {
        Ok(()) => info!("Time set"),
        Err(e) => error!("Failed to set time: {:?}", e),
    }

    let mut encoder = init_encoder(EncoderInitConfig {
        encoder_clk_pin: p.PB7,
        encoder_clk_exti: p.EXTI7,
        encoder_dt_pin: p.PB6,
        encoder_butt_pin: p.PB5,
        encoder_butt_exti: p.EXTI5,
        irqs: Irqs,
    });

    let count: Cell<i32> = Cell::new(0);
    let system_state_deprecated = Cell::new(SystemStatusDeprecated::default());
    let system_state = SystemState::default();
    let encoder_fut = async {
        loop {
            match select(
                encoder.clk_pin.wait_for_falling_edge(),
                encoder.butt_pin.wait_for_falling_edge(),
            )
            .await
            {
                Either::First(()) => {
                    if encoder.dt_pin.is_high() {
                        count.set(count.get() + 1);
                    } else {
                        count.set(count.get() - 1);
                    }
                    info!("count = {}", count.get());
                }
                Either::Second(()) => {
                    info!("count reset = {}", count.get());
                }
            }
        }
    };

    let clock_loop = async {
        loop {
            match ds3231_read_time(&mut i2c) {
                Ok(d) => {
                    system_state.set_time(&d);
                }
                Err(_) => system_state_deprecated
                    .set(system_state_deprecated.get().set_clock_read_failed()),
            }
            Timer::after_millis(900).await;
        }
    };

    let sensor_loop = async {
        if !env_sensor_init_succeeded {
            // sensor did not finish, so this future will never finish.
            pending::<()>().await
        }
        debug!("loop on readings");
        loop {
            debug!("read time");

            match aht20_read(&mut i2c).await {
                Ok((temp_c, humidity_pct)) => {
                    info!("T= {} C, H= {} %", temp_c, humidity_pct);
                    system_state.set_temp_c(temp_c);
                    system_state.set_humidity(humidity_pct);
                }
                Err(e) => {
                    system_state_deprecated
                        .set(system_state_deprecated.get().set_humidity_read_failed());
                    error!("aht20 read failed: {}", e);
                }
            }

            if let Some(dev) = &bmp280 {
                match bmp280_read(&mut i2c, dev).await {
                    Ok(pressure_pa) => system_state.set_pressure(pressure_pa),
                    Err(e) => {
                        error!("bmp280 read failed: {}", e);
                        system_state_deprecated
                            .set(system_state_deprecated.get().set_pressure_read_failed());
                    }
                }
            }

            Timer::after_millis(900).await;
        }
    };

    let display_loop = async {
        loop {
            Timer::after_millis(100).await;

            // let mut string_buf = String::<30>::new();
            // string_buf.clear();
            // display.clear();
            // if let Ok(_) = uwrite!(string_buf, "count={}", count.get()) {
            //    Text::with_baseline(
            //        &string_buf,
            //        Point::new(0, 16 * 3),
            //        text_style,
            //        Baseline::Top,
            //    )
            //    .draw(&mut display)
            //    .unwrap();
            //}
            //string_buf.clear();
            //let _ = uwrite!(
            //    string_buf,
            //    "T= {} C H= {}%",
            //    ufloat::Uf32(temp_c, 1),
            //    ufloat::Uf32(humidity_pct, 1)
            //);
            //Text::with_baseline(
            //    &string_buf,
            //    Point::new(0, 16 * 1),
            //    text_style,
            //    Baseline::Top,
            //)
            //.draw(&mut display)
            //.unwrap();
            //info!("P= {} Pa", pressure_pa);
            //string_buf.clear();
            //let _ = uwrite!(
            //    string_buf,
            //    "P= {} hPa",
            //    ufloat::Uf32(pressure_pa / 100.0, 1)
            //);
            //Text::with_baseline(
            //    &string_buf,
            //    Point::new(0, 16 * 0),
            //    text_style,
            //    Baseline::Top,
            //)
            //.draw(&mut display)
            //.unwrap();
            // display.flush().unwrap();
        }
        Timer::after_millis(900).await;
    };

    join(sensor_loop, encoder_loop).await;

    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}
