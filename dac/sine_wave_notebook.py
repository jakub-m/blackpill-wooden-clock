import marimo

__generated_with = "0.25.2"
app = marimo.App()

with app.setup:
    from types import ModuleType
    from typing import Any


@app.cell
def _() -> tuple[ModuleType, ModuleType, ModuleType]:
    import marimo as mo
    import numpy as np
    import matplotlib.pyplot as plt

    return mo, np, plt


@app.cell
def _(mo: ModuleType) -> tuple[Any, Any]:
    freq_input = mo.ui.text(value="440", label="Frequency (Hz)")
    sample_size_input = mo.ui.text(value="100", label="Sample size (us)")
    mo.vstack([freq_input, sample_size_input])
    return freq_input, sample_size_input


@app.cell
def _(
    freq_input: Any,
    mo: ModuleType,
    np: ModuleType,
    plt: ModuleType,
    sample_size_input: Any,
) -> None:
    try:
        frequency_hz = float(freq_input.value)
        sample_period_us = float(sample_size_input.value)
    except ValueError:
        # Stops this cell here so nothing is plotted or printed for input that is not a number.
        mo.stop(True, mo.md("Enter numbers for the frequency and the sample size."))
    if sample_period_us <= 0:
        mo.stop(True, mo.md("Sample size must be greater than 0 us."))

    window_s = 0.01
    # The sample instants share the plotted window so the markers sit on the curve shown.
    t = np.linspace(0, window_s, 2000)
    sample_period_s = sample_period_us * 1e-6
    # The 1e-9 tolerance stops float error like 0.01 / 1e-4 = 100.00000000000001 from adding an extra sample at the window edge.
    sample_count = int(np.floor(window_s / sample_period_s + 1e-9))
    sample_t = np.arange(sample_count) * sample_period_s
    sample_values = np.sin(2 * np.pi * frequency_hz * sample_t)

    fig, ax = plt.subplots()
    ax.plot(t, np.sin(2 * np.pi * frequency_hz * t))
    ax.plot(sample_t, sample_values, "o")
    ax.set_xlabel("Time (s)")
    ax.set_ylabel("Amplitude")
    ax.set_title(f"Sine wave at {frequency_hz} Hz, sampled every {sample_period_us} us")
    ax.grid(True)
    fig

    print(f"{len(sample_values)} samples")
    for index, (time_s, value) in enumerate(zip(sample_t, sample_values)):
        print(f"{index}\t{time_s * 1e6:.3f} us\t{value:.6f}")
    return None


if __name__ == "__main__":
    app.run()
