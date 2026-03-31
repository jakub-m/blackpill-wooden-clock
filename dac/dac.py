import marimo

__generated_with = "0.10.16"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo
    import numpy as np
    import matplotlib.pyplot as plt
    return mo, np, plt


@app.cell
def _(mo):
    f1_input = mo.ui.number(start=1, stop=100_000, step=1, value=5, label="Sine frequency f1 (Hz)")
    fs_input = mo.ui.number(start=100, stop=100_000, step=100, value=1000, label="Encoding base frequency fs (Hz)")
    mo.hstack([f1_input, fs_input])
    return f1_input, fs_input


@app.cell
def _(f1_input, fs_input, np):
    f1 = f1_input.value
    fs = fs_input.value
    t = np.linspace(0, 1, fs, endpoint=False)
    sine = np.sin(2 * np.pi * f1 * t)
    return f1, fs, sine, t


@app.cell
def _(f1, plt, sine, t):
    fig1, ax1 = plt.subplots(figsize=(10, 3))
    ax1.plot(t, sine)
    ax1.set_title(f"Sine wave — f1={f1} Hz")
    ax1.set_xlabel("Time (s)")
    ax1.set_ylabel("Amplitude")
    fig1
    return ax1, fig1


@app.cell
def _(f1, fs, np, plt, sine, t):
    # First-order sigma-delta modulator: accumulate error between input and
    # 1-bit quantized output, feeding back to cancel DC drift in the integrator
    n = len(sine)
    sd = np.zeros(n)
    acc = 0.0
    for i in range(n):
        acc += sine[i]
        if acc >= 0:
            sd[i] = 1
            acc -= 1
        else:
            sd[i] = -1
            acc += 1

    # Show 5 cycles of f1 — enough to see bit density variation without crowding
    show = min(n, int(fs / f1 * 5))
    fig2, (ax_sig, ax_sd) = plt.subplots(2, 1, figsize=(10, 5), sharex=True)
    ax_sig.plot(t[:show], sine[:show])
    ax_sig.set_ylabel("Amplitude")
    ax_sig.set_title("Input sine (zoomed)")
    ax_sd.step(t[:show], sd[:show], where="post")
    ax_sd.set_ylabel("±1")
    ax_sd.set_xlabel("Time (s)")
    ax_sd.set_title("Sigma-delta encoded output")
    plt.tight_layout()
    fig2
    return acc, ax_sd, ax_sig, fig2, i, n, sd, show


@app.cell
def _(mo):
    show_sine_fft = mo.ui.switch(label="Show FFT of original sine wave")
    show_sine_fft
    return (show_sine_fft,)


@app.cell
def _(fs, np, plt, sd, show_sine_fft, sine):
    # FFT of the encoded bitstream — magnitude spectrum reveals how sigma-delta
    # pushes quantization noise to high frequencies (noise shaping), leaving f1 clean
    freqs = np.fft.rfftfreq(len(sd), d=1 / fs)
    magnitude = np.abs(np.fft.rfft(sd)) / len(sd)

    fig3, ax_fft = plt.subplots(figsize=(10, 4))
    ax_fft.plot(freqs, magnitude, linewidth=0.8, label="Sigma-delta")
    if show_sine_fft.value:
        sine_magnitude = np.abs(np.fft.rfft(sine)) / len(sine)
        ax_fft.plot(freqs, sine_magnitude, linewidth=0.8, label="Original sine")
    ax_fft.set_xlabel("Frequency (Hz)")
    ax_fft.set_ylabel("Magnitude")
    ax_fft.set_title("FFT of sigma-delta encoded signal")
    ax_fft.legend()
    fig3
    return ax_fft, fig3, freqs, magnitude, sine_magnitude


@app.cell
def _(mo):
    filter_order_input = mo.ui.number(start=1, stop=10, step=1, value=1, label="Filter order")
    filter_cutoff_input = mo.ui.number(start=1, stop=50000, step=1, value=100, label="Filter cutoff (Hz)")
    mo.hstack([filter_order_input, filter_cutoff_input])
    return filter_cutoff_input, filter_order_input


