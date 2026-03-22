use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use crate::menu::*;

macro_rules! incremental_consts {
    (@step $idx:expr,) => {};
    (@step $idx:expr, $name:ident $(, $rest:ident)*) => {
        pub const $name: usize = { $idx };
        incremental_consts!(@step $idx + 1, $($rest),*);
    };
    ($($name:ident),+ $(,)?) => {
        incremental_consts!(@step 0, $($name),+);
    };
}

mod menu {
    #[derive(Clone, Copy)]
    pub struct StateId(pub usize); // TODO this should not be public probably.

    /// Contains array of [State]s.
    /// `Output` is used to draw the state to (screen, stdout).
    /// `State` is state of the app that is accessible, and can be modified, by a [MenuNode].
    pub struct Menu<'s, State, Output, const N: usize> {
        pub current: StateId,
        pub states: [&'s MenuNode<State, Output>; N],
    }

    impl<'s, State, Output, const N: usize> Menu<'s, State, Output, N> {
        // TODO return result
        pub fn draw(&self, state: &State, display: &mut Output) {
            let s = self.get_current_state();
            (s.draw)(state, display)
        }

        pub fn handle(&mut self, event: Handle, state: &mut State) {
            let s = self.get_current_state();
            let handler = match event {
                Handle::Left => &s.on_left,
                Handle::Right => &s.on_right,
                Handle::Switch => &s.on_switch,
            };
            match handler {
                OnChange::None => {}
                OnChange::State(next_state) => self.current = *next_state,
                OnChange::Action(action_handler) => action_handler(state),
            }
        }

        fn get_current_state(&self) -> &MenuNode<State, Output> {
            self.states.get(self.current.0).unwrap() // TODO no unwrap. Add "must use result".
        }
        //
        //        match n {
        //            NodeOption::None => {}
        //            NodeOption::Action(action) => action.act(),
        //            NodeOption::Node(node) => self.current = node,
        //        }
        //    }
        //}
    }

    pub enum OnChange<State> {
        None,
        State(StateId),
        Action(fn(&mut State)), // TODO return Result from Action Handler, must use return value.
    }

    /// If all the possible visual states of the menu are "nodes" this
    /// is a single such a node.
    pub struct MenuNode<State, Output> {
        pub on_left: OnChange<State>,
        pub on_right: OnChange<State>,
        pub on_switch: OnChange<State>,
        // TODO return Result
        pub draw: fn(&State, &mut Output),
    }

    #[derive(Debug, Clone, Copy)]
    pub enum Handle {
        Left,
        Right,
        Switch,
    }
}

mod state_id {
    incremental_consts!(START, N);
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;
    let mut app_state: usize = 0;
    fn increment(i: &mut usize) {
        *i = *i + 1
    }
    fn decrement(i: &mut usize) {
        *i = *i - 1
    }

    let start = MenuNode {
        on_left: OnChange::Action(decrement),
        on_right: OnChange::Action(increment),
        on_switch: OnChange::None,
        draw: |i: &usize, display: &mut Disp| {
            let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
            Text::new(&format!("{i}"), Point::new(0, 16), text_style)
                .draw(display)
                .unwrap();
        },
    };

    let mut states: [&MenuNode<usize, Disp>; state_id::N] = [&start];
    states[state_id::START] = &start;
    let mut menu = Menu::<usize, Disp, _> {
        states,
        current: StateId(state_id::START),
    };
    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(Size::new(128, 64));

    //let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    //Text::new("SSD1309 sim", Point::new(0, 16), text_style)
    //    .draw(&mut display)
    //    .unwrap();

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::OledBlue)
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
