// options to add to the menu
// - set the alert
// - toggle alert
// display:
// - show humidity, temperature, pressure
// - show some pictures
use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    text::{Alignment, Text},
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use jiff::{civil::DateTime, Span};
use std::{
    io::{Cursor, Write},
    time::{SystemTime, UNIX_EPOCH},
};

use display::{
    displayable::menu_view::{draw_menu, DrawableMenuItem},
    menu::{
        build_menu, menu_text_style, DateTimeDrawableWithHighlight, Highlight, MenuDrawable,
        MenuItemType, TimeDrawableWithHighlight, MENU_SIZE,
    },
    navigable_menu::{Dir, ItemId, Menu},
};

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

type Disp = SimulatorDisplay<BinaryColor>;

/// [AppState] holds all the state of the application. There should be no other
/// state than the [AppState].
///
/// The buffers are needed to render current time and date and return a borrowed value.
/// Those borrowed values are further needed to be passed to [embedded_graphics::text::Text].
#[derive(Debug)]
struct AppState {
    /// Local wall-clock time, clock plus [AppState::offset].
    now: DateTime,
    /// Edited by the settings menu. Kept apart from the clock, because the clock
    /// is read again on every frame and would undo the edit.
    offset: Span,
    display_mode: DisplayMode,
    settings_menu: Menu<MenuItemType<'static>, MENU_SIZE>,
    /// Item of [AppState::settings_menu] that the user currently points at.
    settings_cursor: ItemId,
    /// Buffer to render current time.
    time_buffer: [u8; 8],
}

impl AppState {
    fn set_now(&mut self, clock: DateTime) {
        self.now = clock
            .checked_add(self.offset)
            .expect("date with offset is out of range");
        write!(
            Cursor::new(&mut self.time_buffer[..]),
            "{}",
            self.now.strftime("%H:%M:%S")
        )
        .expect("time fits the time buffer");
    }

    fn time_text(&self) -> &str {
        core::str::from_utf8(&self.time_buffer).expect("time buffer is ASCII")
    }
}

/// Main mode of display. Like, show main date-time, or show settings menu.
#[derive(Debug, PartialEq, Eq)]
enum DisplayMode {
    /// Default view with the actual time.
    Time,
    /// Settings menu, navigable with the knob.
    SettingsMenu,
}

fn display_time(app_state: &AppState, display: &mut Disp) {
    // FONT_10X20 is the largest mono font. Eight characters of time fit in the
    // 128 px width, and the date (10 characters) fits too.
    let style = MonoTextStyle::new(&ascii::FONT_10X20, BinaryColor::On);
    Text::with_alignment(
        app_state.time_text(),
        Point::new(64, 24),
        style,
        Alignment::Center,
    )
    .draw(display)
    .unwrap();
    DateTimeDrawableWithHighlight {
        date_time: app_state.now,
        style: Highlight::Date,
    }
    .draw(&mut display.translated(Point::new(34, 40)))
    .unwrap();
}

fn display_settings_menu(app_state: &AppState, display: &mut Disp) {
    draw_menu(
        display,
        &app_state.settings_menu,
        app_state.settings_cursor,
        app_state,
    )
    .unwrap();
}

impl DrawableMenuItem<AppState> for MenuItemType<'_> {
    fn get_drawable<'a>(
        &'a self,
        selected: bool,
        app_state: &'a AppState,
    ) -> impl Drawable<Color = BinaryColor> + Dimensions {
        match self {
            MenuItemType::StaticText(text) => {
                MenuDrawable::Text(Text::new(text, Point::zero(), menu_text_style(selected)))
            }
            MenuItemType::Time(highlight) => MenuDrawable::Time(TimeDrawableWithHighlight {
                time: app_state.now,
                style: *highlight,
            }),
            MenuItemType::Date(highlight) => MenuDrawable::Date(DateTimeDrawableWithHighlight {
                date_time: app_state.now,
                style: *highlight,
            }),
        }
    }
}

/// Current time in UTC. jiff's system clock needs its `std` feature, which would
/// break the no_std build of the library. This example runs on std, so it reads
/// the clock itself.
fn now_utc() -> DateTime {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before 1970");
    jiff::Timestamp::from_second(since_epoch.as_secs() as i64)
        .expect("timestamp out of range")
        .to_zoned(jiff::tz::TimeZone::UTC)
        .datetime()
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
        offset: Span::new(),
        time_buffer: [b' '; 8],
        display_mode: DisplayMode::Time,
        settings_menu,
        settings_cursor,
    };
    app_state.set_now(now_utc());

    'running: loop {
        app_state.set_now(now_utc());

        display.clear(BinaryColor::Off).unwrap();
        match app_state.display_mode {
            DisplayMode::Time => display_time(&app_state, &mut display),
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
                        let years = i64::from(app_state.offset.get_years()) + delta;
                        app_state.offset = app_state.offset.years(years);
                    } else if app_state.settings_cursor == menu_items.time_set.set_mm {
                        let months = i64::from(app_state.offset.get_months()) + delta;
                        app_state.offset = app_state.offset.months(months);
                    } else if app_state.settings_cursor == menu_items.time_set.set_dd {
                        let days = i64::from(app_state.offset.get_days()) + delta;
                        app_state.offset = app_state.offset.days(days);
                    } else if app_state.settings_cursor == menu_items.time_set.set_hour {
                        let hours = i64::from(app_state.offset.get_hours()) + delta;
                        app_state.offset = app_state.offset.hours(hours);
                    } else if app_state.settings_cursor == menu_items.time_set.set_minute {
                        let minutes = i64::from(app_state.offset.get_minutes()) + delta;
                        app_state.offset = app_state.offset.minutes(minutes);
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
