use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    primitives::Rectangle,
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
    displayable::menu_view::{draw_menu, DrawableMenuItem},
    navigable_menu::{ItemId, Menu, MenuItem},
};

use display::navigable_menu::Dir;

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);
const MENU_SIZE: usize = 13;

type Disp = SimulatorDisplay<BinaryColor>;

/// Concrete types of menu items. Like, text, particular icon, etc.
#[derive(Debug)]
enum MenuItemType<'a> {
    /// A static text.
    StaticText(&'a str),
    // Displays time in the settings menu.
    Time(TimeHighlight),
    // Displays date in the settings menu.
    Date(Highlight),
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
    }

    fn time_text(&self) -> &str {
        core::str::from_utf8(&self.time_buffer).expect("time buffer is ASCII")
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

    // main menu
    let [node_back_to_main, node_set_datetime] = builder.items();
    builder
        .arrange_within_level(&[node_back_to_main, node_set_datetime])
        .unwrap();
    builder
        .set_value(node_back_to_main, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_set_datetime, MenuItemType::StaticText("set time"))
        .unwrap();

    // set time
    let [node_set_datetime_back, node_year, node_month, node_day, node_set_yy, node_set_mm, node_set_dd, node_hour, node_minute, node_set_hour, node_set_minute] =
        builder.items();
    builder
        .bridge(node_set_datetime, node_set_datetime_back)
        .unwrap();
    builder
        .arrange_within_level(&[
            node_set_datetime_back,
            node_year,
            node_month,
            node_day,
            node_hour,
            node_minute,
        ])
        .unwrap();
    builder
        .set_value(node_set_datetime_back, MenuItemType::StaticText("back"))
        .unwrap();
    builder
        .set_value(node_year, MenuItemType::StaticText("year"))
        .unwrap();
    builder
        .set_value(node_month, MenuItemType::StaticText("month"))
        .unwrap();
    builder
        .set_value(node_day, MenuItemType::StaticText("day"))
        .unwrap();
    builder
        .set_value(node_hour, MenuItemType::StaticText("hour"))
        .unwrap();
    builder
        .set_value(node_minute, MenuItemType::StaticText("minute"))
        .unwrap();

    builder.bridge(node_year, node_set_yy).unwrap();
    builder
        .set_value(node_set_yy, MenuItemType::Date(Highlight::DateHiYear))
        .unwrap();
    builder.bridge(node_month, node_set_mm).unwrap();
    builder
        .set_value(node_set_mm, MenuItemType::Date(Highlight::DateHiMonth))
        .unwrap();
    builder.bridge(node_day, node_set_dd).unwrap();
    builder
        .set_value(node_set_dd, MenuItemType::Date(Highlight::DateHiDay))
        .unwrap();
    builder.bridge(node_hour, node_set_hour).unwrap();
    builder
        .set_value(node_set_hour, MenuItemType::Time(TimeHighlight::TimeHiHour))
        .unwrap();
    builder.bridge(node_minute, node_set_minute).unwrap();
    builder
        .set_value(
            node_set_minute,
            MenuItemType::Time(TimeHighlight::TimeHiMinute),
        )
        .unwrap();

    builder.build().unwrap()
}

// node_set_time
//   node_set_time_back
//   node_year
//     node_set_yy
//   node_month
//     node_set_mm
//   node_day
//     node_set_dd
//   node_hour
//   node_minute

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

fn menu_text_style(selected: bool) -> MonoTextStyle<'static, BinaryColor> {
    let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
    if selected {
        style.text_color = Some(BinaryColor::Off);
        style.background_color = Some(BinaryColor::On);
    }
    style
}

/// Parts of a date that can be highlighted. The highlighted characters are drawn
/// in reverse colours.
#[derive(Debug, Clone, Copy)]
enum Highlight {
    /// Show date only.
    Date,
    /// Show date, highlight year.
    DateHiYear,
    /// Show date, highlight month.
    DateHiMonth,
    /// Show date, highlight day.
    DateHiDay,
}

impl Highlight {
    fn highlighted_chars(&self) -> core::ops::Range<usize> {
        match self {
            Highlight::Date => 0..0,
            Highlight::DateHiYear => 0..4,
            Highlight::DateHiMonth => 5..7,
            Highlight::DateHiDay => 8..10,
        }
    }
}

const DATE_TIME_DRAWABLE_BUFFER_SIZE: usize = 10;

struct DateTimeDrawableWithHighlight {
    date_time: DateTime,
    /// Says which part of the date is highlighted.
    style: Highlight,
}

