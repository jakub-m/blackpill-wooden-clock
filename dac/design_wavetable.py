import marimo

__generated_with = "0.11.0"
app = marimo.App()


@app.cell
def __():
    import marimo as mo
    import matplotlib.pyplot as plt
    import numpy as np
    import re
    import io
    import scipy.io.wavfile as wavfile
    import scipy.signal as signal

    return io, mo, np, plt, re, signal, wavfile


@app.cell
def __(mo):
    mo.accordion(
        {
            "Input format": mo.md(
                """
Each line defines one sine component added to the output wave:

```
f=<frequency>hz  mag=<0-10>
```

- **f** — frequency in Hz (e.g. `f=440hz`)
- **mag** — relative magnitude where 10 = full volume, 5 = half (default: 10)

**Examples:**

```
f=440hz mag=10
f=880hz mag=5
f=220hz mag=3
```

Lines that don't match the format are ignored.
The final wave is normalised to [-1, 1] before playback and display.
"""
            )
        }
    )


@app.cell
def __(mo):
    _default = mo.query_params().get("freqs", "f=440hz mag=10")
    get_freq_text, set_freq_text = mo.state(_default)
    return get_freq_text, set_freq_text


@app.cell
def __(mo, set_freq_text):
    base_tone_input = mo.ui.text(value="440", label="Base tone (Hz)")
    num_harmonics_input = mo.ui.number(value=5, start=1, stop=32, step=1, label="Harmonics")
    _mags = [10, 5, 3.3, 2, 1]
    _warm_mags = [1.0, 0.5, 0.33, 0.25, 0.10]

    def _make_preset(mags):
        base = float(base_tone_input.value or 440)
        n = int(num_harmonics_input.value or 5)
        return "\n".join(
            f"f={base * (i + 1):.0f}hz mag={mags[i] * 10 if i < len(mags) else round(mags[-1] * 10 / (i - len(mags) + 2), 2)}"
            for i in range(n)
        )

    preset_harmonics = mo.ui.button(
        label="Harmonics",
        on_change=lambda _: set_freq_text(_make_preset(_mags)),
    )
    preset_warm = mo.ui.button(
        label="Warm 5h",
        on_change=lambda _: set_freq_text(_make_preset(_warm_mags)),
    )
    preset_woody = mo.ui.button(
        label="Woody",
        on_change=lambda _: set_freq_text("\n".join(
            f"f={float(base_tone_input.value or 440) * mult:.0f}hz mag={mag * 10}"
            for mult, mag in [(1, 1.0), (3, 0.4), (5, 0.15), (7, 0.05)]
        )),
    )
    preset_brassy = mo.ui.button(
        label="Brassy",
        on_change=lambda _: set_freq_text("\n".join(
            f"f={float(base_tone_input.value or 440) * mult:.0f}hz mag={mag * 10}"
            for mult, mag in [(1, 1.0), (2, 0.7), (3, 0.5), (4, 0.4)]
        )),
    )
    mo.vstack([
        mo.hstack([base_tone_input, num_harmonics_input]),
        mo.hstack([preset_harmonics, preset_warm, preset_woody, preset_brassy], wrap=True),
    ])


@app.cell
def __(get_freq_text, mo):
    freq_input = mo.ui.text_area(value=get_freq_text(), label="Frequencies", rows=5)
    freq_input


@app.cell
def __(mo):
    get_gen_count, set_gen_count = mo.state(0)
    return get_gen_count, set_gen_count


@app.cell
def __(get_gen_count, mo, set_gen_count):
    generate_button = mo.ui.button(
        label="Generate wave",
        kind="success",
        on_change=lambda _: set_gen_count(get_gen_count() + 1),
    )
    generate_button


@app.cell
def __(mo):
    mo.Html("""
    <script>
    document.addEventListener('keydown', function(e) {
        if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
            e.preventDefault();
            for (const btn of document.querySelectorAll('button')) {
                if (btn.textContent.trim() === 'Generate wave') {
                    btn.click();
                    break;
                }
            }
        }
    });
    </script>
    """)


