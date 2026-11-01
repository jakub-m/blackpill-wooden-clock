use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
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
const MENU_SIZE: usize = 15;

type Disp = SimulatorDisplay<BinaryColor>;

/// Concrete types of menu items. Like, text, particular icon, etc.
#[derive(Debug)]
enum MenuItemType<'a> {
    Text(&'a str),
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

    let [node_top_1, node_top_2, node_top_3, node_top_4, node_top_5] = builder.items();
    builder
        .set_value(node_top_1, MenuItemType::Text("top_1"))
        .unwrap();
    builder
        .set_value(node_top_2, MenuItemType::Text("top_2"))
        .unwrap();
    builder
        .set_value(node_top_3, MenuItemType::Text("top_3"))
        .unwrap();
    builder
        .set_value(node_top_4, MenuItemType::Text("top_4"))
        .unwrap();
    builder
        .set_value(node_top_5, MenuItemType::Text("top_5"))
        .unwrap();
    let [node_middle_1, node_middle_2, node_middle_3, node_middle_4, node_middle_5] =
        builder.items();
    builder
        .set_value(node_middle_1, MenuItemType::Text("middle_1"))
        .unwrap();
    builder
        .set_value(node_middle_2, MenuItemType::Text("middle_2"))
        .unwrap();
    builder
        .set_value(node_middle_3, MenuItemType::Text("middle_3"))
        .unwrap();
    builder
        .set_value(node_middle_4, MenuItemType::Text("middle_4"))
        .unwrap();
    builder
        .set_value(node_middle_5, MenuItemType::Text("middle_5"))
        .unwrap();
    let [node_bottom_1, node_bottom_2, node_bottom_3, node_bottom_4, node_bottom_5] =
        builder.items();
    builder
        .set_value(node_bottom_1, MenuItemType::Text("bottom_1"))
        .unwrap();
    builder
        .set_value(node_bottom_2, MenuItemType::Text("bottom_2"))
        .unwrap();
    builder
        .set_value(node_bottom_3, MenuItemType::Text("bottom_3"))
        .unwrap();
    builder
        .set_value(node_bottom_4, MenuItemType::Text("bottom_4"))
        .unwrap();
    builder
        .set_value(node_bottom_5, MenuItemType::Text("bottom_5"))
        .unwrap();
    builder
        .arrange_within_level(&[node_top_1, node_top_2, node_top_3, node_top_4, node_top_5])
        .unwrap();
    builder
        .arrange_within_level(&[
            node_middle_1,
            node_middle_2,
            node_middle_3,
            node_middle_4,
            node_middle_5,
        ])
        .unwrap();
    builder
        .arrange_within_level(&[
            node_bottom_1,
            node_bottom_2,
            node_bottom_3,
            node_bottom_4,
            node_bottom_5,
        ])
        .unwrap();
    builder.bridge(node_top_3, node_middle_3).unwrap();
    builder.bridge(node_middle_4, node_bottom_3).unwrap();
    builder.build().unwrap()
}

fn display_time(_app_state: &AppState, _display: &mut Disp) {
    todo!()
}

fn display_settings_menu(app_state: &AppState, display: &mut Disp) {
    draw_menu(
        display,
        &app_state.settings_menu,
        app_state.settings_cursor,
        |item| match item {
            MenuItemType::Text(text) => *text,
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
        display_mode: DisplayMode::Time,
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