@app.cell
def _(filter_cutoff_input, filter_order_input, fs, np, plt):
    from scipy.signal import butter, sosfreqz

    order = filter_order_input.value
    # Clamp cutoff to just below Nyquist so butter() doesn't error
    cutoff = min(filter_cutoff_input.value, fs / 2 - 1)
    sos = butter(order, cutoff, btype="low", fs=fs, output="sos")

    w, h = sosfreqz(sos, worN=4096, fs=fs)
    fig4, ax_fr = plt.subplots(figsize=(10, 3))
    ax_fr.plot(w, 20 * np.log10(np.abs(h) + 1e-12), linewidth=0.9)
    ax_fr.set_xlabel("Frequency (Hz)")
    ax_fr.set_ylabel("Magnitude (dB)")
    ax_fr.set_title(f"Butterworth filter response — order={order}, cutoff={cutoff} Hz")
    ax_fr.set_ylim(-80, 5)
    fig4
    return butter, cutoff, order, sos, sosfreqz


@app.cell
def _(fs, np, plt, sd, sos):
    from scipy.signal import sosfilt

    sd_filtered = sosfilt(sos, sd)

    freqs_f = np.fft.rfftfreq(len(sd_filtered), d=1 / fs)
    mag_filtered = np.abs(np.fft.rfft(sd_filtered)) / len(sd_filtered)

    fig5, ax_f = plt.subplots(figsize=(10, 4))
    ax_f.plot(freqs_f, mag_filtered, linewidth=0.8)
    ax_f.set_xlabel("Frequency (Hz)")
    ax_f.set_ylabel("Magnitude")
    ax_f.set_title("FFT of filtered sigma-delta signal")
    fig5
    return sd_filtered,


@app.cell
def _(f1, fs, np, sd_filtered):
    fft_vals = np.fft.rfft(sd_filtered)
    freqs_snr = np.fft.rfftfreq(len(sd_filtered), d=1 / fs)
    f1_bin = int(np.argmin(np.abs(freqs_snr - f1)))
    # Include one neighbor on each side to capture spectral leakage at f1
    signal_bins = set(range(max(0, f1_bin - 1), min(len(fft_vals), f1_bin + 2)))
    signal_power = sum(np.abs(fft_vals[b]) ** 2 for b in signal_bins)
    noise_power = sum(np.abs(fft_vals[b]) ** 2 for b in range(len(fft_vals)) if b not in signal_bins)
    snr_db = 10 * np.log10(signal_power / noise_power) if noise_power > 0 else float("inf")
    # Standard ENOB formula derived from ideal ADC SNR = 6.02*N + 1.76 dB
    enob = (snr_db - 1.76) / 6.02
    return enob, snr_db


@app.cell
def _(enob, f1, mo, snr_db):
    osr_note = "OSR = fs / (2·f1) — roughly **5 extra bits per decade** of oversampling"
    explanation = mo.md(
        f"## How this decoder works\n\n"
        "**Sigma-delta encoding** converts the analog sine wave into a 1-bit stream (±1) "
        "by running a feedback loop: at each clock tick the input is added to an accumulator, "
        "the sign of the accumulator is output as the bit, and that bit is subtracted back — "
        "keeping the accumulator bounded and forcing the *average* bit density to track the input amplitude.\n\n"
        "**Decoding = low-pass filtering.** The high-frequency content of the 1-bit stream is "
        "quantisation noise that the modulator deliberately shaped away from the signal band (noise shaping). "
        f"The Butterworth filter passes the signal at **f1 = {f1} Hz** and rejects everything above the cutoff.\n\n"
        "**SNR and ENOB** are measured empirically from the FFT of the filtered output:\n\n"
        "- Signal power = energy in the FFT bin(s) at f1\n"
        "- Noise power = energy in all other bins\n"
        "- SNR = 10 · log₁₀(P_signal / P_noise)\n"
        "- ENOB = (SNR − 1.76) / 6.02  (same formula as for an ideal N-bit ADC)\n\n"
        "**What the knobs do**\n\n"
        "| Parameter | Effect |\n"
        "|-----------|--------|\n"
        "| Higher fs (oversampling ratio) | More noise pushed out of band → higher SNR |\n"
        "| Higher filter order | Steeper rolloff → more noise rejected → higher SNR |\n"
        "| Lower cutoff | Narrower passband → less noise, but must stay above f1 |\n\n"
        f"A first-order sigma-delta at {osr_note}."
    )
    mo.vstack([
        mo.hstack([
            mo.stat(value=f"{snr_db:.1f} dB", label="SNR"),
            mo.stat(value=f"{enob:.2f} bits", label="ENOB"),
        ]),
        explanation,
    ])


if __name__ == "__main__":
    app.run()