fn ymd_text(date_time: DateTime, buffer: &mut [u8; DATE_TIME_DRAWABLE_BUFFER_SIZE]) -> &str {
    write!(
        Cursor::new(&mut buffer[..]),
        "{}",
        date_time.strftime("%Y-%m-%d")
    )
    .expect("date fits the buffer");
    core::str::from_utf8(buffer).expect("date is ASCII")
}

fn draw_highlighted_chars<D>(
    target: &mut D,
    text: &str,
    highlighted: core::ops::Range<usize>,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor>,
{
    let font = &ascii::FONT_6X10;
    let advance = (font.character_size.width + font.character_spacing) as i32;
    for index in 0..text.len() {
        Text::new(
            &text[index..index + 1],
            Point::new(index as i32 * advance, 0),
            menu_text_style(highlighted.contains(&index)),
        )
        .draw(target)?;
    }
    Ok(())
}

fn highlighted_text_bounding_box(char_count: u32) -> Rectangle {
    let font = &ascii::FONT_6X10;
    let advance = font.character_size.width + font.character_spacing;
    Rectangle::new(
        Point::zero(),
        Size::new(advance * char_count, font.character_size.height),
    )
}

impl Drawable for DateTimeDrawableWithHighlight {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let mut buffer = [0u8; DATE_TIME_DRAWABLE_BUFFER_SIZE];
        let text = ymd_text(self.date_time, &mut buffer);
        draw_highlighted_chars(target, text, self.style.highlighted_chars())
    }
}

impl Dimensions for DateTimeDrawableWithHighlight {
    fn bounding_box(&self) -> Rectangle {
        highlighted_text_bounding_box(DATE_TIME_DRAWABLE_BUFFER_SIZE as u32)
    }
}

/// Parts of the time that can be highlighted. The highlighted characters are drawn
/// in reverse colours.
#[derive(Debug, Clone, Copy)]
enum TimeHighlight {
    /// Show time only.
    Time,
    /// Show time, highlight hour.
    TimeHiHour,
    /// Show time, highlight minute.
    TimeHiMinute,
}

impl TimeHighlight {
    fn highlighted_chars(&self) -> core::ops::Range<usize> {
        match self {
            TimeHighlight::Time => 0..0,
            TimeHighlight::TimeHiHour => 0..2,
            TimeHighlight::TimeHiMinute => 3..5,
        }
    }
}

const TIME_DRAWABLE_BUFFER_SIZE: usize = 5;

struct TimeDrawableWithHighlight {
    time: DateTime,
    /// Says which part of the time is highlighted.
    style: TimeHighlight,
}

fn hh_mm_text(time: DateTime, buffer: &mut [u8; TIME_DRAWABLE_BUFFER_SIZE]) -> &str {
    write!(Cursor::new(&mut buffer[..]), "{}", time.strftime("%H:%M"))
        .expect("HH:MM fits the buffer");
    core::str::from_utf8(buffer).expect("HH:MM is ASCII")
}

impl Drawable for TimeDrawableWithHighlight {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let mut buffer = [0u8; TIME_DRAWABLE_BUFFER_SIZE];
        let text = hh_mm_text(self.time, &mut buffer);
        draw_highlighted_chars(target, text, self.style.highlighted_chars())
    }
}

impl Dimensions for TimeDrawableWithHighlight {
    fn bounding_box(&self) -> Rectangle {
        highlighted_text_bounding_box(TIME_DRAWABLE_BUFFER_SIZE as u32)
    }
}

enum MenuDrawable<'a> {
    Text(Text<'a, MonoTextStyle<'static, BinaryColor>>),
    Time(TimeDrawableWithHighlight),
    Date(DateTimeDrawableWithHighlight),
}

impl Drawable for MenuDrawable<'_> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        match self {
            MenuDrawable::Text(text) => text.draw(target).map(|_| ()),
            MenuDrawable::Time(time) => time.draw(target),
            MenuDrawable::Date(date) => date.draw(target),
        }
    }
}

impl Dimensions for MenuDrawable<'_> {
    fn bounding_box(&self) -> Rectangle {
        match self {
            MenuDrawable::Text(text) => text.bounding_box(),
            MenuDrawable::Time(time) => time.bounding_box(),
            MenuDrawable::Date(date) => date.bounding_box(),
        }
    }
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

    let settings_menu = build_menu();
    let settings_cursor = settings_menu.get_init_item_id();
    let mut app_state = AppState {
        now: now_utc(),
        time_buffer: [b' '; 8],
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
