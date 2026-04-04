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

    return io, mo, np, plt, re, wavfile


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
    base_tone_input = mo.ui.text(value="440", label="Base tone (Hz)")
    preset_harmonics = mo.ui.button(label="Preset - Harmonics")
    mo.hstack([base_tone_input, preset_harmonics])


@app.cell
def __(base_tone_input, mo, preset_harmonics):
    _mags = [10, 5, 3.3, 2, 1]  # 100%, 50%, 33%, 20%, 10%
    try:
        _base = float(base_tone_input.value)
    except ValueError:
        _base = 440.0
    _HARMONICS = "\n".join(
        f"f={_base * (i + 1):.0f}hz mag={_mags[i]}" for i in range(5)
    )
    _default = mo.query_params().get("freqs", "f=440hz mag=10")
    _val = _HARMONICS if preset_harmonics.value else _default
    freq_input = mo.ui.text_area(value=_val, label="Frequencies", rows=5)
    generate_button = mo.ui.button(label="Generate wave", kind="success")
    mo.vstack([freq_input, generate_button])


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
def __(cycles_input, freq_input, generate_button, mo, np, re):
    # only compute after the button has been clicked at least once
    mo.stop(not generate_button.value, mo.md("Click **Generate wave** to compute."))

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
    fft_zoom_left = mo.ui.text(value=_p.get("zoom_left", ""), label="Zoom left (Hz)")
    fft_zoom_right = mo.ui.text(value=_p.get("zoom_right", ""), label="Zoom right (Hz)")
    return fft_zoom_left, fft_zoom_right


@app.cell
def __(SAMPLE_RATE, fft_zoom_left, fft_zoom_right, mo, np, plt, wave):
    _out = None
    if len(wave):
        _n = len(wave)
        _freqs = np.fft.rfftfreq(_n, d=1 / SAMPLE_RATE)
        _mag = np.abs(np.fft.rfft(wave)) / _n
        _fig, _ax = plt.subplots(figsize=(10, 3))
        _ax.plot(_freqs, _mag, linewidth=1.0)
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


if __name__ == "__main__":
    app.run()
