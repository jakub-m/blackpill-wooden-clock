#[cfg(test)]
mod tests {
    extern crate std;
    use crate::XY;
    //use core::fmt::Display;
    use std::*;

    struct Sprite {}

    impl Sprite {
        const fn null() -> Self {
            Sprite {}
        }
    }

    const NULL_SPRITE: Sprite = Sprite::null();

    struct StringDisplay<'sprite, const N_SPRITES: usize, const W_PX: usize, const H_PX: usize> {
        /// References to sprites with position on the screen. There is a special NULL_SPRITE that means that the sprite is empty.
        sprites: [(XY, &'sprite Sprite); N_SPRITES],
    }

    impl<'s, const N: usize, const W: usize, const H: usize> StringDisplay<'s, N, W, H> {
        fn new() -> Self {
            let sprites = [(XY::new(0, 0), &NULL_SPRITE); N];
            StringDisplay { sprites }
        }
    }

    trait DrawSprite {
        fn draw<'s, const N: usize, const W: usize, const H: usize>(
            &self,
            display: &mut StringDisplay<N, W, H>,
        ) -> Result<(), ()>;
    }

    struct Text {}

    impl Text {
        fn new(text: &str, pos: XY) -> Self {
            todo!()
        }
    }

    //impl<'s, const N: usize, const W: usize, const H: usize> DrawSprite for Text {}
    impl DrawSprite for Text {
        fn draw<'s, const N: usize, const W: usize, const H: usize>(
            &self,
            display: &mut StringDisplay<N, W, H>,
        ) -> Result<(), ()> {
            todo!()
        }
    }

    #[test]
    fn test_sprite_display() {
        //let s = Sprite {
        //    size: XY::new(8, 8),
        //    pixels: &PIXELS_A_8x8,
        //};

        //println!("{s}");
        //assert!(false);
        let mut display: StringDisplay<8, 128, 64> = StringDisplay::new();
        Text::new("1", XY::new(0, 1)).draw(&mut display).unwrap();
        // Text::new("2", XY::new(1, 1)).draw(&display)?;
    }
}
