//! This is a demo of all the capabilities of the board.
//!
//! # Missing yet
//! - Humidity
//! - Temperature
//! - Pressure
//! - Oled display
//! - Battery wake up
//! - Battery estimate
//! - Battery level measurement
//! - Audio
//! - Encoder knob
//! - Navigable menu
//! - Setting alarm in RTC
//! - Battery unplug detection
//! - Wake-on-knob
//! - Storing settings in EEPROM
//! - Volume control
//! - Display brightness control
//! - Dynamic power on and off of the peripherals
//! - Power on self test
//! - Display log
//! - Register temp, humid, pressure, over time

#![no_std]
#![no_main]

// use cortex_m_rt::{entry, exception, ExceptionFrame};
// use defmt::*;
// use embassy_executor::Spawner;
// use embassy_stm32::gpio::{Level, Output, Speed};
// use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
// use embassy_stm32::mode::Blocking;
// use embassy_stm32::time::Hertz;
// use embassy_time::Timer;
// use {defmt_rtt as _, panic_probe as _};
//
// use defmt_rtt as _;
// use display_interface_spi::SPIInterfaceNoCS;
// use embedded_graphics::{
//     image::{Image, ImageRawLE},
//     pixelcolor::BinaryColor,
//     prelude::*,
// };
// use embedded_hal::spi;
// use panic_probe as _;
// use ssd1309::{prelude::*, Builder};
// use stm32f1xx_hal::{
//     prelude::*,
//     spi::{NoMiso, Spi},
//     stm32,
// };
//
// const AHT20_ADDR: u8 = 0x38;
//
// // Calibrate once at startup. Bit3 of the status byte reports whether the
// // sensor is calibrated; if not we issue the init command and wait for it.
// async fn aht20_init(
//     i2c: &mut I2c<'static, Blocking, Master>,
// ) -> Result<(), embassy_stm32::i2c::Error> {
//     let mut status = [0u8; 1];
//     i2c.blocking_read(AHT20_ADDR, &mut status)?;
//     if status[0] & 0x08 == 0 {
//         i2c.blocking_write(AHT20_ADDR, &[0xBE, 0x08, 0x00])?;
//         Timer::after_millis(10).await;
//     }
//     Ok(())
// }
//
// // Returns (temperature_celsius, humidity_percent).
// async fn aht20_read(
//     i2c: &mut I2c<'static, Blocking, Master>,
// ) -> Result<(f32, f32), embassy_stm32::i2c::Error> {
//     i2c.blocking_write(AHT20_ADDR, &[0xAC, 0x33, 0x00])?;
//     // Conversion needs ~80ms; bit7 of the status byte stays high until done.
//     Timer::after_millis(80).await;
//
//     let mut d = [0u8; 7];
//     i2c.blocking_read(AHT20_ADDR, &mut d)?;
//
//     // Humidity is the top 20 bits, temperature the bottom 20, sharing d[3].
//     let raw_hum = ((d[1] as u32) << 12) | ((d[2] as u32) << 4) | ((d[3] as u32) >> 4);
//     let raw_tmp = (((d[3] & 0x0F) as u32) << 16) | ((d[4] as u32) << 8) | (d[5] as u32);
//
//     let humidity_pct = raw_hum as f32 * 100.0 / 1_048_576.0;
//     let temp_c = raw_tmp as f32 * 200.0 / 1_048_576.0 - 50.0;
//     Ok((temp_c, humidity_pct))
// }
//
// //#[embassy_executor::main]
// //async fn main(_spawner: Spawner) {
// //    let p = embassy_stm32::init(Default::default());
// //
// //    // PA2 LOW powers the humidity module.
// //    let _pa2 = Output::new(p.PA2, Level::Low, Speed::Low);
// //
// //    let mut i2c_config = I2cConfig::default();
// //    i2c_config.frequency = Hertz(100_000);
// //    debug!("initialise i2c");
// //    let mut i2c = I2c::new_blocking(p.I2C2, p.PB10, p.PB11, i2c_config);
// //
// //    let succeeded: bool;
// //    if let Err(e) = aht20_init(&mut i2c).await {
// //        error!("aht20 init failed: {}", e);
// //        succeeded = false;
// //    } else {
// //        debug!("ht20 init succeeded");
// //        succeeded = true;
// //    }
// //
// //    if succeeded {
// //        debug!("loop on readings");
// //        loop {
// //            match aht20_read(&mut i2c).await {
// //                Ok((temp_c, humidity_pct)) => {
// //                    info!("temp = {} C, humidity = {} %", temp_c, humidity_pct);
// //                }
// //                Err(e) => error!("aht20 read failed: {}", e),
// //            }
// //            Timer::after_secs(1).await;
// //        }
// //    } else {
// //        debug!("loop");
// //        loop {
// //            Timer::after_secs(1).await;
// //        }
// //    }
// //}
//
//
// #[embassy_executor::main]
// async fn main(_spawner: Spawner) {
//     let dp = stm32::Peripherals::take().unwrap();
//     let cp = cortex_m::Peripherals::take().unwrap();
//     let mut flash = dp.FLASH.constrain();
//     let rcc = dp.RCC.constrain();
//     let clocks = rcc.cfgr.freeze(&mut flash.acr);
//     let mut afio = dp.AFIO.constrain();
//     let mut gpioa = dp.GPIOA.split();
//     let mut gpiob = dp.GPIOB.split();
//     let mut gpioc = dp.GPIOC.split();
//     // NRST PA4
//     let mut rst = gpioa.pa4.into_push_pull_output(&mut gpioa.crl);
//     // SCK PA5
//     let sck_pa5 = gpioa.pa5.into_alternate_push_pull(&mut gpioa.crl);
//     // DC PA3
//     let dc = gpioa.pa3.into_push_pull_output(&mut gpioa.crl);
//
//
//     let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);
//
//     // SDA PA7
//     let mosi_pa7 = gpioa.pa7.into_alternate_push_pull(&mut gpioa.crl);
//     let mut delay = cp.SYST.delay(&clocks);
//
//     // SPI1
//     let spi = Spi::spi1(
//         dp.SPI1,
//         (sck_pa5, NoMiso, mosi_pa7),
//         &mut afio.mapr,
//         spi::MODE_0,
//         400u32.kHz(),
//         clocks,
//     );
//
//     let spi_interface = SPIInterfaceNoCS::new(spi, dc);
//
//     // OLED circuit is powered by making PB0 low.
//     let mut oled_enable = gpiob.pb0.into_push_pull_output(&mut gpiob.crl);
//     oled_enable.set_low();
//
//     let mut disp: GraphicsMode<_> = Builder::new().connect(spi_interface).into();
//
//     disp.reset(&mut rst, &mut delay).unwrap();
//     disp.init().unwrap();
//     disp.flush().unwrap();
//
//     disp.display_on(true).unwrap();
//     disp.set_contrast(0xff).unwrap();
//
//     {
//         let dim = disp.get_dimensions();
//         defmt::info!("dim {:?}", dim);
//     }
//
//     disp.set_pixel(0, 0, 1);
//     disp.set_pixel(1, 0, 1);
//     disp.set_pixel(2, 0, 1);
//     disp.set_pixel(3, 0, 1);
//     disp.set_pixel(3, 0, 1);
//     disp.set_pixel(3, 1, 1);
//     disp.set_pixel(3, 2, 1);
//     disp.set_pixel(3, 3, 1);
//     disp.set_pixel(0, 3, 1);
//     disp.set_pixel(1, 3, 1);
//     disp.set_pixel(2, 3, 1);
//     disp.set_pixel(3, 3, 1);
//     disp.set_pixel(0, 0, 1);
//     disp.set_pixel(0, 1, 1);
//     disp.set_pixel(0, 2, 1);
//     disp.set_pixel(0, 3, 1);
//
//     disp.flush().unwrap();
//     defmt::info!("entering infinite loop");
//     loop {
//         delay.delay_ms(500_u32);
//         led.set_state(stm32f1xx_hal::gpio::PinState::High);
//         delay.delay_ms(500_u32);
//         led.set_state(stm32f1xx_hal::gpio::PinState::Low);
//     }
// }
//
// #[exception]
// unsafe fn HardFault(ef: &ExceptionFrame) -> ! {
//     error!("{:#?}", defmt::Debug2Format(ef));
//     loop { }
// }

