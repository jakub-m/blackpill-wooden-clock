#![no_std]

#[cfg(test)]
mod lib_std;

/// Position [Sprite]s on the screen.
struct Screen<'sprite, const N: usize> {
    /// Size of the screen. Effectively, coordinates of bottom-right corner.
    size: XY,
    /// Array of sprites
    sprites: &'sprite [&'sprite ScreenSprite<'sprite>; N],
}

/// Conveys informathion how a sprite is displayed on a screen.
enum ScreenSprite<'sprite> {
    None,
    At { pos: XY, sprite: &'sprite Sprite },
}

#[derive(Debug)]
struct Sprite {
    /// Width of a sprite must be a multipler of 8 pixels.
    size: XY,
    pixels: &'static [u8],
}

#[derive(Debug)]
struct XY {
    x: u8,
    y: u8,
}

impl XY {
    fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }
}
