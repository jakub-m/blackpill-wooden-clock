use display_interface::WriteOnlyDataCommand;
use display_interface_spi::SPIInterfaceNoCS;
use embassy_stm32::{
    gpio::{Level, Output, Pin, Speed},
    spi::{self, MosiPin, SckPin},
    Peri,
};

pub struct OledDisplayPins<ResetPin, OledEnable, OledDc, SpiPeri, SpiSck, SpiMosi>
where
    ResetPin: Pin,
    OledEnable: Pin,
    OledDc: Pin,
    SpiPeri: spi::Instance,
    SpiSck: Pin,
    SpiMosi: Pin,
{
    /// PA4
    pub oled_reset: Peri<'static, ResetPin>,
    /// PB0
    pub oled_enable: Peri<'static, OledEnable>,
    /// PA3
    pub oled_dc: Peri<'static, OledDc>,
    /// SPI1
    pub spi_peri: Peri<'static, SpiPeri>,
    /// PA5
    pub spi_sck: Peri<'static, SpiSck>,
    /// PA7
    pub spi_mosi: Peri<'static, SpiMosi>,
}

pub struct OledDisplayOutput<DisplayInterface>
where
    DisplayInterface: WriteOnlyDataCommand,
{
    pub display_interface: DisplayInterface,
    pub oled_reset_pin: Output<'static>,
    #[allow(dead_code)]
    pub oled_enable_pin: Output<'static>,
}

pub fn init_oled_display<SpiPeri, SpiSck, SpiMosi, SpiRemap>(
    pins: OledDisplayPins<impl Pin, impl Pin, impl Pin, SpiPeri, SpiSck, SpiMosi>,
) -> OledDisplayOutput<impl WriteOnlyDataCommand>
where
    SpiPeri: spi::Instance,
    SpiSck: SckPin<SpiPeri, SpiRemap>,
    SpiMosi: MosiPin<SpiPeri, SpiRemap>,
{
    // Hold the panel in reset while its supply comes up, so it never sees a
    // floating NRST during power-on.
    let oled_reset_pin = Output::new(pins.oled_reset, Level::Low, Speed::VeryHigh);

    // OLED circuit is powered by making enable low.
    let oled_enable_pin = Output::new(pins.oled_enable, Level::Low, Speed::Low);

    let display_interface = {
        use embassy_stm32::time::khz;

        // DC PA3
        let dc = Output::new(pins.oled_dc, Level::Low, Speed::VeryHigh);
        let mut spi_config = embassy_stm32::spi::Config::default();
        spi_config.frequency = khz(400);
        // ssd1309 is a blocking driver, so no DMA is involved. MISO is not
        // wired: the panel is write-only, and CS is tied low on the board.
        let spi = embassy_stm32::spi::Spi::new_blocking_txonly(
            pins.spi_peri,
            pins.spi_sck,
            pins.spi_mosi,
            spi_config,
        );
        SPIInterfaceNoCS::new(spi, dc)
    };

    OledDisplayOutput {
        display_interface,
        oled_reset_pin,
        oled_enable_pin,
    }
}
