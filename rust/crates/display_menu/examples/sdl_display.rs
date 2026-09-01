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
    navigable_menu::{BridgeItemId, ItemId, Menu, MenuItem},
};

use display::navigable_menu::Dir;

const GREEN: Rgb888 = Rgb888::new(144, 245, 74);
const GREEN_BG: Rgb888 = Rgb888::new(12, 13, 19);
const MENU_SIZE: usize = 6;

// TODO!
enum MenuItemRenderer {}

impl Drawable for MenuItemRenderer {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        todo!()
    }
}

impl Dimensions for MenuItemRenderer {
    fn bounding_box(&self) -> embedded_graphics::primitives::Rectangle {
        todo!()
    }
}

struct MenuDetails {
    menu: Menu<&'static str, MENU_SIZE>,
    /// Converters that are a list of static functions that convert the app
    /// state into text to be displayed.
    converters: [(ItemId, MenuItemRenderer); MENU_SIZE],
}

impl MenuDetails {
    fn get_item_renderer(
        &self,
        item_id: ItemId,
        app_state: &AppState,
        is_selected: bool,
    ) -> Option<SelectedTextMenuItem> {
        for (i, renderer) in self.converters {
            if item_id == i {
                let s = renderer(&app_state, is_selected);
                return Some(s);
            }
        }
        None
    }
}

fn build_menu() -> MenuDetails {
    let mut builder = Menu::<&'static str, MENU_SIZE>::builder();
    let [gauge_1, gauge_2, toggle_menu, toggle_back, toggle_1, toggle_2] = builder.items();
    builder
        .arrange_within_level(&[gauge_1, gauge_2, toggle_menu])
        .unwrap();
    builder
        .arrange_within_level(&[toggle_back, toggle_1, toggle_2])
        .unwrap();
    builder.bridge(toggle_menu, toggle_back).unwrap();
    //builder.set_value(gau, "top_1").unwrap();
    let menu = builder.build().unwrap();
    let converters: [(ItemId, Converter); MENU_SIZE] = [
        (gauge_1, gauge_1_to_text),
        (gauge_1, gauge_1_to_text),
        (gauge_1, gauge_1_to_text),
        (gauge_1, gauge_1_to_text),
        (gauge_1, gauge_1_to_text),
        (gauge_1, gauge_1_to_text),
    ];
    MenuDetails { menu, converters }
}

fn gauge_1_to_text(app_state: &AppState, is_selected: bool) -> SelectedTextMenuItem {
    todo!()
}

#[derive(Debug)]
struct SelectedTextMenuItem<'a> {
    text: &'a str,
    is_selected: bool,
    is_referenced: bool,
}

impl SelectedTextMenuItem<'static> {
    const fn empty() -> Self {
        SelectedTextMenuItem {
            text: "",
            is_selected: false,
            is_referenced: false,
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
            if self.is_referenced {
                DrawableListItem::Reference(text)
            } else {
                DrawableListItem::Item(text)
            }
        }
    }
}

struct AppState {
    gauge_1: u32,
    gauge_2: u32,
    toggle_1: bool,
    toggle_2: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            gauge_1: Default::default(),
            gauge_2: Default::default(),
            toggle_1: Default::default(),
            toggle_2: Default::default(),
        }
    }
}

fn main() {
    type Disp = SimulatorDisplay<BinaryColor>;
    let menu_details = build_menu();
    let menu = &menu_details.menu;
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
    let mut app_state = AppState::default();

    // Pre-allocated buffer to help render the menu items.
    // The buffer is shared and MUST be cleaned before usage!
    let mut displayable_item_buf: [SelectedTextMenuItem; MENU_SIZE] =
        [const { SelectedTextMenuItem::empty() }; _];

    fn clean_buffer(buf: &mut [SelectedTextMenuItem]) {
        for slot in buf.iter_mut() {
            *slot = SelectedTextMenuItem::empty();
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
                let is_selected = current_menu_node == item_id;
                let t = menu.get_selected_text_menu_item(item_id, &app_state, is_selected);
                //if let Some(text) = menu.get_item_value(item_id) {
                //    let is_selected = item_id == current_menu_node;
                //    displayable_item_buf[i] = SelectedTextMenuItem {
                //        text,
                //        is_selected,
                //        is_referenced: false,
                //    };
                //    i += 1;
                //}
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
                    if let Some(text) = menu.get_item_value(item_id) {
                        let is_referenced = item_id == bridged_item_id;
                        displayable_item_buf[i] = SelectedTextMenuItem {
                            text,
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
