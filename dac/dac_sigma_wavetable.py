import marimo

__generated_with = "0.11.0"
app = marimo.App()


@app.cell
def __():
    import marimo as mo
    import matplotlib.pyplot as plt
    import numpy as np
    from scipy import signal

    return mo, np, plt, signal


@app.cell
def __(mo):
    # read from URL so state survives page reload
    _default_osr = mo.query_params().get("oversampling", "256")

    oversampling_input = mo.ui.text(value=_default_osr, label="Oversampling (1–10000)")
    f1_input = mo.ui.text(
        value=mo.query_params().get("f1", "440"), label="Base signal frequency f1 (Hz)"
    )
    x_range_input = mo.ui.text(
        value=mo.query_params().get("x_range", "1"), label="X range (cycles)"
    )
    mo.vstack([oversampling_input, f1_input, x_range_input])


@app.cell
def __(f1_input, mo, oversampling_input, x_range_input):
    # clamp to valid range and write back so the URL reflects the current value
    _raw = oversampling_input.value.strip()
    try:
        oversampling = max(1, min(10000, int(_raw)))
    except ValueError:
        oversampling = 256

    try:
        x_range = max(0.001, float(x_range_input.value.strip()))
    except ValueError:
        x_range = 1.0

    mo.query_params()["oversampling"] = str(oversampling)
    mo.query_params()["f1"] = f1_input.value.strip()
    mo.query_params()["x_range"] = str(x_range)
    oversampling, x_range


@app.cell
def __(f1_input, np, oversampling, plt, x_range):
    f1 = float(f1_input.value)
    # f2 derived from oversampling ratio: one wavetable entry per output sample
    f2 = oversampling * f1

    t_end = x_range / f1

    wavetable = np.sin(2 * np.pi * np.linspace(0, 1, oversampling, endpoint=False))

    t_samples = np.arange(0, t_end, 1 / f2)
    phase = (f1 * t_samples) % 1.0
    indices = (phase * oversampling).astype(int) % oversampling
    y_samples = wavetable[indices]

    t_cont = np.linspace(0, t_end, 10000)
    y_cont = np.sin(2 * np.pi * f1 * t_cont)

    fig, ax = plt.subplots(figsize=(10, 4))
    ax.plot(t_cont * 1000, y_cont, linewidth=1.5, alpha=0.5)
    ax.stem(
        t_samples * 1000,
        y_samples,
        linefmt="C1-",
        markerfmt=" ",
        basefmt=" ",
    )
    ax.set_xlabel("Time (ms)")
    ax.set_ylabel("Amplitude")
    ax.set_title(
        f"Wavetable DAC  |  f1={f1} Hz  |  OSR={oversampling}  |  f2={f2:.0f} Hz"
    )
    ax.legend()
    ax.grid(True, alpha=0.3)
    plt.tight_layout()
    return f1, f2, fig, indices, t_end, t_samples, wavetable, y_samples


@app.cell
def __(fig):
    fig


@app.cell
def __(np, plt, t_samples, y_samples):
    # first-order sigma-delta on the wavetable output
    integrator = 0.0
    bitstream = np.empty(len(y_samples), dtype=np.float64)
    for i, sample in enumerate(y_samples):
        bit = 1.0 if integrator >= 0 else -1.0
        integrator += sample - bit
        bitstream[i] = bit

    fig2, ax2 = plt.subplots(figsize=(10, 4))
    ax2.step(t_samples * 1000, bitstream, where="post", color="C2", linewidth=1.0)
    ax2.set_xlabel("Time (ms)")
    ax2.set_ylabel("Value (+1 / -1)")
    ax2.set_title("Sigma-delta bitstream (wavetable input)")
    ax2.grid(True, alpha=0.3)
    plt.tight_layout()
    return bitstream, fig2


@app.cell
def __(fig2):
    fig2


