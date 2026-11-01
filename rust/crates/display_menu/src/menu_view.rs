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
    displayable::draw_vertical_list,
    navigable_menu::{BridgeItemId, ItemId, Menu},
};

/// Draws the menu around `current`. `text_of` turns the value of an item into the
/// text shown for it.
/// - `D` is the draw target.
/// - `T` is the value held by the menu items.
/// - `F` is a function to get text to be displayed for particular menu item.
/// - `S` is the state of the app.
/// - `N` is the maximum number of elements in the menu.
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
    T: Drawable + Dimensions,
{
    let font = &ascii::FONT_6X10;
    let style = MonoTextStyle::new(font, BinaryColor::On);
    let mut selected_style = MonoTextStyle::new(font, BinaryColor::Off);
    selected_style.background_color = Some(BinaryColor::On);

    // Unused slots keep an empty text. Only the first `count` are drawn.
    let mut left_texts: [Text<'s, MonoTextStyle<'static, BinaryColor>>; N] =
        core::array::from_fn(|_| Text::new("", Point::zero(), style));
    let mut count = 0;
    let mut selected = None;
    for item_id in menu.iter_level(current) {
        if let Some(item) = menu.get_item_value(item_id) {
            let is_selected = item_id == current;
            if is_selected {
                selected = Some(count);
            }
            let style = if is_selected { selected_style } else { style };
            left_texts[count] = Text::new(text_of(item, app_state), Point::zero(), style);
            count += 1;
        }
    }
    draw_vertical_list(&left_texts[..count], selected, display)?;

    // Only bridged items have a right panel, so the panel is drawn at the
    // horizontal midpoint of the display. The bridged item is the centred one.
    if let Some(BridgeItemId::Lower(bridged_item_id)) = menu.get_bridge(current) {
        let mut right_texts: [Text<'s, MonoTextStyle<'static, BinaryColor>>; N] =
            core::array::from_fn(|_| Text::new("", Point::zero(), style));
        let mut count = 0;
        let mut referenced = None;
        for item_id in menu.iter_level(bridged_item_id) {
            if let Some(item) = menu.get_item_value(item_id) {
                if item_id == bridged_item_id {
                    referenced = Some(count);
                }
                right_texts[count] = Text::new(text_of(item, app_state), Point::zero(), style);
                count += 1;
            }
        }
        let offset = Point::new(display.bounding_box().size.width as i32 / 2, 0);
        draw_vertical_list(
            &right_texts[..count],
            referenced,
            &mut display.translated(offset),
        )?;
    }

    Ok(())
}
