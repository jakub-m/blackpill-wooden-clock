//! This is a demo of all the capabilities of the board.
//!
//! # Missing essentials
//! - Battery wake up
//! - Wake-on-knob
//!
//! ## Missing extras
//! clock:
//! - Sleep, wake up on alarm (this is done in rtc.rs)
//! ux:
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
//! - If we don't display the seconds, do not update the state every second
//! (dirty=false, seconds should not change every secon). Mind, this will break alert blinking the numbers, because blinking depends on rtc updatig dirty flag every second.

#![no_std]
#![no_main]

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
use embassy_futures::join::{join, join5};
use embassy_futures::select::{select, Either};
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::gpio::Pull;
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::interrupt::typelevel;
use embassy_stm32::mode::Blocking;
use embassy_stm32::time::Hertz;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::mutex::Mutex;
use minimal_datetime::datetime::DateTime;
use panic_probe as _;
use ssd1309::{prelude::*, Builder};

use defmt::debug;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_time::{Delay, Timer};

mod audio;
use audio::Audio;
mod oled_display;
use oled_display::*;
mod environ_sensor;
use environ_sensor::*;
mod encoder;
use encoder::*;
mod rtc;
use app_state::{
    flags::{
        ALERT_FAILED, CLOCK_FAILED, HUMIDITY_FAILED, HUMIDITY_INIT_OK, PRESSURE_FAILED,
        PRESSURE_INIT_OK,
    },
    AlertRingState, AlertTimeState, ClickHandled,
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

type AppState = app_state::AppState<DateTime>;

enum Knob {
    /// Rotation that moves up in the menu or decreases the edited value.
    Up,
    /// Rotation that moves down in the menu or increases the edited value.
    Down,
    Click,
}

/// Translates one knob action to the change of the menu and of the app state.
/// `clock` is the last time read from the RTC, without the user clock offset. The clock offset
/// is applied right away, so the edit is visible without waiting for the next
/// RTC read.
fn handle_knob(state: &AppState, knob: Knob) {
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
                    state.shift_desired_time_set_in_settings(if delta < 0 { -step } else { step });
                }
            }

            if let Some(step) = state.menu_items.alert_set.step(cursor) {
                if delta != 0 {
                    state.shift_alert_time(if delta < 0 { -step } else { step });
                }
            }

            if matches!(knob, Knob::Click) && state.start_test_alert(cursor) {
                info!("set alert to ringing");
            }

            if matches!(knob, Knob::Click)
                && state.start_alert_in_five_seconds(cursor) == ClickHandled::Yes
            {
                info!("set alert to now + 5s");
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

    let p = embassy_stm32::init(audio::max_clock_config());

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

    let initial = DateTime {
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
            app_state.set_alert_ring_state(AlertRingState::Silent);
            let was_in_settings = matches!(app_state.get_display_mode(), DisplayMode::SettingsMenu);
            handle_knob(&app_state, knob);
            let is_in_settings = matches!(app_state.get_display_mode(), DisplayMode::SettingsMenu);

            if !was_in_settings && is_in_settings {
                app_state.set_desired_time_set_in_settings(None);
            } else if was_in_settings && !is_in_settings {
                if let Some(desired_time) = app_state.get_desired_time_set_in_settings() {
                    update_rtc_clock(&app_state, &i2c, desired_time).await;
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
                    Ok(d) if d.is_valid() => {
                        app_state.set_time_from_rtc(&d);
                    }
                    Ok(_) => app_state.set_flag(CLOCK_FAILED),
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

    // DS3231 INT/SQW is open-drain — pull-up keeps the line high until the
    // alarm asserts it low. Use EXTI so the falling edge can wake STOP mode.
    let mut int_pin = ExtiInput::new(p.PA1, p.EXTI1, Pull::Up, Irqs);
    let alert_loop = async {
        debug!("entering alert loop");
        loop {
            int_pin.wait_for_low().await;
            info!("ALERT LOOP WOKEN UP!");
            app_state.set_alert_ring_state(AlertRingState::Ringing);
            if let Err(e) = clear_alert_flag(&i2c).await {
                error!("Failed to clear alert flag in RTC: {:?}", e);
                app_state.set_flag(ALERT_FAILED);
                Timer::after_millis(100).await;
            }
        }
    };

    let audio_loop = async {
        let mut audio = Audio::new(p.TIM1, p.PA10, p.PB15);
        let mut is_audio_playing = false;
        loop {
            let ringing = matches!(app_state.get_alert_ring_state(), AlertRingState::Ringing);

            if is_audio_playing {
                if ringing {
                    // ok
                } else {
                    audio.stop();
                    is_audio_playing = false;
                }
                // Audio is playing so keep shorter reaction loop to react on the knob press.
                Timer::after_millis(100).await;
            } else {
                // audio in not playing
                if ringing {
                    audio.start();
                    is_audio_playing = true;
                } else {
                    // ok
                }
                Timer::after_millis(1000).await;
            }
        }
    };

    let display_loop = async {
        loop {
            // is_dirty updates every second because this is how often RTC is read.
            let is_dirty = app_state.reset_dirty();

            let should_negate_display =
                matches!(app_state.get_alert_ring_state(), AlertRingState::Ringing)
                    && app_state.get_time().second % 2 == 0;

            if !is_dirty {
                Timer::after_millis(100).await; // refresh frequency
                continue;
            }
            // Tight loop when dirty.
            display.clear();
            match app_state.get_display_mode() {
                DisplayMode::Time => {
                    display_time_styled(&app_state, &mut display, should_negate_display);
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

    join(
        join5(
            sensor_loop,
            encoder_loop,
            clock_loop,
            alert_loop,
            display_loop,
        ),
        audio_loop,
    )
    .await;
    //let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    //loop {
    //    Timer::after_millis(500).await;
    //    led.toggle();
    //}
}

async fn update_rtc_clock(
    state: &AppState,
    i2c: &Mutex<NoopRawMutex, I2c<'static, Blocking, Master>>,
    desired_time: DateTime,
) {
    let mut bus = i2c.lock().await;
    match ds3231_set_time(&mut bus, &desired_time) {
        Ok(()) => {
            info!("Time saved to RTC: {}", desired_time);
            state.set_time_from_rtc(&desired_time);
            state.set_desired_time_set_in_settings(None);
        }
        Err(e) => {
            error!("Failed to save time to RTC: {:?}", e);
            state.set_flag(CLOCK_FAILED);
        }
    }
}

async fn clear_alert_flag(
    i2c: &Mutex<NoopRawMutex, I2c<'static, Blocking, Master>>,
) -> Result<(), embassy_stm32::i2c::Error> {
    let mut bus = i2c.lock().await;
    ds3231_clear_alarm1_flag(&mut bus)
}

async fn update_rtc_alert(
    state: &AppState,
    i2c: &Mutex<NoopRawMutex, I2c<'static, Blocking, Master>>,
) {
    let alert = state.get_desired_alert_time_state();
    let mut bus = i2c.lock().await;
    match write_alert_to_rtc(&mut bus, alert) {
        Ok(()) => {
            match alert.time() {
                Some(t) => info!(
                    "Alert set in RTC: {} at {=u8:02}:{=u8:02}:{=u8:02}",
                    alert.name(),
                    t.hour,
                    t.minute,
                    t.second
                ),
                None => info!("Alert set in RTC: {}", alert.name()),
            }
            state.set_alert_needs_rtc_update(false);
            state.clear_flag(ALERT_FAILED);
        }
        Err(e) => {
            error!("Failed to save alert to RTC: {:?}", e);
            state.set_flag(ALERT_FAILED);
        }
    }
}

fn write_alert_to_rtc(
    bus: &mut I2c<'static, Blocking, Master>,
    alert: AlertTimeState,
) -> Result<(), embassy_stm32::i2c::Error> {
    let time = match alert {
        AlertTimeState::Unset => None,
        AlertTimeState::Disabled(t) | AlertTimeState::Enabled(t) => Some(t),
    };
    if let Some(t) = time {
        ds3231_set_alarm1_hms(bus, t.hour, t.minute, t.second)?;
    }
    match alert {
        AlertTimeState::Enabled(_) => ds3231_enable_alarm1(bus),
        AlertTimeState::Unset | AlertTimeState::Disabled(_) => ds3231_disable_alarm1(bus),
    }
}
