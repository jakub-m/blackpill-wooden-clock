#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_futures::select::{select, Either};
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::gpio::{Input, Pull};
use embassy_stm32::interrupt::typelevel;
use {defmt_rtt as _, panic_probe as _};

// CLK is on PB4 (EXTI line 4) and the reset button on PB3 (EXTI line 3); this
// embassy build requires each channel's IRQ to be bound explicitly.
bind_interrupts!(struct Irqs {
    EXTI3 => InterruptHandler<typelevel::EXTI3>;
    EXTI4 => InterruptHandler<typelevel::EXTI4>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("encoder demo");

    // On STM32F1 PB3/PB4/PA15 power up owned by the JTAG debug port, so the
    // GPIO/EXTI peripheral never sees edges on them. Disable JTAG-DP (keep
    // SW-DP for flashing/debug) to hand PB3 and PB4 back to GPIO.
    use embassy_stm32::pac::{afio::vals::SwjCfg, AFIO, RCC};
    RCC.apb2enr().modify(|w| w.set_afioen(true));
    AFIO.mapr().modify(|w| w.set_swj_cfg(SwjCfg::JTAG_DISABLE));

    // CLK drives the interrupt; DT sampled at that edge gives the direction.
    // Both idle high and are pulled to GND through the encoder contacts.
    let mut clk = ExtiInput::new(p.PB4, p.EXTI4, Pull::Up, Irqs);
    let dt = Input::new(p.PB5, Pull::Up);

    // Reset button, active-low to GND, so a press is a falling edge.
    let mut button = ExtiInput::new(p.PB3, p.EXTI3, Pull::Up, Irqs);

    let mut count: i32 = 0;
    loop {
        match select(clk.wait_for_falling_edge(), button.wait_for_falling_edge()).await {
            // A detent pulls CLK low; sample DT on that falling edge. If DT
            // hasn't fallen yet it lags CLK (one direction); if it already fell
            // it leads (the other). Which one is "up" is just a wiring choice.
            Either::First(()) => {
                if dt.is_high() {
                    count += 1;
                } else {
                    count -= 1;
                }
                info!("count = {}", count);
            }
            Either::Second(()) => {
                count = 0;
                info!("count reset = {}", count);
            }
        }
    }
}
