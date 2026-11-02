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

use jiff::civil::DateTime;
use std::{
    io::{Cursor, Write},
    time::{SystemTime, UNIX_EPOCH},
};

use display::{
    menu_view::{draw_menu, DrawableMenuItem},
    navigable_menu::{ItemId, Menu},
};

use display::navigable_menu::Dir;

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);
const MENU_SIZE: usize = 5;

type Disp = SimulatorDisplay<BinaryColor>;

/// Concrete types of menu items. Like, text, particular icon, etc.
#[derive(Debug)]
enum MenuItemType<'a> {
    /// A static text.
    StaticText(&'a str),
    // Displays time in the settings menu.
    Time,
    // Displays date in the settings menu.
    Date,
}

/// [AppState] holds all the state of the application. There should be no other
/// state than the [AppState].
///
/// The buffers are needed to render current time and date and return a borrowed value.
/// Those borrowed values are further needed to be passed to [embedded_graphics::text::Text].
#[derive(Debug)]
struct AppState {
    /// Local wall-clock time.
    now: DateTime,
    display_mode: DisplayMode,
    settings_menu: Menu<MenuItemType<'static>, MENU_SIZE>,
    /// Item of [AppState::settings_menu] that the user currently points at.
    settings_cursor: ItemId,
    /// Buffer to render current time.
    time_buffer: [u8; 8],
    /// Buffer to render current date.
    date_buffer: [u8; 10],
}

impl AppState {
    fn set_now(&mut self, now: DateTime) {
        self.now = now;
        write!(
            Cursor::new(&mut self.time_buffer[..]),
            "{}",
            now.strftime("%H:%M:%S")
        )
        .expect("time fits the time buffer");
        write!(
            Cursor::new(&mut self.date_buffer[..]),
            "{}",
            now.strftime("%Y-%m-%d")
        )
        .expect("date fits the date buffer");
    }

    fn time_text(&self) -> &str {
        core::str::from_utf8(&self.time_buffer).expect("time buffer is ASCII")
    }

    fn date_text(&self) -> &str {
        core::str::from_utf8(&self.date_buffer).expect("date buffer is ASCII")
    }
}

/// Main mode of display. Like, show main date-time, or show settings menu.
#[derive(Debug)]
enum DisplayMode {
    /// Default view with the actual time.
    Time,
    /// Settings menu, navigable with the knob.
    SettingsMenu,
}

fn build_menu() -> Menu<MenuItemType<'static>, MENU_SIZE> {
    let mut builder = Menu::<MenuItemType<'static>, MENU_SIZE>::builder();

    let [node_back_to_main, node_set_time, node_set_date] = builder.items();
    builder
        .arrange_within_level(&[node_back_to_main, node_set_time, node_set_date])
        .unwrap();
    builder
        .set_value(node_back_to_main, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_set_time, MenuItemType::StaticText("set time"))
        .unwrap();
    builder
        .set_value(node_set_date, MenuItemType::StaticText("set date"))
        .unwrap();
    let [node_time_setting, node_date_setting] = builder.items();
    builder
        .set_value(node_time_setting, MenuItemType::Time)
        .unwrap();
    builder
        .set_value(node_date_setting, MenuItemType::Date)
        .unwrap();
    builder.bridge(node_set_time, node_time_setting).unwrap();
    builder.bridge(node_set_date, node_date_setting).unwrap();
    builder.build().unwrap()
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
    Text::with_alignment(
        app_state.date_text(),
        Point::new(64, 50),
        style,
        Alignment::Center,
    )
    .draw(display)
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

fn menu_text_style(selected: bool) -> MonoTextStyle<'static, BinaryColor> {
    let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
    if selected {
        style.text_color = Some(BinaryColor::Off);
        style.background_color = Some(BinaryColor::On);
    }
    style
}

impl DrawableMenuItem<AppState> for MenuItemType<'_> {
    fn get_drawable<'a>(
        &'a self,
        selected: bool,
        app_state: &'a AppState,
    ) -> impl Drawable<Color = BinaryColor> + Dimensions {
        match self {
            MenuItemType::StaticText(text) => {
                Text::new(text, Point::zero(), menu_text_style(selected))
            }
            MenuItemType::Time => Text::new(
                app_state.time_text(),
                Point::zero(),
                menu_text_style(selected),
            ),
            MenuItemType::Date => Text::new(
                app_state.date_text(),
                Point::zero(),
                menu_text_style(selected),
            ),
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

    let settings_menu = build_menu();
    let settings_cursor = settings_menu.get_init_item_id();
    let mut app_state = AppState {
        now: now_utc(),
        time_buffer: [b' '; 8],
        date_buffer: [b' '; 10],
        display_mode: DisplayMode::SettingsMenu,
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
            match event {
                SimulatorEvent::Quit => break 'running,
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::Up => {
                        app_state
                            .settings_menu
                            .navigate_mut(&mut app_state.settings_cursor, Dir::Backward);
                    }
                    Keycode::Down => {
                        app_state
                            .settings_menu
                            .navigate_mut(&mut app_state.settings_cursor, Dir::Foreward);
                    }
                    Keycode::SPACE | Keycode::Left | Keycode::Right => {
                        app_state
                            .settings_menu
                            .navigate_mut(&mut app_state.settings_cursor, Dir::Bridge);
                    }
                    Keycode::Q => break 'running,
                    _ => {
                        println!("key pressed {keycode}");
                    }
                },
                _ => (),
            };
        }
    }
}
