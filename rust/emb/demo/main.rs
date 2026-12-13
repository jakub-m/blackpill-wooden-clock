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
use display::{display_environment::display_environment, display_time::display_time_multi_style};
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
use minimal_datetime::datetime::{Civil, DateTime as AppDateTime, Span};
use panic_probe as _;
use ssd1309::{prelude::*, Builder};

use defmt::debug;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::Config;
use embassy_time::{Delay, Timer};

mod oled_display;
use oled_display::*;
mod environ_sensor;
use environ_sensor::*;
mod encoder;
use encoder::*;
mod rtc;
use app_state::{
    AlarmState, FLAG_CLOCK_READ_FAILED, FLAG_HUMIDITY_READ_FAILED, FLAG_PRESSURE_READ_FAILED,
};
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

type AppState = app_state::AppState<AppDateTime>;

/// The RTC keeps the year as an offset from 2000. The clock chip may hold a date
/// that does not fit the app's date-time, then the app keeps its previous time.
fn rtc_to_app_time(t: &DateTime) -> Option<AppDateTime> {
    AppDateTime::from_civil(Civil {
        year: 2000 + i16::from(t.year),
        month: t.month,
        day: t.day,
        hour: t.hour,
        minute: t.minute,
        second: t.second,
    })
    .ok()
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
                    let alarm = (system_state.get_time() + Span::from_seconds(count.get()))
                        .unwrap_or(system_state.get_time())
                        .to_civil();
                    info!(
                        "set alarm = {=u8:02}:{=u8:02}:{=u8:02}",
                        alarm.hour, alarm.minute, alarm.second
                    );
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
                    Ok(d) => match rtc_to_app_time(&d) {
                        Some(time) => system_state.set_time(&time),
                        None => system_state.set_flag(FLAG_CLOCK_READ_FAILED),
                    },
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
            display.clear();
            display_time_multi_style(&system_state, &mut display);
            display_environment(&system_state, &mut display);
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
