//! SPI loopback self-test for STM32F103 "Blue Pill".
//!
//! Short MOSI (PA7) to MISO (PA6) with a jumper wire. The program transmits
//! a fixed byte pattern via `Transfer::transfer`; the same buffer is read
//! back over MISO and compared. Result is reported over defmt-rtt and on the
//! onboard LED (PC13, active-low):
//!
//!   - pass: fast blink (100 ms)
//!   - fail: slow blink (1 s)
//!
//! Wiring:
//!
//! ```
//!   SCK  -> PA5
//!   MISO -> PA6   <-- jumper to PA7
//!   MOSI -> PA7   <-- jumper to PA6
//!   LED  -> PC13 (onboard)
//! ```

#![no_std]
#![no_main]

use cortex_m_rt::{entry, exception, ExceptionFrame};
use defmt_rtt as _;
use embedded_hal::spi;
use embedded_hal::blocking::spi::Transfer;
use panic_probe as _;
use stm32f1xx_hal::{prelude::*, spi::Spi, stm32};

const TEST_PATTERN: [u8; 8] = [0xA5, 0x5A, 0x00, 0xFF, 0xDE, 0xAD, 0xBE, 0xEF];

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

    let sck = gpioa.pa5.into_alternate_push_pull(&mut gpioa.crl);
    let miso = gpioa.pa6.into_floating_input(&mut gpioa.crl);
    let mosi = gpioa.pa7.into_alternate_push_pull(&mut gpioa.crl);

    let mut led = gpioc.pc13.into_push_pull_output(&mut gpioc.crh);
    let mut delay = cp.SYST.delay(&clocks);

    let mut spi = Spi::spi1(
        dp.SPI1,
        (sck, miso, mosi),
        &mut afio.mapr,
        spi::MODE_0,
        1.MHz(),
        clocks,
    );

    defmt::info!("spi loopback: sending {=[u8]:#04x}", TEST_PATTERN);

    let mut buf = TEST_PATTERN;
    // `transfer` performs full-duplex: each byte clocked out on MOSI is
    // simultaneously sampled from MISO and written back into `buf`.
    let received = spi.transfer(&mut buf).unwrap();

    let ok = received == TEST_PATTERN;
    defmt::info!("spi loopback: received {=[u8]:#04x} -> {}", received, ok);

    let blink_ms: u32 = if ok { 100 } else { 1000 };
    loop {
        // PC13 is active-low on the Blue Pill onboard LED.
        led.set_low();
        delay.delay_ms(blink_ms);
        led.set_high();
        delay.delay_ms(blink_ms);
    }
}

#[exception]
unsafe fn HardFault(ef: &ExceptionFrame) -> ! {
    panic!("{:#?}", ef);
}