@app.cell
def __(cycles_input, freq_input, get_gen_count, mo, np, re):
    mo.stop(not get_gen_count(), mo.md("Click **Generate wave** to compute."))

    # persist current inputs to URL so the page can be bookmarked / shared
    mo.query_params()["freqs"] = freq_input.value
    mo.query_params()["cycles"] = cycles_input.value

    def _parse(text):
        result = []
        for line in text.strip().splitlines():
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            f_m = re.search(r"f\s*=\s*([\d.]+)\s*hz?", line, re.IGNORECASE)
            mag_m = re.search(r"mag\s*=\s*([\d.]+)", line, re.IGNORECASE)
            if f_m:
                result.append((float(f_m.group(1)), float(mag_m.group(1)) if mag_m else 10.0))
        return result

    SAMPLE_RATE = 44100

    try:
        cycles = max(0.5, float(cycles_input.value.strip()))
    except ValueError:
        cycles = 3.0

    tone_list = _parse(freq_input.value)

    if tone_list:
        _base_freq = min(f for f, _ in tone_list)
        _duration = cycles / _base_freq
        t = np.linspace(0, _duration, int(SAMPLE_RATE * _duration), endpoint=False)
        wave = sum((mag / 10.0) * np.sin(2 * np.pi * f * t) for f, mag in tone_list)
        _peak = np.max(np.abs(wave))
        if _peak > 0:
            wave = wave / _peak
    else:
        t = np.array([])
        wave = np.array([])

    return SAMPLE_RATE, cycles, t, tone_list, wave


@app.cell
def __(cycles, plt, t, tone_list, wave):
    _out = None
    if len(wave):
        _fig, _ax = plt.subplots(figsize=(10, 3))
        _ax.plot(t * 1000, wave, linewidth=1.0)
        _ax.set_xlabel("Time (ms)")
        _ax.set_ylabel("Amplitude")
        _label = ", ".join(f"{f} Hz x{m}" for f, m in tone_list)
        _ax.set_title(f"{_label}  --  {cycles:.4g} cycles")
        _ax.grid(True, alpha=0.3)
        plt.tight_layout()
        _out = _fig
    _out


@app.cell
def __(mo):
    cycles_input = mo.ui.text(value=mo.query_params().get("cycles", "3"), label="Cycles to plot")
    cycles_input


@app.cell
def __(mo):
    _p = mo.query_params()
    fft_zoom_left = mo.ui.text(value=_p.get("zoom_left", "0"), label="Zoom left (Hz)")
    fft_zoom_right = mo.ui.text(value=_p.get("zoom_right", "10000"), label="Zoom right (Hz)")
    return fft_zoom_left, fft_zoom_right


@app.cell
def __(SAMPLE_RATE, fft_zoom_left, fft_zoom_right, mo, np, plt, wave):
    _out = None
    if len(wave):
        _n = len(wave)
        _freqs = np.fft.rfftfreq(_n, d=1 / SAMPLE_RATE)
        _mag = np.abs(np.fft.rfft(wave)) / _n
        _fig, _ax = plt.subplots(figsize=(10, 3))
        _ax.bar(_freqs, _mag, width=(_freqs[1] - _freqs[0]) if len(_freqs) > 1 else 1.0, color="lightgray", edgecolor="none")
        _ax.set_xlabel("Frequency (Hz)")
        _ax.set_ylabel("Magnitude")
        _ax.set_title("FFT")
        _ax.grid(True, alpha=0.3)

        def _parse_hz(val):
            try:
                return float(val.strip())
            except ValueError:
                return None

        _left = _parse_hz(fft_zoom_left.value)
        _right = _parse_hz(fft_zoom_right.value)
        if _left is not None or _right is not None:
            _ax.set_xlim(left=_left, right=_right)

        mo.query_params()["zoom_left"] = fft_zoom_left.value
        mo.query_params()["zoom_right"] = fft_zoom_right.value

        plt.tight_layout()
        _out = mo.vstack([_fig, mo.hstack([fft_zoom_left, fft_zoom_right])])
    _out


