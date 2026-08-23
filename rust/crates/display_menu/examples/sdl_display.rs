use embedded_graphics::{
    mono_font::{ascii, MonoFont, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    primitives::PrimitiveStyle,
    text::{self, Text},
};
// primitives removed — node_apples now delegates to HorizontalMenu widget
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::{
    displayable::{DrawableListItem, ToDrawableListItem, VerticalList},
    navigable_menu::NodeMenu,
};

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

const MENU_SIZE: usize = 6;

fn build_menu() -> NodeMenu<&'static str, MENU_SIZE> {
    let mut builder = NodeMenu::<&'static str, MENU_SIZE>::builder();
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

/// The orphan rule forbids `impl ToDrawableListItem for &str` here: both the
/// trait and `str` are foreign to the example crate. A local newtype fixes it.
struct MenuItem<'a> {
    text: &'a str,
    is_reference: bool,
}

impl<'a> ToDrawableListItem for MenuItem<'a> {
    // Second parameter of `Text` is the character style, not the color.
    type Target = Text<'a, MonoTextStyle<'static, BinaryColor>>;

    fn to_drawable(&self) -> DrawableListItem<Self::Target> {
        let text = Text::new(
            self.text,
            Point::new(0, 0),
            MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On),
        );
        if self.is_reference {
            DrawableListItem::Reference(text)
        } else {
            DrawableListItem::Item(text)
        }
    }
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;
    let menu = build_menu();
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

    let mut current_menu_node = menu.get_init_node_id();
    'running: loop {
        display.clear(BinaryColor::Off).unwrap();
        // Display might consist of left and right panels
        // What is displayed depends strictly on which part of the menu the user is actually
        // The panels are universal, composable
        let font = &ascii::FONT_6X10;
        // let text_style = MonoTextStyle::new(font, BinaryColor::On);

        // let t = Text::new("bla", Point::zero(), &text_style);

        // TODO remove iter backward??
        // TOOD gert some "iterate segment" or "iterate line" or sth like that.

        //menu.iter_foreward(menu.get_init_node_id());
        let texts = &[
            MenuItem {
                text: "1",
                is_reference: false,
            },
            MenuItem {
                text: "22",
                is_reference: false,
            },
            MenuItem {
                text: "333",
                is_reference: false,
            },
            MenuItem {
                text: "4444",
                is_reference: false,
            },
            MenuItem {
                text: "55555",
                is_reference: false,
            },
            MenuItem {
                text: "666666",
                is_reference: true,
            },
        ];
        let list = VerticalList { items: texts };

        list.draw(&mut display).unwrap();

        //vertical_list.draw(&mut display).unwrap();
        window.update(&display);

        for event in window.events() {
            match event {
                SimulatorEvent::Quit => break 'running,
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::Up => {
                        menu.move_node(&mut current_menu_node, Dir::Backward);
                    }
                    Keycode::Down => {
                        menu.move_node(&mut current_menu_node, Dir::Foreward);
                    }
                    Keycode::SPACE | Keycode::Left | Keycode::Right => {
                        menu.move_node(&mut current_menu_node, Dir::Switch);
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
