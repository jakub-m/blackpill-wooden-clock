use core::cell::Cell;

use embassy_futures::select::{select, Either};
use embassy_stm32::{
    exti::{Channel, ExtiInput, InterruptHandler},
    gpio::{ExtiPin, Input, Pin, Pull},
    interrupt::typelevel::Binding,
    mode::Async,
    Peri,
};

/// Each EXTI channel is fixed by its pin (`ExtiPin::ExtiChannel`), so the
/// channel field cannot be mismatched with the pin.
pub struct EncoderInitConfig<ClkPin, DtPin, ButtonPin, Irqs>
where
    ClkPin: Pin + ExtiPin,
    DtPin: Pin,
    ButtonPin: Pin + ExtiPin,
{
    /// PB7
    pub encoder_clk_pin: Peri<'static, ClkPin>,
    /// EXTI7
    pub encoder_clk_exti: Peri<'static, ClkPin::ExtiChannel>,
    /// PB6
    pub encoder_dt_pin: Peri<'static, DtPin>,
    /// PB5
    pub encoder_butt_pin: Peri<'static, ButtonPin>,
    /// EXTI5
    pub encoder_butt_exti: Peri<'static, ButtonPin::ExtiChannel>,
    pub irqs: Irqs,
}

pub struct EncoderOutput {
    pub clk_pin: ExtiInput<'static, Async>,
    pub dt_pin: Input<'static>,
    pub butt_pin: ExtiInput<'static, Async>,
}

// `Irqs` carries one Binding bound per EXTI line, so a caller that forgot to
// bind either vector fails here. On STM32F1 lines 5..=9 share the EXTI9_5
// vector, so a single `bind_interrupts!` type satisfies both; `Copy` is what
// lets it go to both constructors.
pub fn init_encoder<ClkPin, DtPin, ButtonPin, Irqs>(
    config: EncoderInitConfig<ClkPin, DtPin, ButtonPin, Irqs>,
) -> EncoderOutput
where
    ClkPin: Pin + ExtiPin,
    DtPin: Pin,
    ButtonPin: Pin + ExtiPin,
    Irqs: Binding<
            <ClkPin::ExtiChannel as Channel>::IRQ,
            InterruptHandler<<ClkPin::ExtiChannel as Channel>::IRQ>,
        > + Binding<
            <ButtonPin::ExtiChannel as Channel>::IRQ,
            InterruptHandler<<ButtonPin::ExtiChannel as Channel>::IRQ>,
        > + Copy,
{
    let encoder_clk = ExtiInput::new(
        config.encoder_clk_pin,
        config.encoder_clk_exti,
        Pull::Up,
        config.irqs,
    );
    let encoder_dt = Input::new(config.encoder_dt_pin, Pull::Up);
    let encoder_butt = ExtiInput::new(
        config.encoder_butt_pin,
        config.encoder_butt_exti,
        Pull::Up,
        config.irqs,
    );

    EncoderOutput {
        clk_pin: encoder_clk,
        dt_pin: encoder_dt,
        butt_pin: encoder_butt,
    }
}

// Kept for the follow-up step: the counting loop that consumes EncoderOutput.
//let count: Cell<i32> = Cell::new(0);
//let encoder_fut = async {
//    loop {
//        match select(
//            encoder_clk.wait_for_falling_edge(),
//            encoder_butt.wait_for_falling_edge(),
//        )
//        .await
//        {
//            Either::First(()) => {
//                if encoder_dt.is_high() {
//                    count.set(count.get() + 1);
//                } else {
//                    count.set(count.get() - 1);
//                }
//                //info!("count = {}", count.get());
//            }
//            Either::Second(()) => {
//                count.set(0);
//                //info!("count reset = {}", count.get());
//            }
//        }
//    }
//};
