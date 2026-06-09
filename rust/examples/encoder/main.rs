#![no_std]
#![no_main]

use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::bind_interrupts;
use embassy_stm32::exti::{ExtiInput, InterruptHandler};
use embassy_stm32::gpio::{Input, Pull};
use embassy_stm32::interrupt::typelevel;
use {defmt_rtt as _, panic_probe as _};

// PB4 raises EXTI line 4, whose NVIC vector is EXTI4; this embassy build
// requires the channel's IRQ to be bound explicitly.
bind_interrupts!(struct Irqs {
    EXTI4 => InterruptHandler<typelevel::EXTI4>;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    info!("encoder demo");

    // CLK drives the interrupt; DT sampled at that edge gives the direction.
    // Both idle high and are pulled to GND through the encoder contacts.
    let mut clk = ExtiInput::new(p.PB4, p.EXTI4, Pull::Up, Irqs);
    let dt = Input::new(p.PB5, Pull::Up);

    let mut count: i32 = 0;
    loop {
        // A detent pulls CLK low; sample DT on that falling edge. If DT hasn't
        // fallen yet it lags CLK (one direction); if it already fell it leads
        // (the other). Which one is "up" is just a wiring convention.
        clk.wait_for_falling_edge().await;

        if dt.is_high() {
            count += 1;
        } else {
            count -= 1;
        }
        info!("count = {}", count);
    }
}
