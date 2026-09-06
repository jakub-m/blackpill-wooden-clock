//! This is 100% vibe-coded with Claude.

use embassy_stm32::i2c::{I2c, Master};
use embassy_stm32::mode::Blocking;
use embassy_time::Timer;

const AHT20_ADDR: u8 = 0x38;

// SDO is not necessarily strapped on the module, so accept either address.
const BMP280_ADDRS: [u8; 2] = [0x76, 0x77];
const BMP280_REG_CALIB: u8 = 0x88;
const BMP280_REG_ID: u8 = 0xD0;
const BMP280_REG_STATUS: u8 = 0xF3;
const BMP280_REG_CTRL_MEAS: u8 = 0xF4;
const BMP280_REG_CONFIG: u8 = 0xF5;
const BMP280_REG_PRESS_MSB: u8 = 0xF7;

const BMP280_CHIP_ID: u8 = 0x58;
// A BME280 is pin/register compatible for pressure and temperature; its extra
// humidity registers simply go unused here.
const BME280_CHIP_ID: u8 = 0x60;

// osrs_t = x2, osrs_p = x16, mode = forced. Forced mode takes one sample and
// returns to sleep, which fits a clock polling once per second and keeps the
// part off the rest of the time.
const BMP280_CTRL_MEAS_FORCED: u8 = 0b010_101_01;

// Calibrate once at startup. Bit3 of the status byte reports whether the
// sensor is calibrated; if not we issue the init command and wait for it.
pub async fn aht20_init(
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
pub async fn aht20_read(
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

#[derive(Clone, Copy, defmt::Format)]
pub enum Bmp280Error {
    I2c(embassy_stm32::i2c::Error),
    /// Something answered on a BMP280 address but reported a foreign chip id.
    UnknownChipId(u8),
    /// Neither 0x76 nor 0x77 acknowledged.
    NotFound,
    /// Conversion never finished, so the data registers would hold stale values.
    Timeout,
}

impl From<embassy_stm32::i2c::Error> for Bmp280Error {
    fn from(e: embassy_stm32::i2c::Error) -> Self {
        Bmp280Error::I2c(e)
    }
}

/// Factory calibration read out of the sensor at init; the raw ADC words are
/// meaningless without it, so it has to be kept for every later read.
pub struct Bmp280 {
    addr: u8,
    t1: u16,
    t2: i16,
    t3: i16,
    p1: u16,
    p2: i16,
    p3: i16,
    p4: i16,
    p5: i16,
    p6: i16,
    p7: i16,
    p8: i16,
    p9: i16,
}

impl Bmp280 {
    pub fn addr(&self) -> u8 {
        self.addr
    }
}

fn le_u16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn le_i16(b: &[u8]) -> i16 {
    i16::from_le_bytes([b[0], b[1]])
}

/// Probes both possible addresses, loads the calibration block and disables the
/// IIR filter (pointless in forced mode, where samples are not back to back).
pub fn bmp280_init(i2c: &mut I2c<'static, Blocking, Master>) -> Result<Bmp280, Bmp280Error> {
    let mut foreign_id = None;

    for addr in BMP280_ADDRS {
        let mut id = [0u8; 1];
        // A NACK here just means nothing lives at this address.
        if i2c
            .blocking_write_read(addr, &[BMP280_REG_ID], &mut id)
            .is_err()
        {
            continue;
        }
        if id[0] != BMP280_CHIP_ID && id[0] != BME280_CHIP_ID {
            foreign_id = Some(id[0]);
            continue;
        }

        let mut c = [0u8; 24];
        i2c.blocking_write_read(addr, &[BMP280_REG_CALIB], &mut c)?;
        i2c.blocking_write(addr, &[BMP280_REG_CONFIG, 0x00])?;

        return Ok(Bmp280 {
            addr,
            t1: le_u16(&c[0..2]),
            t2: le_i16(&c[2..4]),
            t3: le_i16(&c[4..6]),
            p1: le_u16(&c[6..8]),
            p2: le_i16(&c[8..10]),
            p3: le_i16(&c[10..12]),
            p4: le_i16(&c[12..14]),
            p5: le_i16(&c[14..16]),
            p6: le_i16(&c[16..18]),
            p7: le_i16(&c[18..20]),
            p8: le_i16(&c[20..22]),
            p9: le_i16(&c[22..24]),
        });
    }

    match foreign_id {
        Some(id) => Err(Bmp280Error::UnknownChipId(id)),
        None => Err(Bmp280Error::NotFound),
    }
}

/// Triggers one forced conversion and returns the pressure in pascals.
pub async fn bmp280_read(
    i2c: &mut I2c<'static, Blocking, Master>,
    dev: &Bmp280,
) -> Result<f32, Bmp280Error> {
    i2c.blocking_write(dev.addr, &[BMP280_REG_CTRL_MEAS, BMP280_CTRL_MEAS_FORCED])?;

    // x16 pressure + x2 temperature takes up to ~43ms typical / ~50ms worst
    // case, then status bit3 (measuring) drops.
    Timer::after_millis(45).await;
    let mut status = [0u8; 1];
    let mut waited_ms = 0;
    loop {
        i2c.blocking_write_read(dev.addr, &[BMP280_REG_STATUS], &mut status)?;
        if status[0] & 0x08 == 0 {
            break;
        }
        if waited_ms >= 50 {
            return Err(Bmp280Error::Timeout);
        }
        Timer::after_millis(5).await;
        waited_ms += 5;
    }

    let mut d = [0u8; 6];
    i2c.blocking_write_read(dev.addr, &[BMP280_REG_PRESS_MSB], &mut d)?;

    // Both readings are 20-bit, left aligned in three bytes.
    let adc_p = ((d[0] as i32) << 12) | ((d[1] as i32) << 4) | ((d[2] as i32) >> 4);
    let adc_t = ((d[3] as i32) << 12) | ((d[4] as i32) << 4) | ((d[5] as i32) >> 4);

    // Fixed-point compensation straight from the datasheet: this core has no
    // FPU, and the pressure formula needs the intermediate precision of i64.
    // The temperature reading is only kept as t_fine, which the pressure
    // compensation depends on; the AHT20 is the temperature source here.
    let t1 = dev.t1 as i32;
    let var1 = (((adc_t >> 3) - (t1 << 1)) * (dev.t2 as i32)) >> 11;
    let var2 = ((((adc_t >> 4) - t1) * ((adc_t >> 4) - t1) >> 12) * (dev.t3 as i32)) >> 14;
    let t_fine = (var1 + var2) as i64;
    let mut var1 = t_fine - 128_000;
    let mut var2 = var1 * var1 * (dev.p6 as i64);
    var2 += (var1 * (dev.p5 as i64)) << 17;
    var2 += (dev.p4 as i64) << 35;
    var1 = ((var1 * var1 * (dev.p3 as i64)) >> 8) + ((var1 * (dev.p2 as i64)) << 12);
    var1 = (((1i64 << 47) + var1) * (dev.p1 as i64)) >> 33;
    if var1 == 0 {
        // Would divide by zero; treat as a bad sample rather than faulting.
        return Err(Bmp280Error::Timeout);
    }
    let mut p = 1_048_576i64 - adc_p as i64;
    p = (((p << 31) - var2) * 3125) / var1;
    var1 = ((dev.p9 as i64) * (p >> 13) * (p >> 13)) >> 25;
    var2 = ((dev.p8 as i64) * p) >> 19;
    // Result is Q24.8 pascals.
    p = ((p + var1 + var2) >> 8) + ((dev.p7 as i64) << 4);

    Ok(p as f32 / 256.0)
}
