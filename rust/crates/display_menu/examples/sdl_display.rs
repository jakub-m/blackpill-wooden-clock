use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    text::Text,
};
use embedded_graphics_simulator::{
    sdl2::Keycode, BinaryColorTheme, OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent,
    Window,
};

use display::{
    displayable::{DrawableListItem, ToDrawableListItem, VerticalList},
    navigable_menu::{BridgeItemId, ItemId, Menu},
};

use display::navigable_menu::Dir;

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);
const MENU_SIZE: usize = 15;

/// Concrete types of menu items. Like, text, particular icon, etc.
#[derive(Debug)]
enum MenuItemType<'a> {
    Text(&'a str),
}

fn build_menu<'a>() -> Menu<MenuItemType<'a>, MENU_SIZE> {
    let mut builder = Menu::<MenuItemType<'a>, MENU_SIZE>::builder();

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

#[derive(Debug)]
struct VerticalListDisplayableItem<'a> {
    /// `None` marks an unused slot in the buffer, which is skipped when drawing.
    text: Option<MenuItemType<'a>>,
    is_selected: bool,
    is_referenced: bool,
}

impl<'a> VerticalListDisplayableItem<'a> {
    const fn empty() -> Self {
        VerticalListDisplayableItem {
            text: None,
            is_selected: false,
            is_referenced: false,
        }
    }
}

impl<'a> ToDrawableListItem for VerticalListDisplayableItem<'a> {
    type Target = Text<'a, MonoTextStyle<'static, BinaryColor>>;

    fn to_drawable(&self) -> DrawableListItem<Self::Target> {
        let text: &'a str = match &self.text {
            Some(MenuItemType::Text(text)) => *text,
            None => return DrawableListItem::Skip,
        };

        if self.is_selected {
            let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::Off);
            style.background_color = Some(BinaryColor::On);
            let text = Text::new(text, Point::new(0, 0), style);
            DrawableListItem::Reference(text)
        } else {
            let style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::On);
            let text = Text::new(text, Point::new(0, 0), style);
            if self.is_referenced {
                DrawableListItem::Reference(text)
            } else {
                DrawableListItem::Item(text)
            }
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
    // The buffer is shared and MUST be cleaned before usage!
    let mut displayable_item_buf: [VerticalListDisplayableItem; MENU_SIZE] =
        [const { VerticalListDisplayableItem::empty() }; _];

    fn clean_buffer(buf: &mut [VerticalListDisplayableItem]) {
        for slot in buf.iter_mut() {
            *slot = VerticalListDisplayableItem::empty();
        }
    }

    let mut current_menu_node = menu.get_init_item_id();
    'running: loop {
        display.clear(BinaryColor::Off).unwrap();
        // Display might consist of left and right panels
        // What is displayed depends strictly on which part of the menu the user is actually
        // The panels are universal, composable

        {
            clean_buffer(&mut displayable_item_buf);

            let mut i = 0_usize;
            for item_id in menu.iter_level(current_menu_node) {
                if let Some(MenuItemType::Text(text)) = menu.get_item_value(item_id) {
                    let is_selected = item_id == current_menu_node;
                    displayable_item_buf[i] = VerticalListDisplayableItem {
                        text: Some(MenuItemType::Text(*text)),
                        is_selected,
                        is_referenced: false,
                    };
                    i += 1;
                }
            }

            let vertical_list = VerticalList {
                items: &displayable_item_buf,
            };
            vertical_list.draw(&mut display).unwrap();
        }

        {
            // Display right panel
            if let Some(BridgeItemId::Lower(bridged_item_id)) = menu.get_bridge(current_menu_node) {
                clean_buffer(&mut displayable_item_buf);

                let mut i = 0_usize;
                for item_id in menu.iter_level(bridged_item_id) {
                    if let Some(MenuItemType::Text(text)) = menu.get_item_value(item_id) {
                        let is_referenced = item_id == bridged_item_id;
                        displayable_item_buf[i] = VerticalListDisplayableItem {
                            text: Some(MenuItemType::Text(*text)),
                            is_selected: false,
                            is_referenced,
                        };
                        i += 1;
                    }
                }

                let vertical_list = VerticalList {
                    items: &displayable_item_buf,
                };
                let mut display =
                    display.translated(Point::new(display.bounding_box().size.width as i32 / 2, 0));
                vertical_list.draw(&mut display).unwrap();
            }
        }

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
                        menu.navigate_mut(&mut current_menu_node, Dir::Bridge);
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