@app.cell
def __(SAMPLE_RATE, io, mo, np, wave, wavfile):
    _out = None
    if len(wave):
        _buf = io.BytesIO()
        wavfile.write(_buf, SAMPLE_RATE, (wave * 32767).astype(np.int16))
        import base64 as _base64
        _b64 = _base64.b64encode(_buf.getvalue()).decode()
        # mo.audio in this version has no loop parameter, so use raw HTML
        _out = mo.Html(f'<audio controls loop src="data:audio/wav;base64,{_b64}"></audio>')
    _out


@app.cell
def __(mo):
    get_sd_count, set_sd_count = mo.state(0)
    return get_sd_count, set_sd_count


@app.cell
def __(mo):
    sd_samples_input = mo.ui.number(value=1024, start=64, stop=65536, step=1, label="SD samples")
    sd_filename_input = mo.ui.text(value="sigma.txt", label="Filename")
    return sd_filename_input, sd_samples_input


@app.cell
def __(get_sd_count, mo, sd_filename_input, sd_samples_input, set_sd_count):
    sd_generate_button = mo.ui.button(
        label="Generate sigma-delta",
        kind="success",
        on_change=lambda _: set_sd_count(get_sd_count() + 1),
    )
    mo.hstack([sd_samples_input, sd_filename_input, sd_generate_button])


@app.cell
def __(get_sd_count, np, sd_samples_input, tone_list):
    # always return so downstream cells are never undefined
    if not get_sd_count() or not tone_list:
        sd_bits = np.array([], dtype=np.int8)
        sd_base_freq = 440.0
        sd_n = 0
    else:
        sd_n = int(sd_samples_input.value or 1024)
        sd_base_freq = min(f for f, _ in tone_list)
        _period = 1.0 / sd_base_freq

        # recompute wave for exactly 1 cycle at N evenly-spaced points
        _t = np.linspace(0, _period, sd_n, endpoint=False)
        _wave1 = sum((mag / 10.0) * np.sin(2 * np.pi * f * _t) for f, mag in tone_list)
        _peak = np.max(np.abs(_wave1))
        if _peak > 0:
            _wave1 = _wave1 / _peak

        # first-order sigma-delta: accumulator tracks running error between
        # the analog input and the 1-bit output stream (+1/-1)
        _acc = 0.0
        sd_bits = []
        for _s in _wave1:
            _acc += _s
            if _acc >= 0:
                sd_bits.append(1)
                _acc -= 1.0
            else:
                sd_bits.append(0)
                _acc += 1.0
        sd_bits = np.array(sd_bits, dtype=np.int8)
    return sd_base_freq, sd_bits, sd_n


@app.cell
def __(plt, sd_base_freq, sd_bits, sd_n):
    _out = None
    if sd_n > 0:
        _fig, _ax = plt.subplots(figsize=(10, 2))
        _ax.step(range(sd_n), sd_bits, where="post", linewidth=0.6, color="steelblue")
        _ax.set_ylim(-0.1, 1.1)
        _ax.set_xlabel("Sample")
        _ax.set_ylabel("Bit")
        _ax.set_title(f"Sigma-delta  —  {sd_n} samples @ {sd_base_freq:.1f} Hz (1 cycle)")
        _ax.grid(True, alpha=0.3)
        plt.tight_layout()
        _out = _fig
    _out


@app.cell
def __(mo, sd_base_freq, sd_bits, sd_filename_input, sd_n, tone_list):
    def _write(bits, reversed_polarity):
        _step_s = 1.0 / (sd_base_freq * sd_n)
        _label = ", ".join(f"{f} Hz x{m}" for f, m in tone_list)
        _lines = [
            f"# Signal: {_label}",
            f"# Base frequency: {sd_base_freq:.6g} Hz",
            f"# Samples per cycle: {sd_n}",
            f"# Sample step: {_step_s * 1e3:.6g} ms" if _step_s >= 1e-3 else f"# Sample step: {_step_s * 1e6:.6g} us",
            f"# Sigma-delta encoding, 1-bit first-order, 1 full cycle",
            f"# Polarity: {'reversed (0 and 1 swapped)' if reversed_polarity else 'normal'}",
        ] + [str(b) for b in bits.tolist()]
        with open(sd_filename_input.value or "sigma.txt", "w") as _f:
            _f.write("\n".join(_lines) + "\n")

    sd_reversed_checkbox = mo.ui.checkbox(label="Reversed")
    sd_save_button = mo.ui.button(
        label="Save",
        on_change=lambda _: _write(1 - sd_bits if sd_reversed_checkbox.value else sd_bits, sd_reversed_checkbox.value),
    )
    mo.hstack([sd_save_button, sd_reversed_checkbox])


