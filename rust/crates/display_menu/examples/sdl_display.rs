use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    primitives::PrimitiveStyle,
    text::Text,
};
// primitives removed — node_apples now delegates to HorizontalMenu widget
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::navigable_menu::NodeMenu;

use display::navigable_menu::{Dir, Node, NodeId};

mod state_id {
    display::incremental_consts!(APPLE, ORANGE, N);
}

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);

struct AppState {
    //apples: usize,
    //oranges: usize,
    //vertical_menu: VerticalMenu<'static>,
}

fn build_menu() -> NodeMenu<&'static str, 6> {
    let mut builder = NodeMenu::<&'static str, 6>::builder();
    let node_top_1 = builder.node().unwrap();
    builder.set_value(node_top_1, "top_1").unwrap();
    let node_top_2 = builder.node().unwrap();
    builder.set_value(node_top_2, "top_2").unwrap();
    let node_top_3 = builder.node().unwrap();
    builder.set_value(node_top_3, "top_3").unwrap();
    let node_bottom_1 = builder.node().unwrap();
    builder.set_value(node_bottom_1, "bottom_1").unwrap();
    let node_bottom_2 = builder.node().unwrap();
    builder.set_value(node_bottom_2, "bottom_2").unwrap();
    let node_bottom_3 = builder.node().unwrap();
    builder.set_value(node_bottom_3, "bottom_3").unwrap();
    builder
        .arrange_backward_forward(node_top_1, node_top_2)
        .unwrap();
    builder
        .arrange_backward_forward(node_top_2, node_top_3)
        .unwrap();
    builder
        .arrange_backward_forward(node_bottom_1, node_bottom_2)
        .unwrap();
    builder
        .arrange_backward_forward(node_bottom_2, node_bottom_3)
        .unwrap();
    builder
        .arrange_upper_lower(node_top_2, node_bottom_2)
        .unwrap();
    builder.build().unwrap()
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;
    let menu = build_menu();

    //fn dec_apples(s: &mut AppState) {
    //    s.vertical_menu.change_selection(Dir::Prev);
    //}
    //fn inc_apples(s: &mut AppState) {
    //    s.vertical_menu.change_selection(Dir::Next);
    //}
    //fn dec_oranges(s: &mut AppState) {
    //    if s.oranges > 0 {
    //        s.oranges = s.oranges - 1;
    //    }
    //}
    //fn inc_oranges(s: &mut AppState) {
    //    if s.oranges < 100 {
    //        s.oranges = s.oranges + 1;
    //    }
    //}

    //let draw_apples = |s: &AppState, display: &mut Disp| {
    //    s.vertical_menu.draw(display).unwrap();
    //};
    //let node_apples = MenuNode {
    //    on_left: OnChange::Action(dec_apples),
    //    on_right: OnChange::Action(inc_apples),
    //    on_switch: OnChange::State(StateId(state_id::ORANGE)),
    //    draw: &draw_apples,
    //};

    //let draw_oranges = |s: &AppState, display: &mut Disp| {
    //    let text_style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
    //    Text::new(&format!("O{}", s.oranges), Point::new(0, 16), text_style)
    //        .draw(display)
    //        .unwrap();
    //};
    //let node_oranges = MenuNode {
    //    on_left: OnChange::Action(dec_oranges),
    //    on_right: OnChange::Action(inc_oranges),
    //    on_switch: OnChange::State(StateId(state_id::APPLE)),
    //    draw: &draw_oranges,
    //};

    //let mut states: [&MenuNode<'_, AppState, Disp>; state_id::N] = [&node_apples; state_id::N];
    //states[state_id::APPLE] = &node_apples;
    //states[state_id::ORANGE] = &node_oranges;
    //let mut menu = Menu::<AppState, Disp, _> {
    //    states,
    //    current: StateId(state_id::APPLE),
    //};

    let mut display: Disp = SimulatorDisplay::<BinaryColor>::new(Size::new(128, 64));

    let output_settings = OutputSettingsBuilder::new()
        .theme(BinaryColorTheme::Custom {
            color_off: GREEN_BG,
            color_on: GREEN,
        })
        .scale(2)
        .build();

    let mut window = Window::new("SSD1309", &output_settings);

    //let mut app_state = AppState {
    //    apples: 0,
    //    oranges: 0,
    //    vertical_menu: VerticalMenu::new(
    //        &ascii::FONT_8X13,
    //        &[
    //            "ALARM", "DATE", "TIME", "DISPLAY", "SOUND", "TIMEZONE", "LOGS",
    //        ],
    //    ),
    //};
    //menu.draw(&app_state, &mut display);

    let mut current_menu_node = menu.get_init_node_id();
    'running: loop {
        window.update(&display);
        for event in window.events() {
            let redraw = match event {
                SimulatorEvent::Quit => break 'running,
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::Up => {
                        menu.move_node(&mut current_menu_node, Dir::Backward);
                        true
                    }
                    Keycode::Down => {
                        menu.move_node(&mut current_menu_node, Dir::Foreward);
                        true
                    }
                    Keycode::SPACE => {
                        menu.move_node(&mut current_menu_node, Dir::Switch);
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
                let pos = Point::new(10, 10);
                let text_style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
                if let Some(value) = menu.get_node_value(current_menu_node) {
                    Text::new(value, pos, text_style)
                        .draw(&mut display)
                        .unwrap();
                } else {
                    Text::new("?", pos, text_style).draw(&mut display).unwrap();
                }
            }
        }
    }
}
