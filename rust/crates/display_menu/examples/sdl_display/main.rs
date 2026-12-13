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
use std::time::{SystemTime, UNIX_EPOCH};

mod app_state;
use app_state::{AppState, DisplayMode};

use display::{
    display_time::{display_time, display_time_multi_style},
    display_environment::display_environment,
    displayable::menu_view::draw_menu,
    menu::build_menu,
    navigable_menu::Dir,
};

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

type Disp = SimulatorDisplay<BinaryColor>;

fn display_settings_menu(app_state: &AppState, display: &mut Disp) {
    draw_menu(
        display,
        &app_state.settings_menu,
        app_state.settings_cursor,
        app_state,
    )
    .unwrap();
}

/// Current time in UTC. This example runs on std, so it reads the system clock itself.
fn now_utc() -> DateTime {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before 1970");
    DateTime::from_seconds(since_epoch.as_secs() as i64).expect("time is out of range")
}

fn shift_offset(offset: &mut Span, seconds: i64) {
    *offset = Span::from_seconds(offset.seconds().saturating_add(seconds as i32));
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

    let (settings_menu, menu_items) = build_menu();
    let settings_cursor = settings_menu.get_init_item_id();
    let mut app_state = AppState {
        now: now_utc(),
        offset: Span::from_seconds(0),
        display_mode: DisplayMode::Time,
        settings_menu,
        settings_cursor,
        humidity_pct: 23.0,
        pressure_pa: 123_400.0,
        temp_c: -31.6,
    };
    app_state.set_now(now_utc());

    'running: loop {
        app_state.set_now(now_utc());

        display.clear(BinaryColor::Off).unwrap();
        match app_state.display_mode {
            DisplayMode::Time => {
                display_time_multi_style(&app_state, &mut display);
                display_environment(&app_state, &mut display);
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

            if app_state.display_mode == DisplayMode::SettingsMenu {
                // moved says if the cursor was moved. If the cursor was not moved,
                // one might want to run other actions.
                let moved = match knob {
                    Knob::Up => app_state
                        .settings_menu
                        .navigate_mut(&mut app_state.settings_cursor, Dir::Backward),
                    Knob::Down => app_state
                        .settings_menu
                        .navigate_mut(&mut app_state.settings_cursor, Dir::Foreward),
                    Knob::Click => app_state
                        .settings_menu
                        .navigate_mut(&mut app_state.settings_cursor, Dir::Bridge),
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

                    if app_state.settings_cursor == menu_items.time_set.set_yy {
                        shift_offset(&mut app_state.offset, delta * 365 * 86_400);
                    } else if app_state.settings_cursor == menu_items.time_set.set_mm {
                        shift_offset(&mut app_state.offset, delta * 30 * 86_400);
                    } else if app_state.settings_cursor == menu_items.time_set.set_dd {
                        shift_offset(&mut app_state.offset, delta * 86_400);
                    } else if app_state.settings_cursor == menu_items.time_set.set_hour {
                        shift_offset(&mut app_state.offset, delta * 3_600);
                    } else if app_state.settings_cursor == menu_items.time_set.set_minute {
                        shift_offset(&mut app_state.offset, delta * 60);
                    }
                }

                if app_state.settings_cursor == menu_items.back_to_main {
                    if matches!(knob, Knob::Click) {
                        app_state.display_mode = DisplayMode::Time
                    }
                }
            } else if app_state.display_mode == DisplayMode::Time {
                if matches!(
                    event,
                    SimulatorEvent::KeyDown {
                        keycode: Keycode::SPACE | Keycode::Left | Keycode::Right,
                        ..
                    }
                ) {
                    app_state.display_mode = DisplayMode::SettingsMenu;
                }
            }
        }
    }
}
