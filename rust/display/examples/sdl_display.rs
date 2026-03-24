use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    primitives::{Polyline, PrimitiveStyle},
    text::Text,
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::menu::*;

mod state_id {
    display::incremental_consts!(APPLE, ORANGE, N);
}

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

struct AppState {
    apples: usize,
    oranges: usize,
}

impl AppState {
    fn new() -> Self {
        AppState {
            apples: 0,
            oranges: 0,
        }
    }
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;

    let mut app_state = AppState::new();
    fn dec_apples(s: &mut AppState) {
        if s.apples > 0 {
            s.apples = s.apples - 1;
        }
    }
    fn inc_apples(s: &mut AppState) {
        if s.apples < 100 {
            s.apples = s.apples + 1;
        }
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

    let node_apples = MenuNode {
        on_left: OnChange::Action(dec_apples),
        on_right: OnChange::Action(inc_apples),
        on_switch: OnChange::State(StateId(state_id::ORANGE)),
        draw: |s: &AppState, display: &mut Disp| {
            let font = &FONT_6X10;
            let h = font.character_size.width as i32;
            let h2 = h / 2;
            let w = font.character_size.height as i32;
            let w2 = w / 2;
            let w4 = w / 4;
            let text_style = MonoTextStyle::new(font, BinaryColor::On);
            let text = format!("A{}", s.apples);
            let point = Point::new(16, 16);
            Text::new(&text, point, text_style).draw(display).unwrap();
            let line_style = PrimitiveStyle::with_stroke(BinaryColor::On, 1);
            let p = |x, y| Point::new(x, y);
            Polyline::new(&[p(w4 * 0, h), p(w4 * 1, h), p(w4, 0), p(w4 * 2, 0)])
                .translate(point + p(-w2 - w4, -h + h / 4))
                .into_styled(line_style)
                .draw(display)
                .unwrap();
        },
    };

    let node_oranges = MenuNode {
        on_left: OnChange::Action(dec_oranges),
        on_right: OnChange::Action(inc_oranges),
        on_switch: OnChange::State(StateId(state_id::APPLE)),
        draw: |s: &AppState, display: &mut Disp| {
            let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
            Text::new(&format!("O{}", s.oranges), Point::new(0, 16), text_style)
                .draw(display)
                .unwrap();
        },
    };

    let mut states: [&MenuNode<AppState, Disp>; state_id::N] = [&node_apples; state_id::N];
    states[state_id::APPLE] = &node_apples;
    states[state_id::ORANGE] = &node_oranges;
    let mut menu = Menu::<AppState, Disp, _> {
        states,
        current: StateId(state_id::APPLE),
    };
    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(Size::new(128, 64));

    //let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    //Text::new("SSD1309 sim", Point::new(0, 16), text_style)
    //    .draw(&mut display)
    //    .unwrap();

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::Custom {
            color_off: GREEN_BG,
            color_on: GREEN,
        })
        .scale(4)
        .build();

    let mut window = Window::new("SSD1309", &output_settings);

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
