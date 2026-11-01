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

use display::{
    menu_view::draw_menu,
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
    /// Displays time in the settings menu.
    Time,
    /// Displays date in the settings menu.
    Date,
}

/// [AppState] holds all the state of the application. There should be no other
/// state than the [AppState].
struct AppState {
    /// Local wall-clock time.
    now: DateTime,
    display_mode: DisplayMode,
    settings_menu: Menu<MenuItemType<'static>, MENU_SIZE>,
    /// Item of [AppState::settings_menu] that the user currently points at.
    settings_cursor: ItemId,
}

/// Main mode of display. Like, show main date-time, or show settings menu.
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
        .set_value(node_time_setting, MenuItemType::StaticText("todo set time"))
        .unwrap();
    builder
        .set_value(node_date_setting, MenuItemType::StaticText("todo set date"))
        .unwrap();
    builder.bridge(node_set_time, node_time_setting).unwrap();
    builder.bridge(node_set_date, node_date_setting).unwrap();
    builder.build().unwrap()
}

fn display_time(app_state: &AppState, display: &mut Disp) {
    // FONT_10X20 is the largest mono font. Eight characters of time fit in the
    // 128 px width, and the date (10 characters) fits too.
    let style = MonoTextStyle::new(&ascii::FONT_10X20, BinaryColor::On);
    let time = app_state.now.strftime("%H:%M:%S").to_string();
    let date = app_state.now.strftime("%Y-%m-%d").to_string();

    Text::with_alignment(&time, Point::new(64, 24), style, Alignment::Center)
        .draw(display)
        .unwrap();
    Text::with_alignment(&date, Point::new(64, 50), style, Alignment::Center)
        .draw(display)
        .unwrap();
}

fn display_settings_menu(app_state: &AppState, display: &mut Disp) {
    draw_menu(
        display,
        &app_state.settings_menu,
        app_state.settings_cursor,
        app_state,
        |item, _app_state| match item {
            MenuItemType::StaticText(text) => *text,
            MenuItemType::Time => todo!(),
            MenuItemType::Date => todo!(),
        },
    )
    .unwrap();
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
        now: jiff::Zoned::now().datetime(),
        display_mode: DisplayMode::SettingsMenu,
        settings_menu,
        settings_cursor,
    };

    'running: loop {
        app_state.now = jiff::Zoned::now().datetime();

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