@app.cell
def __(bitstream, f2, fft_zoom_left, fft_zoom_right, np, plt):
    _n = len(bitstream)
    _freqs = np.fft.rfftfreq(_n, d=1 / f2)
    _mag = np.abs(np.fft.rfft(bitstream)) / _n

    fig3, ax3 = plt.subplots(figsize=(10, 4))
    ax3.bar(_freqs, _mag, width=_freqs[1] - _freqs[0], color="C2", log=True)
    ax3.set_xlabel("Frequency (Hz)")
    ax3.set_ylabel("Magnitude")
    ax3.set_title("FFT — sigma-delta bitstream")
    ax3.grid(True, alpha=0.3)
    if fft_zoom_left is not None or fft_zoom_right is not None:
        ax3.set_xlim(left=fft_zoom_left, right=fft_zoom_right)
    plt.tight_layout()
    return fig3


@app.cell
def __(fig3):
    fig3


@app.cell
def __(mo):
    fc_input = mo.ui.text(
        value=mo.query_params().get("fc", "1000"),
        label="Butterworth cutoff frequency (Hz)",
    )
    step_input = mo.ui.text(
        value=mo.query_params().get("step", "1"), label="Wavetable sample step"
    )
    fft_zoom_left_input = mo.ui.text(
        value=mo.query_params().get("fft_zoom_left", ""), label="FFT zoom left (Hz)"
    )
    fft_zoom_right_input = mo.ui.text(
        value=mo.query_params().get("fft_zoom_right", ""), label="FFT zoom right (Hz)"
    )
    mo.vstack([fc_input, step_input, fft_zoom_left_input, fft_zoom_right_input])


@app.cell
def __(
    bitstream,
    f1,
    f2,
    fc_input,
    fft_zoom_left_input,
    fft_zoom_right_input,
    mo,
    np,
    plt,
    step_input,
    t_samples,
    x_range,
):
    try:
        wavetable_step = max(0.01, float(step_input.value.strip()))
    except ValueError:
        wavetable_step = 1.0
    mo.query_params()["step"] = str(wavetable_step)
    mo.query_params()["fc"] = fc_input.value.strip()

    def _parse_zoom(val):
        try:
            return float(val.strip())
        except ValueError:
            return None

    fft_zoom_left = _parse_zoom(fft_zoom_left_input.value)
    fft_zoom_right = _parse_zoom(fft_zoom_right_input.value)
    mo.query_params()["fft_zoom_left"] = fft_zoom_left_input.value.strip()
    mo.query_params()["fft_zoom_right"] = fft_zoom_right_input.value.strip()
    _n_src = len(bitstream)
    # each output position i reads from the last index of its step-group, wrapping
    # cyclically: e.g. step=2, n=6 → indices [1,3,5,1,3,5]
    _indices = ((np.arange(_n_src) + 1) * wavetable_step - 1).astype(int) % _n_src
    bitstream_stepped = bitstream[_indices]
    t_samples_stepped = t_samples

    _freqs_s = np.fft.rfftfreq(len(bitstream_stepped), d=1 / f2)
    _mag_s = np.abs(np.fft.rfft(bitstream_stepped)) / len(bitstream_stepped)

    fig5, (ax5a, ax5b) = plt.subplots(2, 1, figsize=(10, 8))

    ax5a.step(
        t_samples_stepped * 1000,
        bitstream_stepped,
        where="post",
        color="C3",
        linewidth=1.0,
    )
    ax5a.set_xlabel("Time (ms)")
    ax5a.set_ylabel("Value (+1 / -1)")
    ax5a.set_title(
        f"Stepped bitstream (step={wavetable_step}, {len(bitstream_stepped)} samples)"
    )
    ax5a.grid(True, alpha=0.3)

    ax5b.bar(_freqs_s, _mag_s, width=_freqs_s[1] - _freqs_s[0], color="C3", log=True)
    ax5b.set_xlabel("Frequency (Hz)")
    ax5b.set_ylabel("Magnitude")
    ax5b.set_title("FFT — stepped bitstream")
    ax5b.grid(True, alpha=0.3)

    if fft_zoom_left is not None or fft_zoom_right is not None:
        ax5b.set_xlim(left=fft_zoom_left, right=fft_zoom_right)
    plt.tight_layout()
    return (
        bitstream_stepped,
        fft_zoom_left,
        fft_zoom_right,
        fig5,
        t_samples_stepped,
        wavetable_step,
    )


