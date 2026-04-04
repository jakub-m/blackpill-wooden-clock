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


if __name__ == "__main__":
    app.run()
