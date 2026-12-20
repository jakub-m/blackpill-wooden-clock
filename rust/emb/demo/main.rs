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

use app_state::DisplayMode;
use defmt::*;
use defmt_rtt as _;
use display::{
    display_environment::display_environment, display_failure::display_failure,
    display_time::display_time_styled, displayable::menu_view::draw_menu, navigable_menu::Dir,
    traits::GetTimeStyle,
};
use embassy_executor::Spawner;
use embassy_futures::join::join4;
// use embassy_futures::join::join5;
use embassy_futures::select::{select, Either};
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::InterruptHandler;
// use embassy_stm32::exti::ExtiInput;
// use embassy_stm32::gpio::Pull;
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::interrupt::typelevel;
use embassy_stm32::mode::Blocking;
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
    flags::{CLOCK_FAILED, HUMIDITY_FAILED, HUMIDITY_INIT_OK, PRESSURE_FAILED, PRESSURE_INIT_OK},
    AlertTimeState,
    // ThrowawayAlarmState
};
use rtc::*;

bind_interrupts!(struct Irqs {
    // This is needed for RTC.
    EXTI0 => InterruptHandler<typelevel::EXTI0>;
    // // This is needed for the alert.
    // EXTI1 => InterruptHandler<typelevel::EXTI1>;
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

enum Knob {
    /// Rotation that moves up in the menu or decreases the edited value.
    Up,
    /// Rotation that moves down in the menu or increases the edited value.
    Down,
    Click,
}

fn shift_clock_offset(state: &AppState, seconds: i32) {
    let clock_offset = state.get_clock_offset();
    state.set_clock_offset(Span::from_seconds(
        clock_offset.seconds().saturating_add(seconds),
    ));
}

/// Translates one knob action to the change of the menu and of the app state.
/// `clock` is the last time read from the RTC, without the user clock offset. The clock offset
/// is applied right away, so the edit is visible without waiting for the next
/// RTC read.
fn handle_knob(state: &AppState, clock: AppDateTime, knob: Knob) {
    match state.get_display_mode() {
        DisplayMode::Time => {
            if matches!(knob, Knob::Click) {
                state.set_display_mode(DisplayMode::SettingsMenu);
            }
        }
        DisplayMode::SettingsMenu => {
            if matches!(knob, Knob::Click) && state.choose_alert_state(state.get_settings_cursor())
            {
                return;
            }

            let moved = match knob {
                Knob::Up => state.navigate_settings(Dir::Backward),
                Knob::Down => state.navigate_settings(Dir::Foreward),
                Knob::Click => state.navigate_settings(Dir::Bridge),
            };
            // If the cursor moved, the action is consumed.
            if moved {
                return;
            }

            let delta = match knob {
                Knob::Up => -1,
                Knob::Down => 1,
                Knob::Click => 0,
            };
            let cursor = state.get_settings_cursor();

            if let Some(step) = state.menu_items.time_set.step(cursor) {
                if delta != 0 {
                    shift_clock_offset(state, delta * step);
                    state.set_now(clock);
                }
            }

            if let Some(step) = state.menu_items.alert_set.step(cursor) {
                if delta != 0 {
                    state.shift_alert_time(delta * step);
                }
            }

            if cursor == state.menu_items.display.time_style && delta != 0 {
                state.set_time_style(state.get_time_style().toggled());
            }

            if cursor == state.menu_items.back_to_main && matches!(knob, Knob::Click) {
                state.set_display_mode(DisplayMode::Time);
            }
        }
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
        // set CLOCK_FAILED to true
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

    let app_state = AppState::default();
    if env_sensor_init_succeeded {
        app_state.set_flag(HUMIDITY_INIT_OK);
    }
    if bmp280.is_some() {
        app_state.set_flag(PRESSURE_INIT_OK);
    }
    // Last time read from the RTC, before the user clock offset is added.
    let rtc_clock: Cell<AppDateTime> = Cell::new(AppDateTime::default());

    // The encoder loop reacts on the user rotating encoder knob or pushing the
    // button. All the encoder actions translate to the changes in the app state
    // and menu state.
    let encoder_loop = async {
        loop {
            let knob = match select(
                encoder.clk_pin.wait_for_falling_edge(),
                encoder.butt_pin.wait_for_falling_edge(),
            )
            .await
            {
                Either::First(()) => {
                    if encoder.dt_pin.is_high() {
                        Knob::Down
                    } else {
                        Knob::Up
                    }
                }
                Either::Second(()) => Knob::Click,
            };
            let was_in_settings = matches!(app_state.get_display_mode(), DisplayMode::SettingsMenu);
            handle_knob(&app_state, rtc_clock.get(), knob);
            let is_in_settings = matches!(app_state.get_display_mode(), DisplayMode::SettingsMenu);

            if !was_in_settings && is_in_settings {
                app_state.set_clock_offset(Span::from_seconds(0));
            } else if was_in_settings && !is_in_settings {
                let clock_offset = app_state.get_clock_offset();
                if clock_offset.seconds() != 0 {
                    update_rtc_clock(&app_state, &rtc_clock, &i2c, clock_offset).await;
                }
                if app_state.get_alert_needs_rtc_update() {
                    update_rtc_alert(&app_state, &i2c).await;
                }
            }
            // Debounce the encoder and button: ignore edges for 100 ms after each action.
            Timer::after_millis(100).await;
        }
    };

    let clock_loop = async {
        loop {
            {
                let mut bus = i2c.lock().await;
                match ds3231_read_time(&mut bus) {
                    Ok(d) => match rtc_to_app_time(&d) {
                        Some(time) => {
                            rtc_clock.set(time);
                            app_state.set_now(time);
                        }
                        None => app_state.set_flag(CLOCK_FAILED),
                    },
                    Err(_) => app_state.set_flag(CLOCK_FAILED),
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
                        app_state.set_temp_c(temp_c);
                        app_state.set_humidity(humidity_pct);
                    }
                    Err(e) => {
                        app_state.set_flag(HUMIDITY_FAILED);
                        error!("aht20 read failed: {}", e);
                    }
                }

                if let Some(dev) = &bmp280 {
                    match bmp280_read(&mut bus, dev).await {
                        Ok(pressure_pa) => app_state.set_pressure(pressure_pa),
                        Err(e) => {
                            error!("bmp280 read failed: {}", e);
                            app_state.set_flag(PRESSURE_FAILED);
                        }
                    }
                }
            }
            // drop bus before sleep
            Timer::after_millis(900).await;
        }
    };

    // // DS3231 INT/SQW is open-drain — pull-up keeps the line high until the
    // // alarm asserts it low. Use EXTI so the falling edge can wake STOP mode.
    // let mut int_pin = ExtiInput::new(p.PA1, p.EXTI1, Pull::Up, Irqs);
    // let alarm_loop = async {
    //     loop {
    //         if let ThrowawayAlarmState::Armed = app_state.get_alarm_state() {
    //             int_pin.wait_for_low().await;
    //             info!("alarm loop woken up!");
    //             app_state.set_alarm_state(ThrowawayAlarmState::Fired);
    //         } else {
    //             Timer::after_millis(1000).await;
    //         }
    //     }
    // };

    let display_loop = async {
        loop {
            let is_dirty = app_state.reset_dirty();
            if !is_dirty {
                Timer::after_millis(100).await; // refresh frequency
                continue;
            }
            // Tight loop when dirty.
            display.clear();
            match app_state.get_display_mode() {
                DisplayMode::Time => {
                    display_time_styled(&app_state, &mut display);
                    display_environment(&app_state, &mut display);
                    display_failure(&app_state, &mut display);
                }
                DisplayMode::SettingsMenu => draw_menu(
                    &mut display,
                    &app_state.settings_menu,
                    app_state.get_settings_cursor(),
                    &app_state,
                )
                .unwrap(),
            }
            display.flush().unwrap();
        }
    };

    // join5(
    //     sensor_loop,
    //     encoder_loop,
    //     clock_loop,
    //     alarm_loop,
    //     display_loop,
    // )
    // .await;
    join4(sensor_loop, encoder_loop, clock_loop, display_loop).await;
    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}

async fn update_rtc_clock(
    state: &AppState,
    rtc_clock: &Cell<AppDateTime>,
    i2c: &Mutex<NoopRawMutex, I2c<'static, Blocking, Master>>,
    clock_offset: Span,
) {
    let Ok(new_time) = rtc_clock.get() + clock_offset else {
        error!("Edited time does not fit the RTC");
        state.set_flag(CLOCK_FAILED);
        return;
    };

    let mut bus = i2c.lock().await;
    match app_to_rtc_time(new_time).map(|t| ds3231_set_time(&mut bus, &t)) {
        Some(Ok(())) => {
            info!("Time saved to RTC");
            rtc_clock.set(new_time);
            state.set_now(new_time);
            state.set_clock_offset(Span::from_seconds(0));
        }
        Some(Err(e)) => {
            error!("Failed to save time to RTC: {:?}", e);
            state.set_flag(CLOCK_FAILED);
        }
        None => {
            error!("Edited time does not fit the RTC");
            state.set_flag(CLOCK_FAILED);
        }
    }
}

fn app_to_rtc_time(t: AppDateTime) -> Option<DateTime> {
    let civil = t.to_civil();
    Some(DateTime {
        year: u8::try_from(civil.year.checked_sub(2000)?)
            .ok()
            .filter(|y| *y <= 99)?,
        month: civil.month,
        day: civil.day,
        weekday: 1,
        hour: civil.hour,
        minute: civil.minute,
        second: civil.second,
    })
}

async fn update_rtc_alert(
    state: &AppState,
    i2c: &Mutex<NoopRawMutex, I2c<'static, Blocking, Master>>,
) {
    let alert = state.get_desired_alert_time_state();
    let mut bus = i2c.lock().await;
    match write_alert_to_rtc(&mut bus, alert) {
        Ok(()) => {
            info!("Alert saved to RTC");
            state.set_alert_needs_rtc_update(false);
        }
        Err(e) => error!("Failed to save alert to RTC: {:?}", e),
    }
}

fn write_alert_to_rtc(
    bus: &mut I2c<'static, Blocking, Master>,
    alert: AlertTimeState,
) -> Result<(), embassy_stm32::i2c::Error> {
    let time = match alert {
        AlertTimeState::Unset => None,
        AlertTimeState::Disabled(t) | AlertTimeState::Enabled(t) => Some(t.to_civil()),
    };
    if let Some(t) = time {
        ds3231_set_alarm1_hms(bus, t.hour, t.minute, t.second)?;
    }
    match alert {
        AlertTimeState::Enabled(_) => ds3231_enable_alarm1(bus),
        AlertTimeState::Unset | AlertTimeState::Disabled(_) => ds3231_disable_alarm1(bus),
    }
}
