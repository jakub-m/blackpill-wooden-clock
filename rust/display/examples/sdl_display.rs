use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    text::Text,
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::menu::*;

mod state_id {
    display::incremental_consts!(FOO, BAR, N);
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;
    let mut app_state: usize = 0;
    fn increment(i: &mut usize) {
        *i = *i + 1
    }
    fn decrement(i: &mut usize) {
        if *i > 0 {
            *i = *i - 1
        }
    }

    let node_foo = MenuNode {
        on_left: OnChange::Action(decrement),
        on_right: OnChange::Action(increment),
        on_switch: OnChange::State(StateId(state_id::BAR)),
        draw: |i: &usize, display: &mut Disp| {
            let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
            Text::new(&format!(".{i}"), Point::new(0, 16), text_style)
                .draw(display)
                .unwrap();
        },
    };
    let node_bar = MenuNode {
        on_left: OnChange::Action(increment),
        on_right: OnChange::Action(decrement),
        on_switch: OnChange::State(StateId(state_id::FOO)),
        draw: |i: &usize, display: &mut Disp| {
            let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
            Text::new(&format!("!{i}"), Point::new(0, 16), text_style)
                .draw(display)
                .unwrap();
        },
    };

    let mut states: [&MenuNode<usize, Disp>; state_id::N] = [&node_foo; state_id::N];
    states[state_id::FOO] = &node_foo;
    states[state_id::BAR] = &node_bar;
    let mut menu = Menu::<usize, Disp, _> {
        states,
        current: StateId(state_id::FOO),
    };
    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(Size::new(128, 64));

    //let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    //Text::new("SSD1309 sim", Point::new(0, 16), text_style)
    //    .draw(&mut display)
    //    .unwrap();

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::Custom {
            color_off: Rgb888::new(12, 13, 19),
            color_on: Rgb888::new(144, 245, 74),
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