use embassy_executor::Spawner;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyleBuilder},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::{bind_interrupts, peripherals, Config};
use embassy_time::{Delay, Timer};
use embedded_hal::digital::{ErrorType, OutputPin};
use oled_async::{prelude::*, Builder};
use {defmt_rtt as _, panic_probe as _};

// oled_async only speaks the async display-interface, which needs a DMA-backed
// SPI. On the F1 the DMA request lines are hardwired: SPI1_TX is DMA1 channel 3.
bind_interrupts!(struct Irqs {
    DMA1_CHANNEL3 => embassy_stm32::dma::InterruptHandler<peripherals::DMA1_CH3>;
});

/// The display's chip select is tied low on the board, so the SpiDevice wrapper
/// gets a pin that does nothing rather than one of the scarce GPIOs.
struct NoCs;

impl ErrorType for NoCs {
    type Error = core::convert::Infallible;
}

impl OutputPin for NoCs {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let mut config = Config::default();
    {
        use embassy_stm32::rcc::*;
        config.rcc.sys = Sysclk::HSI;
    }
    let p = embassy_stm32::init(config);

    // OLED circuit is powered by making PB0 low.
    let _oled_enable = Output::new(p.PB0, Level::Low, Speed::Low);

    let di = {
        use embassy_stm32::time::khz;

        // DC PA3
        let dc = Output::new(p.PA3, Level::High, Speed::VeryHigh);
        let mut spi_config = embassy_stm32::spi::Config::default();
        spi_config.frequency = khz(400);
        // MISO is not wired: the panel is write-only.
        let spi = embassy_stm32::spi::Spi::new_txonly(
            p.SPI1,     // peri
            p.PA5,      // sck
            p.PA7,      // mosi
            p.DMA1_CH3, // tx_dma
            Irqs,       // _irq
            spi_config, // config
        );
        let spi = embedded_hal_bus::spi::ExclusiveDevice::new(spi, NoCs, Delay).unwrap();
        display_interface_spi::SPIInterface::new(spi, dc)
    };

    // NRST PA4
    let mut reset = Output::new(p.PA4, Level::High, Speed::VeryHigh);
    let mut delay = Delay;

    type Display = oled_async::displays::ssd1309::Ssd1309_128_64;

    let raw_disp = Builder::new(Display {})
        .with_rotation(DisplayRotation::Rotate0)
        .connect(di);

    let mut display: GraphicsMode<_, _, { 128 * 64 / 8 }> = raw_disp.into();

    display.reset(&mut reset, &mut delay).unwrap();
    display.init().await.unwrap();
    display.clear();
    display.flush().await.unwrap();

    let text_style = MonoTextStyleBuilder::new()
        .font(&FONT_6X10)
        .text_color(BinaryColor::On)
        .build();

    Text::with_baseline("Hello world!", Point::zero(), text_style, Baseline::Top)
        .draw(&mut display)
        .unwrap();

    Text::with_baseline("Hello Rust!", Point::new(0, 16), text_style, Baseline::Top)
        .draw(&mut display)
        .unwrap();

    display.flush().await.unwrap();

    let mut led = Output::new(p.PC13, Level::High, Speed::Low);
    loop {
        Timer::after_millis(500).await;
        led.toggle();
    }
}
