import marimo

__generated_with = "0.25.2"
app = marimo.App()

with app.setup:
    from html import escape
    from types import ModuleType
    from typing import Any


@app.cell
def _():
    import marimo as mo
    import numpy as np
    import matplotlib.pyplot as plt

    return mo, np, plt


@app.cell
def _(mo: ModuleType):
    freq_input = mo.ui.text(value="1000")
    sample_period_input = mo.ui.text(value="10")
    max_duty_input = mo.ui.text(value="720")
    cycles_input = mo.ui.number(start=1, step=1, value=1)

    def with_label(control: Any, label: str) -> Any:
        # The label sits beside the control, not above it, so each input reads as one row.
        return mo.hstack([control, mo.md(label)], justify="start", align="center", gap=0.5)

    mo.vstack(
        [
            with_label(freq_input, "Frequency (Hz)"),
            with_label(sample_period_input, "Sample period (us)"),
            with_label(max_duty_input, "Max duty value"),
            with_label(cycles_input, "n cycles"),
        ]
    )
    return cycles_input, freq_input, max_duty_input, sample_period_input


@app.cell
def _(cycles_input, freq_input, max_duty_input, mo, np, plt, sample_period_input):
    try:
        frequency_hz = float(freq_input.value)
        sample_period_us = float(sample_period_input.value)
        max_duty_value = int(max_duty_input.value)
        n_cycles = int(cycles_input.value)
    except (TypeError, ValueError):
        # Stops this cell here so nothing is plotted or printed for input that is not a number.
        mo.stop(
            True,
            mo.md("Enter numbers for the frequency and the sample period, an integer for the max duty value, and an integer for n cycles."),
        )
    if frequency_hz <= 0:
        mo.stop(True, mo.md("Frequency must be greater than 0 Hz."))
    if sample_period_us <= 0:
        mo.stop(True, mo.md("Sample period must be greater than 0 us."))
    if max_duty_value < 0:
        mo.stop(True, mo.md("Max duty value must be 0 or greater."))
    if max_duty_value > 65535:
        # The Rust array is typed u16, so larger values would overflow in the target code.
        mo.stop(True, mo.md("Max duty value must be at most 65535 to fit the Rust u16 array."))
    if n_cycles < 1:
        mo.stop(True, mo.md("n cycles must be 1 or greater."))

    def to_duty(wave: Any) -> Any:
        # The sine runs from -1 to 1. Shifting and halving maps it to 0..1, which is a duty
        # fraction, so the max duty value can set the full-scale output.
        return (wave + 1) / 2 * max_duty_value

    # The window is whole cycles, so the printed samples end at a cycle boundary.
    window_s = n_cycles / frequency_hz
    # The sample instants share the plotted window so the markers sit on the curve shown.
    t = np.linspace(0, window_s, 2000)
    sample_period_s = sample_period_us * 1e-6
    # The 1e-9 tolerance stops float error like 0.01 / 1e-4 = 100.00000000000001 from adding an extra sample at the window edge.
    sample_count = int(np.floor(window_s / sample_period_s + 1e-9))
    sample_t = np.arange(sample_count) * sample_period_s
    sample_values = np.sin(2 * np.pi * frequency_hz * sample_t)
    sample_duty = to_duty(sample_values)

    fig, ax = plt.subplots()
    ax.plot(t, to_duty(np.sin(2 * np.pi * frequency_hz * t)))
    ax.plot(sample_t, sample_duty, "o")
    ax.set_xlabel("Time (s)")
    ax.set_ylabel("Duty value")
    ax.set_title(f"Sine wave at {frequency_hz} Hz, sampled every {sample_period_us} us")
    ax.grid(True)
    print(f"{len(sample_duty)} samples, {n_cycles} cycles, max duty value {max_duty_value}")
    for index, (time_s, value) in enumerate(zip(sample_t, sample_duty)):
        print(f"{index}\t{time_s * 1e6:.3f} us\t{value:.3f}")

    rust_values = ", ".join(str(int(round(value))) for value in sample_duty)
    rust_text = (
        f"// Frequency: {frequency_hz} Hz, sample period: {sample_period_us} us, max duty value: {max_duty_value}\n"
        f"let sine_sample: [u16; {len(sample_duty)}] = [{rust_values}];"
    )
    # The text sits in a data attribute so the click copies it in the browser with no server round trip.
    copy_button = mo.Html(
        f'<button data-text="{escape(rust_text)}" onclick="navigator.clipboard.writeText(this.dataset.text)">'
        "Copy as Rust array</button>"
    )
    mo.vstack([fig, copy_button, mo.md(f"```rust\n{rust_text}\n```")])
    return


if __name__ == "__main__":
    app.run()
