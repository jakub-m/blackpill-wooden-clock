use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    text::Text,
};
// primitives removed — node_apples now delegates to HorizontalMenu widget
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::{menu::*, widgets::VerticalMenu};

mod state_id {
    display::incremental_consts!(APPLE, ORANGE, N);
}

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

struct AppState<'a> {
    apples: usize,
    oranges: usize,
    menu: &'a mut VerticalMenu<'a>,
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;

    fn dec_apples(s: &mut AppState) {
        s.menu.change_selection(display::widgets::Dir::Prev);
    }
    fn inc_apples(s: &mut AppState) {
        s.menu.change_selection(display::widgets::Dir::Next);
    }
    fn dec_oranges(s: &mut AppState) {
        if s.oranges > 0 {
            s.oranges = s.oranges - 1;
        }
    }
    fn inc_oranges(s: &mut AppState) {
        if s.oranges < 100 {
            s.oranges = s.oranges + 1;
        }
    }

    let mut vertical_menu = VerticalMenu::new(
        &ascii::FONT_8X13,
        &[
            "ALARM", "DATE", "TIME", "DISPLAY", "SOUND", "TIMEZONE", "LOGS",
        ],
    );

    let draw_apples = |_s: &AppState, display: &mut Disp| {
        vertical_menu.draw(display).unwrap();
    };
    let node_apples = MenuNode {
        on_left: OnChange::Action(dec_apples),
        on_right: OnChange::Action(inc_apples),
        on_switch: OnChange::State(StateId(state_id::ORANGE)),
        draw: &draw_apples,
    };

    let draw_oranges = |s: &AppState, display: &mut Disp| {
        let text_style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
        Text::new(&format!("O{}", s.oranges), Point::new(0, 16), text_style)
            .draw(display)
            .unwrap();
    };
    let node_oranges = MenuNode {
        on_left: OnChange::Action(dec_oranges),
        on_right: OnChange::Action(inc_oranges),
        on_switch: OnChange::State(StateId(state_id::APPLE)),
        draw: &draw_oranges,
    };

    let mut states: [&MenuNode<'_, AppState, Disp>; state_id::N] = [&node_apples; state_id::N];
    states[state_id::APPLE] = &node_apples;
    states[state_id::ORANGE] = &node_oranges;
    let mut menu = Menu::<AppState, Disp, _> {
        states,
        current: StateId(state_id::APPLE),
    };
    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(Size::new(128, 64));

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::Custom {
            color_off: GREEN_BG,
            color_on: GREEN,
        })
        .scale(2)
        .build();

    let mut window = Window::new("SSD1309", &output_settings);

    let mut app_state = AppState {
        apples: 0,
        oranges: 0,
        menu: &mut vertical_menu,
    };
    menu.draw(&app_state, &mut display);

    'running: loop {
        window.update(&display);

        for event in window.events() {
            let redraw = match event {
                SimulatorEvent::Quit => break 'running,
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::LEFT => {
                        menu.handle(Handle::Left, &mut app_state);
                        true
                    }
                    Keycode::RIGHT => {
                        menu.handle(Handle::Right, &mut app_state);
                        true
                    }
                    Keycode::Down => {
                        menu.handle(Handle::Switch, &mut app_state);
                        true
                    }
                    Keycode::Q => break 'running,
                    _ => {
                        println!("key pressed {keycode}");
                        false
                    }
                },
                _ => false,
            };

            if redraw {
                display.clear(BinaryColor::Off).unwrap();
                menu.draw(&app_state, &mut display);
            }
        }
    }
}
