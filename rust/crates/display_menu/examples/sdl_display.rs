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
    navigable_menu::Menu,
};

use display::navigable_menu::{Dir, ItemId, MenuItem};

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

fn build_menu() -> Menu<&'static str, MENU_SIZE> {
    let mut builder = Menu::<&'static str, MENU_SIZE>::builder();
    let node_top_1 = builder.item().unwrap();
    builder.set_value(node_top_1, "top_1").unwrap();
    let node_top_2 = builder.item().unwrap();
    builder.set_value(node_top_2, "top_2").unwrap();
    let node_top_3 = builder.item().unwrap();
    builder.set_value(node_top_3, "top_3").unwrap();
    let node_bottom_1 = builder.item().unwrap();
    builder.set_value(node_bottom_1, "bottom_1").unwrap();
    let node_bottom_2 = builder.item().unwrap();
    builder.set_value(node_bottom_2, "bottom_2").unwrap();
    let node_bottom_3 = builder.item().unwrap();
    builder.set_value(node_bottom_3, "bottom_3").unwrap();
    builder
        .arrange_within_segment(node_top_1, node_top_2)
        .unwrap();
    builder
        .arrange_within_segment(node_top_2, node_top_3)
        .unwrap();
    builder
        .arrange_within_segment(node_bottom_1, node_bottom_2)
        .unwrap();
    builder
        .arrange_within_segment(node_bottom_2, node_bottom_3)
        .unwrap();
    builder.bridge(node_top_2, node_bottom_2).unwrap();
    builder.build().unwrap()
}

#[derive(Debug)]
struct SelectedTextMenuItem<'a> {
    text: &'a str,
    is_selected: bool,
}

//impl<'a> ToDrawableListItem for TextMenuItem<'a> {
//    type Target = Text<'a, MonoTextStyle<'static, BinaryColor>>;
//
//    fn to_drawable(&self) -> DrawableListItem<Self::Target> {
//        let text = Text::new(
//            self.text,
//            Point::new(0, 0),
//            MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On),
//        );
//        if self.is_reference {
//            DrawableListItem::Reference(text)
//        } else {
//            DrawableListItem::Item(text)
//        }
//    }
//}

impl SelectedTextMenuItem<'static> {
    const fn empty() -> Self {
        SelectedTextMenuItem {
            text: "",
            is_selected: false,
        }
    }
}

impl<'a> ToDrawableListItem for SelectedTextMenuItem<'a> {
    type Target = Text<'a, MonoTextStyle<'static, BinaryColor>>;

    fn to_drawable(&self) -> DrawableListItem<Self::Target> {
        if self.text == "" {
            return DrawableListItem::Skip;
        }

        if self.is_selected {
            let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::Off);
            style.background_color = Some(BinaryColor::On);
            let text = Text::new(self.text, Point::new(0, 0), style);
            DrawableListItem::Reference(text)
        } else {
            let style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
            let text = Text::new(self.text, Point::new(0, 0), style);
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

    // Pre-allocated buffer to help render the menu items.
    let mut displayable_item_buf: [SelectedTextMenuItem; MENU_SIZE] =
        [const { SelectedTextMenuItem::empty() }; _];

    let mut current_menu_node = menu.get_init_item_id();
    'running: loop {
        display.clear(BinaryColor::Off).unwrap();
        // Display might consist of left and right panels
        // What is displayed depends strictly on which part of the menu the user is actually
        // The panels are universal, composable

        // Clean the buffer.
        for i in 0..displayable_item_buf.len() {
            displayable_item_buf[i] = SelectedTextMenuItem::empty();
        }

        {
            let mut i = 0_usize;
            for item_id in menu.iter_segment_forward(current_menu_node) {
                if let Some(text) = menu.get_item_value(item_id) {
                    let is_selected = item_id == current_menu_node;
                    displayable_item_buf[i] = SelectedTextMenuItem { text, is_selected };
                    i += 1;
                }
            }
        }

        let vertical_list = VerticalList {
            items: &displayable_item_buf,
        };
        vertical_list.draw(&mut display).unwrap();
        window.update(&display);

        for event in window.events() {
            match event {
                SimulatorEvent::Quit => break 'running,
                SimulatorEvent::KeyDown { keycode, .. } => match keycode {
                    Keycode::Up => {
                        menu.navigate_mut(&mut current_menu_node, Dir::Backward);
                    }
                    Keycode::Down => {
                        menu.navigate_mut(&mut current_menu_node, Dir::Foreward);
                    }
                    Keycode::SPACE | Keycode::Left | Keycode::Right => {
                        menu.navigate_mut(&mut current_menu_node, Dir::Switch);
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
