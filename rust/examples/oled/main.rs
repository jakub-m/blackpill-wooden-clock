//! https://github.com/antonok-edm/ssd1309/blob/master/examples/image_spi.rs

//! Draw a 1 bit per pixel black and white image. On a 128x64 ssd1309 display over SPI.
//!
//! Image was created with ImageMagick:
//!
//! ```bash
//! convert rust.png -depth 1 gray:rust.raw
//! ```
//!
//! This example is for the STM32F103 "Blue Pill" board using SPI.
//!
//! Wiring connections are as follows:
//!
//! ```
//!      Display -> Blue Pill
//!          GND -> GND
//!          VCC -> 3.3V or 5V (check your module's input voltage)
//!          SCK -> PA5
//!         MOSI -> PA7
//!           DC -> PA2
//!           CS -> PA1 (optional, connect to ground on module if unused)
//! ```
//!
//! Run on a Blue Pill with `cargo run --example image`.

#![no_std]
#![no_main]

use cortex_m_rt::{entry, exception, ExceptionFrame};
use display_interface_spi::{SPIInterfaceNoCS};
use embedded_graphics::{
    image::{Image, ImageRawLE},
    pixelcolor::BinaryColor,
    prelude::*,
};
use embedded_hal::spi;
use defmt_rtt as _;
use panic_probe as _;
use ssd1309::{prelude::*, Builder};
use stm32f1xx_hal::{prelude::*, spi::{NoMiso, Spi}, stm32};

#[entry]
fn main() -> ! {
    let dp = stm32::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();
    let mut flash = dp.FLASH.constrain();
    let rcc = dp.RCC.constrain();
    let clocks = rcc.cfgr.freeze(&mut flash.acr);
    let mut afio = dp.AFIO.constrain();
    let mut gpioa = dp.GPIOA.split();
    let mut gpioc = dp.GPIOC.split();
    let mut res = gpioa.pa3.into_push_pull_output(&mut gpioa.crl);
    let sck_pa5 = gpioa.pa5.into_alternate_push_pull(&mut gpioa.crl);
    let dc = gpioa.pa2.into_push_pull_output(&mut gpioa.crl);

    let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);

    //let miso_pa6 = gpioa.pa6.into_floating_input(&mut gpioa.crl);
    let mosi_pa7 = gpioa.pa7.into_alternate_push_pull(&mut gpioa.crl);
    let mut delay = cp.SYST.delay(&clocks);

    let spi = Spi::spi1(
        dp.SPI1,
        (sck_pa5, NoMiso, mosi_pa7),
        &mut afio.mapr,
        spi::MODE_0,
        400u32.kHz(),
        clocks,
    );

    let spi_interface = SPIInterfaceNoCS::new(spi, dc);
    let mut disp: GraphicsMode<_> = Builder::new().connect(spi_interface).into();

    disp.reset(&mut res, &mut delay).unwrap();

    disp.init().unwrap();
    disp.flush().unwrap();

    disp.display_on(true).unwrap();
    disp.set_contrast(0xff).unwrap();

    {
        let dim = disp.get_dimensions();
        defmt::info!("dim {:?}", dim);
    }

    let im: ImageRawLE<BinaryColor> = ImageRawLE::new(include_bytes!("./rust.raw"), 64);

    Image::new(&im, Point::new(32, 0)).draw(&mut disp).unwrap();
    disp.set_pixel(0, 0, 1);
    disp.set_pixel(1, 0, 1);
    disp.set_pixel(2, 0, 1);
    disp.set_pixel(3, 0, 1);
    disp.set_pixel(3, 0, 1);
    disp.set_pixel(3, 1, 1);
    disp.set_pixel(3, 2, 1);
    disp.set_pixel(3, 3, 1);
    disp.set_pixel(0, 3, 1);
    disp.set_pixel(1, 3, 1);
    disp.set_pixel(2, 3, 1);
    disp.set_pixel(3, 3, 1);
    disp.set_pixel(0, 0, 1);
    disp.set_pixel(0, 1, 1);
    disp.set_pixel(0, 2, 1);
    disp.set_pixel(0, 3, 1);

    disp.flush().unwrap();
    defmt::info!("entering infinite loop");
    loop {
        delay.delay_ms(500_u32);
        led.set_state(stm32f1xx_hal::gpio::PinState::High);
        delay.delay_ms(500_u32);
        led.set_state(stm32f1xx_hal::gpio::PinState::Low);
    }
}

#[exception]
unsafe fn HardFault(ef: &ExceptionFrame) -> ! {
    panic!("{:#?}", ef);
}
