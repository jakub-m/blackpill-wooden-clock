use embedded_graphics::{
    prelude::{Dimensions, DrawTarget, DrawTargetExt, Point},
    Drawable,
};

/// Draws a list of `items` vertically. The `reference` item is the one at which
/// the cursor is now, so it can be placed at the center of the display.
pub fn draw_vertical_list<T, I, Color>(
    items: &[I],
    reference: Option<usize>,
    draw_target: &mut T,
) -> Result<(), T::Error>
where
    T: DrawTarget<Color = Color>,
    I: Drawable<Color = Color> + Dimensions,
{
    let height_of = |item: &I| item.bounding_box().size.height as i32;

    let anchor = reference.unwrap_or(0);
    let Some(anchor_item) = items.get(anchor) else {
        return Ok(());
    };
    let anchor_top = match reference {
        Some(_) => (draw_target.bounding_box().size.height as i32 - height_of(anchor_item)) / 2,
        None => 0,
    };

    let mut y = anchor_top;
    for item in items[..anchor].iter().rev() {
        y -= height_of(item);
        item.draw(&mut draw_target.translated(Point::new(0, y)))?;
    }

    let mut y = anchor_top;
    for item in &items[anchor..] {
        item.draw(&mut draw_target.translated(Point::new(0, y)))?;
        y += height_of(item);
    }

    Ok(())
}
