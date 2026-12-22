// options to add to the menu
// - set the alert
// - toggle alert
// display:
// - show humidity, temperature, pressure
// - show some pictures
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use minimal_datetime::datetime::{DateTime, Span};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

type AppState = app_state::AppState<DateTime>;
use app_state::{
    flags::{CLOCK_FAILED, HUMIDITY_INIT_OK},
    AlertRingState, DisplayMode,
};

use display::{
    display_environment::display_environment, display_failure::display_failure,
    display_time::display_time_styled, displayable::menu_view::draw_menu, navigable_menu::Dir,
    traits::GetTimeStyle,
};

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

type Disp = SimulatorDisplay<BinaryColor>;

fn display_settings_menu(app_state: &AppState, display: &mut Disp) {
    draw_menu(
        display,
        &app_state.settings_menu,
        app_state.get_settings_cursor(),
        app_state,
    )
    .unwrap();
}

/// Current time in UTC. This example runs on std, so it reads the system clock itself.
fn now_utc() -> DateTime {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before 1970");
    let seconds_since_2000 = since_epoch.as_secs() as i64 - 946_684_800;
    let span = Span::days((seconds_since_2000 / 86_400) as i32)
        + Span::seconds((seconds_since_2000 % 86_400) as i32);
    (DateTime::default() + span).expect("time is out of range")
}

fn simulated_rtc_now(rtc_set: &Option<(DateTime, Instant)>) -> DateTime {
    match rtc_set {
        Some((time, set_at)) => (*time + Span::seconds(set_at.elapsed().as_secs() as i32))
            .expect("time is out of range"),
        None => now_utc(),
    }
}

fn main() {
    let display_size = Size::new(128, 64);
    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(display_size);

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::Custom {
            color_off: GREEN_BG,
            color_on: GREEN,
        })
        .scale(2)
        .build();

    let mut window = Window::new("SSD1309", &output_settings);

    let app_state = AppState::default();
    app_state.set_temp_c(-31.6);
    app_state.set_humidity(23.0);
    app_state.set_pressure(123_400.0);
    app_state.set_flag(HUMIDITY_INIT_OK);
    app_state.set_flag(CLOCK_FAILED);
    app_state.set_time_from_rtc(&now_utc());

    let mut rtc_set: Option<(DateTime, Instant)> = None;
    let mut was_in_settings = false;

    'running: loop {
        let is_in_settings = matches!(app_state.get_display_mode(), DisplayMode::SettingsMenu);
        if !was_in_settings && is_in_settings {
            app_state.set_desired_time_set_in_settings(None);
        } else if was_in_settings && !is_in_settings {
            if let Some(desired_time) = app_state.get_desired_time_set_in_settings() {
                rtc_set = Some((desired_time, Instant::now()));
                app_state.set_desired_time_set_in_settings(None);
            }
        }
        was_in_settings = is_in_settings;
        app_state.set_time_from_rtc(&simulated_rtc_now(&rtc_set));

        display.clear(BinaryColor::Off).unwrap();
        match app_state.get_display_mode() {
            DisplayMode::Time => {
                let should_negate_display =
                    matches!(app_state.get_alert_ring_state(), AlertRingState::Ringing)
                        && app_state.get_time().second % 2 == 0;
                display_time_styled(&app_state, &mut display, should_negate_display);
                display_environment(&app_state, &mut display);
                display_failure(&app_state, &mut display);
            }
            DisplayMode::SettingsMenu => display_settings_menu(&app_state, &mut display),
        }
        window.update(&display);

        for event in window.events() {
            if matches!(
                event,
                SimulatorEvent::Quit
                    | SimulatorEvent::KeyDown {
                        keycode: Keycode::Q,
                        ..
                    }
            ) {
                break 'running;
            }
            if matches!(
                event,
                SimulatorEvent::KeyDown {
                    keycode: Keycode::A,
                    ..
                }
            ) {
                app_state.set_alert_ring_state(match app_state.get_alert_ring_state() {
                    AlertRingState::Silent => AlertRingState::Ringing,
                    AlertRingState::Ringing => AlertRingState::Silent,
                });
                continue;
            }
            enum Knob {
                Up,
                Down,
                Click,
            }
            let knob = match event {
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::Up => Knob::Up,
                    Keycode::Down => Knob::Down,
                    Keycode::SPACE | Keycode::Left | Keycode::Right => Knob::Click,
                    _ => continue,
                },
                _ => continue,
            };

            if app_state.get_display_mode() == DisplayMode::SettingsMenu {
                if matches!(knob, Knob::Click)
                    && app_state.choose_alert_state(app_state.get_settings_cursor())
                {
                    continue;
                }

                // moved says if the cursor was moved. If the cursor was not moved,
                // one might want to run other actions.
                let moved = match knob {
                    Knob::Up => app_state.navigate_settings(Dir::Backward),
                    Knob::Down => app_state.navigate_settings(Dir::Foreward),
                    Knob::Click => app_state.navigate_settings(Dir::Bridge),
                };

                if moved {
                    // the cursor moved in the menu, so just consume other event.
                    continue;
                }
                {
                    let delta = match knob {
                        Knob::Up => -1,
                        Knob::Down => 1,
                        Knob::Click => 0,
                    };

                    let cursor = app_state.get_settings_cursor();
                    if let Some(step) = app_state.menu_items.time_set.step(cursor) {
                        if delta != 0 {
                            app_state.shift_desired_time_set_in_settings(if delta < 0 {
                                -step
                            } else {
                                step
                            });
                        }
                    }
                    if let Some(step) = app_state.menu_items.alert_set.step(cursor) {
                        if delta != 0 {
                            app_state.shift_alert_time(if delta < 0 { -step } else { step });
                        }
                    }
                }

                if matches!(knob, Knob::Click) {
                    app_state.start_test_alert(app_state.get_settings_cursor());
                    app_state.start_alert_in_five_seconds(app_state.get_settings_cursor());
                }

                if app_state.get_settings_cursor() == app_state.menu_items.display.time_style
                    && !matches!(knob, Knob::Click)
                {
                    app_state.set_time_style(app_state.get_time_style().toggled());
                }

                if app_state.get_settings_cursor() == app_state.menu_items.back_to_main {
                    if matches!(knob, Knob::Click) {
                        app_state.set_display_mode(DisplayMode::Time);
                    }
                }
            } else if app_state.get_display_mode() == DisplayMode::Time {
                if matches!(
                    event,
                    SimulatorEvent::KeyDown {
                        keycode: Keycode::SPACE | Keycode::Left | Keycode::Right,
                        ..
                    }
                ) {
                    app_state.set_display_mode(DisplayMode::SettingsMenu);
                }
            }
        }
    }
}