@app.cell
def __(mo):
    # static default — decoupled from sd_base_freq so this cell always renders
    cutoff_input = mo.ui.number(
        value=880,
        start=1,
        stop=100000,
        step=1,
        label="Butterworth-1 cutoff (Hz)",
    )
    cutoff_input


@app.cell
def __(cutoff_input, cycles, np, sd_base_freq, sd_bits, sd_n, signal):
    # always return variables so downstream cells are never undefined
    if sd_n == 0 or len(sd_bits) == 0:
        sd_filtered = np.array([])
        sd_filt_t = np.array([])
        sd_filt_sample_rate = 1.0
    else:
        _sd_sample_rate = sd_n * sd_base_freq
        _total = int(sd_n * cycles)
        _tiled = np.tile(sd_bits, int(np.ceil(cycles)))[:_total].astype(np.float64)
        # shift 0/1 → -1/+1 so the filter operates on a zero-centred signal
        _bipolar = _tiled * 2.0 - 1.0
        _cutoff = float(cutoff_input.value or sd_base_freq * 2)
        _nyq = _sd_sample_rate / 2.0
        _b, _a = signal.butter(1, min(_cutoff / _nyq, 0.9999), btype="low")
        sd_filtered = signal.filtfilt(_b, _a, _bipolar)
        sd_filt_t = np.linspace(0, cycles / sd_base_freq, _total, endpoint=False)
        sd_filt_sample_rate = _sd_sample_rate
    return sd_filt_sample_rate, sd_filt_t, sd_filtered


@app.cell
def __(cycles, plt, sd_base_freq, sd_filt_t, sd_filtered):
    _out = None
    if len(sd_filtered):
        _fig, _ax = plt.subplots(figsize=(10, 3))
        _ax.plot(sd_filt_t * 1000, sd_filtered, linewidth=0.8, color="steelblue")
        _ax.set_xlabel("Time (ms)")
        _ax.set_ylabel("Amplitude")
        _ax.set_title(f"Filtered sigma-delta  —  {cycles:.4g} cycles @ {sd_base_freq:.1f} Hz")
        _ax.grid(True, alpha=0.3)
        plt.tight_layout()
        _out = _fig
    _out


@app.cell
def __(fft_zoom_left, fft_zoom_right, mo, np, plt, sd_filt_sample_rate, sd_filtered):
    _out = None
    if len(sd_filtered):
        _n = len(sd_filtered)
        _freqs = np.fft.rfftfreq(_n, d=1.0 / sd_filt_sample_rate)
        _mag = np.abs(np.fft.rfft(sd_filtered)) / _n
        _fig, _ax = plt.subplots(figsize=(10, 3))
        _ax.bar(_freqs, _mag, width=(_freqs[1] - _freqs[0]) if len(_freqs) > 1 else 1.0, color="lightgray", edgecolor="none")
        _ax.set_xlabel("Frequency (Hz)")
        _ax.set_ylabel("Magnitude")
        _ax.set_title("FFT — filtered sigma-delta")
        _ax.grid(True, alpha=0.3)

        def _parse_hz(val):
            try:
                return float(val.strip())
            except ValueError:
                return None

        _left = _parse_hz(fft_zoom_left.value)
        _right = _parse_hz(fft_zoom_right.value)
        if _left is not None or _right is not None:
            _ax.set_xlim(left=_left, right=_right)

        plt.tight_layout()
        _out = _fig
    _out


if __name__ == "__main__":
    app.run()
