//! Draws a [Menu] as two vertical panels. The left panel lists the level of the
//! current item. The right panel lists the level the current item is bridged to,
//! if any.

use embedded_graphics::{
    mono_font::{ascii, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};

use crate::{
    displayable::{DrawableListItem, ToDrawableListItem, VerticalList},
    navigable_menu::{BridgeItemId, ItemId, Menu},
};

/// One row of a menu panel. A row without text is an unused slot and is skipped
/// when drawing, so a panel can hold fewer items than its buffer size.
#[derive(Debug)]
pub struct MenuRow<'a> {
    text: Option<&'a str>,
    is_selected: bool,
    is_referenced: bool,
}

impl<'a> MenuRow<'a> {
    const EMPTY: Self = MenuRow {
        text: None,
        is_selected: false,
        is_referenced: false,
    };
}

impl<'a> ToDrawableListItem for MenuRow<'a> {
    type Target = Text<'a, MonoTextStyle<'static, BinaryColor>>;

    fn to_drawable(&self) -> DrawableListItem<Self::Target> {
        let text = match self.text {
            Some(text) => text,
            None => return DrawableListItem::Skip,
        };

        // The selected row is drawn inverted, so the cursor stays visible on a
        // lit background.
        if self.is_selected {
            let mut style = MonoTextStyle::new(&ascii::FONT_6X10, BinaryColor::Off);
            style.background_color = Some(BinaryColor::On);
            DrawableListItem::Reference(Text::new(text, Point::new(0, 0), style))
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

/// Draws the menu around `current`. `text_of` turns the value of an item into the
/// text shown for it. `N` is the menu size, which bounds the rows per panel.
/// - `D` is the draw target.
/// - `T` is hold in the menu item.
/// - `F` is a function to get text to be displayed for particular menu item.
/// - `S` is the state of the app.
/// - `N` is number of elements in the menu.
pub fn draw_menu<'s, D, T, F, S, const N: usize>(
    display: &mut D,
    menu: &Menu<T, N>,
    current: ItemId,
    app_state: &'s S,
    text_of: F,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor> + Dimensions,
    F: Fn(&T, &'s S) -> &'s str,
{
    let mut left_rows = [MenuRow::EMPTY; N];
    let mut count = 0;
    for item_id in menu.iter_level(current) {
        if let Some(item) = menu.get_item_value(item_id) {
            left_rows[count] = MenuRow {
                text: Some(text_of(item, app_state)),
                is_selected: item_id == current,
                is_referenced: false,
            };
            count += 1;
        }
    }
    VerticalList { items: &left_rows }.draw(display)?;

    // Only bridged items have a right panel, so the panel is drawn at the
    // horizontal midpoint of the display.
    if let Some(BridgeItemId::Lower(bridged_item_id)) = menu.get_bridge(current) {
        let mut right_rows = [MenuRow::EMPTY; N];
        let mut count = 0;
        for item_id in menu.iter_level(bridged_item_id) {
            if let Some(item) = menu.get_item_value(item_id) {
                right_rows[count] = MenuRow {
                    text: Some(text_of(item, &app_state)),
                    is_selected: false,
                    is_referenced: item_id == bridged_item_id,
                };
                count += 1;
            }
        }
        let offset = Point::new(display.bounding_box().size.width as i32 / 2, 0);
        VerticalList { items: &right_rows }.draw(&mut display.translated(offset))?;
    }

    Ok(())
}
