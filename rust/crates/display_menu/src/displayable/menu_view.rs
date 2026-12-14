//! Draws a [Menu] as two vertical panels. The left panel lists the level of the
//! current item. The right panel lists the level the current item is bridged to,
//! if any.

use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

use crate::{
    displayable::draw_vertical_list,
    navigable_menu::{BridgeItemId, ItemId, Menu},
};

/// Get [Drawable] menu item given the app state [S]. This allows custom text or
/// icon for the menu item dependant on the state of the app.
pub trait DrawableMenuItem<S> {
    fn get_drawable<'a>(
        &'a self,
        selected: bool,
        app_state: &'a S,
    ) -> impl Drawable<Color = BinaryColor> + Dimensions;

    /// A full screen item is drawn alone, in place of the whole menu, when it is
    /// the current item.
    fn is_full_screen(&self) -> bool {
        false
    }
}

pub fn draw_menu<D, T, S, const N: usize>(
    display: &mut D,
    menu: &Menu<T, N>,
    current: ItemId,
    app_state: &S,
) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor> + Dimensions,
    T: DrawableMenuItem<S>,
{
    if let Some(item) = menu.get_item_value(current) {
        if item.is_full_screen() {
            return item.get_drawable(true, app_state).draw(display).map(|_| ());
        }
    }

    let mut left: [Slot<_>; N] = core::array::from_fn(|_| Slot::Empty);
    let mut count = 0;
    let mut selected = None;
    for item_id in menu.iter_level(current) {
        if let Some(item) = menu.get_item_value(item_id) {
            if item_id == current {
                selected = Some(count);
            }
            left[count] = Slot::Item(item.get_drawable(item_id == current, app_state));
            count += 1;
        }
    }
    draw_vertical_list(&left[..count], selected, display)?;

    // Only bridged items have a right panel, so the panel is drawn at the
    // horizontal midpoint of the display. The bridged item is the centred one.
    if let Some(BridgeItemId::Lower(bridged_item_id)) = menu.get_bridge(current) {
        let mut right: [Slot<_>; N] = core::array::from_fn(|_| Slot::Empty);
        let mut count = 0;
        let mut referenced = None;
        for item_id in menu.iter_level(bridged_item_id) {
            if let Some(item) = menu.get_item_value(item_id) {
                if item_id == bridged_item_id {
                    referenced = Some(count);
                }

                right[count] = Slot::Item(item.get_drawable(false, app_state));
                count += 1;
            }
        }
        let offset = Point::new(display.bounding_box().size.width as i32 / 2, 0);
        draw_vertical_list(&right[..count], referenced, &mut display.translated(offset))?;
    }

    Ok(())
}

enum Slot<I> {
    Item(I),
    Empty,
}

impl<I: Drawable<Color = BinaryColor>> Drawable for Slot<I> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        match self {
            Slot::Item(item) => item.draw(target).map(|_| ()),
            Slot::Empty => Ok(()),
        }
    }
}

impl<I: Dimensions> Dimensions for Slot<I> {
    fn bounding_box(&self) -> Rectangle {
        match self {
            Slot::Item(item) => item.bounding_box(),
            Slot::Empty => Rectangle::zero(),
        }
    }
}
