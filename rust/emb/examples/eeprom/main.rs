#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output, Speed};
use embassy_stm32::i2c::{Config as I2cConfig, Error as I2cError, I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_stm32::time::Hertz;
use embassy_time::{Duration, Instant, Timer};
use {defmt_rtt as _, panic_probe as _};

// On the DS3231 + AT24C32 module A0..A2 are pulled up, so the EEPROM sits at
// 0x57. Bridging the A0..A2 pads pulls them low and moves it down to 0x50.
const AT24C32_ADDR: u8 = 0x57;
const EEPROM_SIZE: u16 = 4096;
// A write must not cross a 32-byte page: the chip wraps the address inside
// the page and overwrites its start instead of moving to the next page.
const PAGE_SIZE: u16 = 32;
// Datasheet t_WR is 10 ms max; poll a bit longer to be safe.
const WRITE_TIMEOUT: Duration = Duration::from_millis(20);

fn eeprom_read(
    i2c: &mut I2c<'static, Blocking, Master>,
    addr: u16,
    buf: &mut [u8],
) -> Result<(), I2cError> {
    // Sequential read has no page limit; the address counter rolls over the
    // whole 4 KiB array, so one transaction is enough.
    i2c.blocking_write_read(AT24C32_ADDR, &addr.to_be_bytes(), buf)
}

// During the internal write cycle the chip does not ACK its address. Polling
// for ACK returns as soon as the cycle is done, which is usually well below
// the 10 ms worst case.
async fn eeprom_wait_ready(
    i2c: &mut I2c<'static, Blocking, Master>,
    addr: u16,
) -> Result<(), I2cError> {
    let deadline = Instant::now() + WRITE_TIMEOUT;
    loop {
        // Sending only the word address is harmless: it just sets the
        // internal address pointer and starts no write.
        match i2c.blocking_write(AT24C32_ADDR, &addr.to_be_bytes()) {
            Ok(()) => return Ok(()),
            Err(I2cError::Nack) if Instant::now() < deadline => {
                Timer::after_micros(500).await;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn eeprom_write(
    i2c: &mut I2c<'static, Blocking, Master>,
    mut addr: u16,
    mut data: &[u8],
) -> Result<(), I2cError> {
    while !data.is_empty() {
        let room_in_page = (PAGE_SIZE - addr % PAGE_SIZE) as usize;
        let n = room_in_page.min(data.len());

        let mut frame = [0u8; 2 + PAGE_SIZE as usize];
        frame[..2].copy_from_slice(&addr.to_be_bytes());
        frame[2..2 + n].copy_from_slice(&data[..n]);
        i2c.blocking_write(AT24C32_ADDR, &frame[..2 + n])?;
        eeprom_wait_ready(i2c, addr).await?;

        addr = (addr + n as u16) % EEPROM_SIZE;
        data = &data[n..];
    }
    Ok(())
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("AT24C32 EEPROM example starting");

    // Blue Pill onboard LED on PC13 is active-low: drive LOW to light it.
    let mut led = Output::new(p.PC13, Level::High, Speed::Low);

    // PA2 LOW powers the sensor/RTC module, same as in the demo.
    let _module_power = Output::new(p.PA2, Level::Low, Speed::Low);

    // Same bus as the demo: PB6/PB7 are taken by the encoder there.
    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = Hertz(100_000);
    let mut i2c = I2c::new_blocking(p.I2C2, p.PB10, p.PB11, i2c_config);

    // A persistent boot counter at address 0 shows that data survives power
    // cycles. A blank EEPROM reads 0xFF, so treat that as "never booted".
    let mut counter = [0u8; 4];
    if let Err(e) = eeprom_read(&mut i2c, 0x0000, &mut counter) {
        error!("Failed to read boot counter: {:?}", e);
        loop {
            Timer::after_secs(1).await;
        }
    }
    let boots = match u32::from_le_bytes(counter) {
        u32::MAX => 1,
        n => n.wrapping_add(1),
    };
    info!("Boot count: {=u32}", boots);
    if let Err(e) = eeprom_write(&mut i2c, 0x0000, &boots.to_le_bytes()).await {
        error!("Failed to write boot counter: {:?}", e);
    }

    // Start 10 bytes before a page boundary so the write must be split over
    // two pages; this checks the page handling in eeprom_write.
    const TEST_ADDR: u16 = 0x0100 - 10;
    let mut pattern = [0u8; 40];
    for (i, b) in pattern.iter_mut().enumerate() {
        // Mix in the boot count so each run writes different data and a
        // stale match from the last run cannot hide a failed write.
        *b = (i as u8).wrapping_mul(7).wrapping_add(boots as u8);
    }

    let start = Instant::now();
    if let Err(e) = eeprom_write(&mut i2c, TEST_ADDR, &pattern).await {
        error!("Failed to write pattern: {:?}", e);
    }
    info!(
        "Wrote {=usize} bytes at 0x{=u16:04X} in {=u64} ms",
        pattern.len(),
        TEST_ADDR,
        start.elapsed().as_millis()
    );

    let mut readback = [0u8; 40];
    match eeprom_read(&mut i2c, TEST_ADDR, &mut readback) {
        Ok(()) => debug!("Read back: {=[u8]:02X}", readback),
        Err(e) => error!("Failed to read pattern: {:?}", e),
    }

    if readback == pattern {
        info!("Verify OK");
        led.set_low();
        loop {
            Timer::after_secs(1).await;
        }
    } else {
        error!("Verify FAILED");
        // Blink the LED so a failure is visible without a debug probe.
        loop {
            led.toggle();
            Timer::after_millis(200).await;
        }
    }
}
