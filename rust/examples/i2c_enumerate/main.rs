#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::i2c::{Config as I2cConfig, I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_stm32::time::Hertz;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

const AHT20_ADDR: u8 = 0x38;

// Calibrate once at startup. Bit3 of the status byte reports whether the
// sensor is calibrated; if not we issue the init command and wait for it.
async fn aht20_init(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(), embassy_stm32::i2c::Error> {
    let mut status = [0u8; 1];
    i2c.blocking_read(AHT20_ADDR, &mut status)?;
    if status[0] & 0x08 == 0 {
        i2c.blocking_write(AHT20_ADDR, &[0xBE, 0x08, 0x00])?;
        Timer::after_millis(10).await;
    }
    Ok(())
}

// Returns (temperature_celsius, humidity_percent).
async fn aht20_read(
    i2c: &mut I2c<'static, Blocking, Master>,
) -> Result<(f32, f32), embassy_stm32::i2c::Error> {
    i2c.blocking_write(AHT20_ADDR, &[0xAC, 0x33, 0x00])?;
    // Conversion needs ~80ms; bit7 of the status byte stays high until done.
    Timer::after_millis(80).await;

    let mut d = [0u8; 7];
    i2c.blocking_read(AHT20_ADDR, &mut d)?;

    // Humidity is the top 20 bits, temperature the bottom 20, sharing d[3].
    let raw_hum = ((d[1] as u32) << 12) | ((d[2] as u32) << 4) | ((d[3] as u32) >> 4);
    let raw_tmp = (((d[3] & 0x0F) as u32) << 16) | ((d[4] as u32) << 8) | (d[5] as u32);

    let humidity_pct = raw_hum as f32 * 100.0 / 1_048_576.0;
    let temp_c = raw_tmp as f32 * 200.0 / 1_048_576.0 - 50.0;
    Ok((temp_c, humidity_pct))
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("i2c enumeration");

    let mut i2c_config = I2cConfig::default();
    i2c_config.frequency = Hertz(100_000);
    let mut i2c = I2c::new_blocking(p.I2C1, p.PB6, p.PB7, i2c_config);

    // 7-bit addressable range; 0x00..0x07 and 0x78..0x7F are reserved.
    let mut found = 0u32;
    for addr in 0x08u8..=0x77 {
        // A 1-byte read either ACKs (device present) or errors (nothing there).
        let mut buf = [0u8; 1];
        if i2c.blocking_read(addr, &mut buf).is_ok() {
            info!("device found at 0x{:02X}", addr);
            found += 1;
        }
    }
    info!("scan done, {} device(s) found", found);

    if let Err(e) = aht20_init(&mut i2c).await {
        error!("aht20 init failed: {}", e);
    }

    loop {
        match aht20_read(&mut i2c).await {
            Ok((temp_c, humidity_pct)) => {
                info!("temp = {} C, humidity = {} %", temp_c, humidity_pct);
            }
            Err(e) => error!("aht20 read failed: {}", e),
        }
        Timer::after_secs(1).await;
    }
}