@app.cell
def __(fig5):
    fig5


@app.cell
def __(
    bitstream_stepped,
    f2,
    fc_input,
    fft_zoom_left,
    fft_zoom_right,
    np,
    plt,
    signal,
    t_samples_stepped,
    x_range,
):
    fc = float(fc_input.value)
    # nyquist-normalised cutoff; clamp to just below nyquist to keep filter stable
    _fc_norm = min(fc, f2 / 2 * 0.9999) / (f2 / 2)
    _b, _a = signal.butter(1, _fc_norm, btype="low")
    filtered = signal.lfilter(_b, _a, bitstream_stepped)

    _n = len(filtered)
    _freqs = np.fft.rfftfreq(_n, d=1 / f2)
    _mag = np.abs(np.fft.rfft(filtered)) / _n

    fig4, (ax4a, ax4b) = plt.subplots(2, 1, figsize=(10, 8))

    ax4a.plot(t_samples_stepped * 1000, filtered, linewidth=1.0, color="C1")
    ax4a.set_xlabel("Time (ms)")
    ax4a.set_ylabel("Amplitude")
    ax4a.set_title(f"Filtered signal (Butterworth order-1, fc={fc} Hz)")
    ax4a.grid(True, alpha=0.3)

    ax4b.bar(_freqs, _mag, width=_freqs[1] - _freqs[0], color="C1", log=True)
    ax4b.axvline(fc, color="C3", linestyle="--", linewidth=1.0, label=f"cutoff {fc} Hz")
    ax4b.set_xlabel("Frequency (Hz)")
    ax4b.set_ylabel("Magnitude")
    ax4b.set_title("FFT — filtered signal")
    ax4b.legend()
    ax4b.grid(True, alpha=0.3)

    if fft_zoom_left is not None or fft_zoom_right is not None:
        ax4b.set_xlim(left=fft_zoom_left, right=fft_zoom_right)
    plt.tight_layout()
    return fig4, filtered


@app.cell
def __(fig4):
    fig4


@app.cell
def __(bitstream_stepped, f1, f2, mo, wavetable_step, x_range):
    import pathlib as _pathlib

    save_path_input = mo.ui.text(
        value=str(_pathlib.Path.cwd() / "out.txt"),
        label="Save path",
        full_width=True,
    )

    def _do_save(_value):
        _dt = 1 / f2
        _bits = ((bitstream_stepped + 1) / 2).astype(int)
        _path = _pathlib.Path(save_path_input.value.strip())
        _val_mul = 5
        with open(_path, "w") as _f:
            _f.write("# sigma-delta bitstream\n")
            _f.write(
                f"# f1 = {f1} Hz, oversampling = {f2 / f1:.0f}, wavetable_step = {wavetable_step}, x_range = {x_range} cycles\n"
            )
            _dt_human = f"{_dt * 1e3:.6g} ms" if _dt >= 1e-3 else f"{_dt * 1e6:.6g} us"
            _f.write(f"# sampling interval = {_dt_human}  ({1 / _dt:.2f} Hz)\n")
            _f.write(f"# values: 0 = low, {_val_mul} = high\n")
            for _b in _bits:
                _f.write(f"{_b * _val_mul}\n")

    save_button = mo.ui.button(label="Save signal", on_change=_do_save)
    mo.hstack([save_path_input, save_button])


if __name__ == "__main__":
    app.run()
