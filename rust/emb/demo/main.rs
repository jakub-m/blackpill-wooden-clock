//! This is a demo of all the capabilities of the board.
//!
//! # Tested
//! - Humidity, temperature, pressure
//! - OLED display
//! - Setting RTC
//! - Temperature
//! - Encoder knob
//! - Setting alarm in RTC
//! - Fluent update of the screen on encoder
//! - Storing settings in EEPROM
//! - Audio, any sound
//!
//! # Missing essentials
//! - Battery wake up
//! - Wake-on-knob
//!
//! ## Missing extras
//! clock:
//! - Sleep, wake up on alarm (this is done in rtc.rs)
//! ux:
//! - Navigable menu
//! - Display brightness control
//! power:
//! - Battery estimate
//! - Battery level measurement
//! - Battery unplug detection
//! - Dynamic power on and off of the peripherals
//! - Power on self test
//! audio:
//! - More complex music
//! - Volume control
//! - Counter the distortions so the output is more sinus-like. Look it up with spice.
//! - Control when the waveform ends, so there are no "tick" sounds.
//! eprom:
//! - Store settings
//! - Register temp, humid, pressure, over time
//! other:
//! - Display log
//! - DMA for SPI (display) and I2C (env. sensor)

#![no_std]
#![no_main]

use core::cell::Cell;
use core::future::pending;

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_futures::join::join4;
use embassy_futures::join::join5;
use embassy_futures::select::{select, Either};
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::gpio::Pull;
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::interrupt::typelevel;
use embassy_stm32::time::Hertz;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::mutex::Mutex;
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
    // This is needed for the alert.
    EXTI1 => InterruptHandler<typelevel::EXTI1>;
    // This is needed for encoder.
    // CLK is on PB7 (EXTI line 7) and the reset button on PB5 (EXTI line 5). On
    // STM32F1 lines 5..=9 are multiplexed onto the single EXTI9_5 NVIC vector, so
    // one handler binding covers both.
    EXTI9_5 => InterruptHandler<typelevel::EXTI9_5>;
});

type uflag = u32;
const FLAG_CLOCK_READ_FAILED: uflag = 1 << 0;
const FLAG_HUMIDITY_READ_FAILED: uflag = 1 << 1;
const FLAG_PRESSURE_READ_FAILED: uflag = 1 << 2;

/// State of the whole application. This state is read and written by different
/// tasks, concurrently. ALL the communication between the tasks goes though
/// this shared application state.
struct AppState {
    /// Humidity percent.
    humidity_pct: Cell<f32>,

    /// Pressure in pascals.
    pressure_pa: Cell<f32>,

    /// Temperature in Celsius.
    temp_c: Cell<f32>,

    /// Current time.
    time: Cell<DateTime>,

    /// Extra binary flags.
    flags: Cell<uflag>,

    /// Dirty means that something changed in the state and is a signal for the
    /// task that refreshes the display to refresh it.
    dirty: Cell<bool>,

    /// State of the alarm clock.
    alarm_state: Cell<AlarmState>,
}

#[derive(Clone, Copy)]
enum AlarmState {
    Disarmed,
    Armed,
    Fired,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            humidity_pct: Default::default(),
            pressure_pa: Default::default(),
            temp_c: Default::default(),
            time: Default::default(),
            flags: Default::default(),
            dirty: Cell::new(false),
            alarm_state: Cell::new(AlarmState::Disarmed),
        }
    }
}

impl AppState {
    fn set_dirty(&self) {
        self.dirty.set(true)
    }
    /// Set dirty flag to false and return the value before the reset.
    fn reset_dirty(&self) -> bool {
        let prev_dirty = self.dirty.get();
        self.dirty.set(false);
        prev_dirty
    }
    fn set_temp_c(&self, v: f32) {
        let c = self.temp_c.get();
        if c != v {
            self.temp_c.set(v);
            self.set_dirty()
        }
    }
    fn get_temp_c(&self) -> f32 {
        self.temp_c.get()
    }
    fn set_time(&self, v: &DateTime) {
        let c = self.time.get();
        if c != *v {
            self.time.set(*v);
            self.set_dirty();
        }
    }
    fn get_time(&self) -> DateTime {
        self.time.get()
    }
    fn set_humidity(&self, v: f32) {
        let c = self.humidity_pct.get();
        if c != v {
            self.humidity_pct.set(v);
            self.set_dirty();
        }
    }
    fn get_humidity(&self) -> f32 {
        self.humidity_pct.get()
    }
    fn set_pressure(&self, v: f32) {
        let c = self.pressure_pa.get();
        if c != v {
            self.pressure_pa.set(v);
            self.set_dirty();
        }
    }
    fn get_pressure(&self) -> f32 {
        self.pressure_pa.get()
    }
    fn set_flag(&self, v: uflag) {
        let c = self.flags.get();
        let updated = c | v;
        if updated != c {
            self.flags.set(updated);
            self.set_dirty();
        }
    }
    fn check_flag(&self, v: uflag) -> bool {
        let flags = self.flags.get();
        flags & v > 0
    }
    fn set_alarm_state(&self, v: AlarmState) {
        self.set_dirty();
        self.alarm_state.set(v);
    }
    fn get_alarm_state(&self) -> AlarmState {
        self.alarm_state.get()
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

    let i2c: Mutex<NoopRawMutex, _> = Mutex::new(i2c);

    let mut encoder = init_encoder(EncoderInitConfig {
        encoder_clk_pin: p.PB7,
        encoder_clk_exti: p.EXTI7,
        encoder_dt_pin: p.PB6,
        encoder_butt_pin: p.PB5,
        encoder_butt_exti: p.EXTI5,
        irqs: Irqs,
    });

    let count: Cell<i32> = Cell::new(0);
    let system_state = AppState::default();
    let encoder_loop = async {
        loop {
            match select(
                encoder.clk_pin.wait_for_falling_edge(),
                encoder.butt_pin.wait_for_falling_edge(),
            )
            .await
            {
                Either::First(()) => {
                    system_state.set_dirty();
                    if encoder.dt_pin.is_high() {
                        count.set(count.get() + 1);
                    } else {
                        count.set(count.get() - 1);
                    }
                    info!("count = {}", count.get());
                }
                Either::Second(()) => {
                    system_state.set_dirty();
                    info!("count reset = {}", count.get());
                    let alarm = system_state.get_time().add_seconds(count.get());
                    info!("set alarm = {}", alarm);
                    count.set(0);

                    {
                        let mut bus = i2c.lock().await;
                        if let Err(e) =
                            ds3231_set_alarm1_hms(&mut bus, alarm.hour, alarm.minute, alarm.second)
                        {
                            system_state.set_alarm_state(AlarmState::Disarmed);
                            error!("Failed to set alarm: {:?}", e);
                        } else {
                            if let Err(e) = ds3231_enable_alarm1(&mut bus) {
                                system_state.set_alarm_state(AlarmState::Disarmed);
                                error!("Failed to enable alarm: {:?}", e);
                            } else {
                                system_state.set_alarm_state(AlarmState::Armed);
                                info!("Alarm set and enabled")
                            }
                        }
                    }
                }
            }
        }
    };

    let clock_loop = async {
        loop {
            {
                let mut bus = i2c.lock().await;
                match ds3231_read_time(&mut bus) {
                    Ok(d) => {
                        system_state.set_time(&d);
                    }
                    Err(_) => system_state.set_flag(FLAG_CLOCK_READ_FAILED),
                }
            }
            // drop mutex before sleep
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
            {
                let mut bus = i2c.lock().await;
                match aht20_read(&mut bus).await {
                    Ok((temp_c, humidity_pct)) => {
                        info!("T= {} C, H= {} %", temp_c, humidity_pct);
                        system_state.set_temp_c(temp_c);
                        system_state.set_humidity(humidity_pct);
                    }
                    Err(e) => {
                        system_state.set_flag(FLAG_HUMIDITY_READ_FAILED);
                        error!("aht20 read failed: {}", e);
                    }
                }

                if let Some(dev) = &bmp280 {
                    match bmp280_read(&mut bus, dev).await {
                        Ok(pressure_pa) => system_state.set_pressure(pressure_pa),
                        Err(e) => {
                            error!("bmp280 read failed: {}", e);
                            system_state.set_flag(FLAG_PRESSURE_READ_FAILED);
                        }
                    }
                }
            }
            // drop bus before sleep
            Timer::after_millis(900).await;
        }
    };

    // DS3231 INT/SQW is open-drain — pull-up keeps the line high until the
    // alarm asserts it low. Use EXTI so the falling edge can wake STOP mode.
    let mut int_pin = ExtiInput::new(p.PA1, p.EXTI1, Pull::Up, Irqs);
    let alarm_loop = async {
        loop {
            if let AlarmState::Armed = system_state.get_alarm_state() {
                int_pin.wait_for_low().await;
                info!("alarm loop woken up!");
                system_state.set_alarm_state(AlarmState::Fired);
            } else {
                Timer::after_millis(1000).await;
            }
        }
    };

    let display_loop = async {
        loop {
            let is_dirty = system_state.reset_dirty();
            if !is_dirty {
                Timer::after_millis(100).await; // refresh frequency
                continue;
            }
            // Tight loop when dirty.
            let mut string_buf = String::<30>::new();
            display.clear();

            {
                let pressure_pa = system_state.get_pressure();
                string_buf.clear();
                if let Ok(_) = uwrite!(
                    string_buf,
                    "P= {} hPa",
                    ufloat::Uf32(pressure_pa / 100.0, 1)
                ) {
                    Text::with_baseline(
                        &string_buf,
                        Point::new(0, 16 * 0),
                        text_style,
                        Baseline::Top,
                    )
                    .draw(&mut display)
                    .unwrap();
                }
            }
            {
                let temp_c = system_state.get_temp_c();
                let humidity_pct = system_state.get_humidity();
                string_buf.clear();
                if let Ok(_) = uwrite!(
                    string_buf,
                    "T= {} C H= {}%",
                    ufloat::Uf32(temp_c, 1),
                    ufloat::Uf32(humidity_pct, 1)
                ) {
                    Text::with_baseline(
                        &string_buf,
                        Point::new(0, 16 * 1),
                        text_style,
                        Baseline::Top,
                    )
                    .draw(&mut display)
                    .unwrap();
                }
            }
            {
                string_buf.clear();
                let time = system_state.get_time();
                let alarm_str = match system_state.get_alarm_state() {
                    AlarmState::Disarmed => "",
                    AlarmState::Armed => "a",
                    AlarmState::Fired => "AAA",
                };
                if let Ok(_) = uwrite!(string_buf, "{} {}", time, alarm_str) {
                    Text::with_baseline(
                        &string_buf,
                        Point::new(0, 16 * 2),
                        text_style,
                        Baseline::Top,
                    )
                    .draw(&mut display)
                    .unwrap();
                }
                //info!("P= {} Pa", pressure_pa);
            }
            {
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
                //info!("P= {} Pa", pressure_pa);
            }
            display.flush().unwrap();
        }
    };

    join5(
        sensor_loop,
        encoder_loop,
        clock_loop,
        alarm_loop,
        display_loop,
    )
    .await;
    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}
