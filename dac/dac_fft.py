import marimo

__generated_with = "0.10.16"
app = marimo.App(width="medium")


@app.cell(hide_code=True)
def _():
    import marimo as mo
    import numpy as np
    import matplotlib.pyplot as plt
    from scipy import signal as sp_signal
    return mo, np, plt, sp_signal


@app.cell(hide_code=True)
def _(mo):
    frequency = mo.ui.slider(1, 50, value=5, step=0.5, label="Frequency (Hz)")
    noise = mo.ui.slider(0.0, 1.0, value=0.0, step=0.05, label="Noise level")
    duration = mo.ui.slider(0.1, 2.0, value=1.0, step=0.1, label="Duration (s)")
    waveform = mo.ui.radio(["sine", "rectangular"], value="sine", label="Waveform")
    fill_ratio = mo.ui.slider(0.05, 0.95, value=0.5, step=0.05, label="Fill ratio")

    mo.vstack([
        mo.md("## Signal controls"),
        waveform, fill_ratio, frequency, noise, duration,
    ])
    return duration, fill_ratio, frequency, noise, waveform


@app.cell(hide_code=True)
def _(duration, fill_ratio, frequency, noise, np, waveform):
    sample_rate = 1000
    t = np.linspace(0, duration.value, int(sample_rate * duration.value), endpoint=False)

    if waveform.value == "sine":
        signal = np.sin(2 * np.pi * frequency.value * t)
    else:
        # phase within each period; high when phase < fill_ratio
        phase_in_period = (t * frequency.value) % 1.0
        signal = np.where(phase_in_period < fill_ratio.value, 1.0, -1.0)

    signal += noise.value * np.random.randn(len(t))
    return phase_in_period, sample_rate, signal, t


@app.cell(hide_code=True)
def _(plt, signal, t):
    fig1, ax1 = plt.subplots(figsize=(10, 3))
    ax1.plot(t, signal, linewidth=0.8)
    ax1.set_xlabel("Time (s)")
    ax1.set_ylabel("Amplitude")
    ax1.set_title("Time domain")
    ax1.grid(True, alpha=0.3)
    plt.tight_layout()
    fig1
    return ax1, fig1


@app.cell(hide_code=True)
def _(np, plt, sample_rate, signal):
    N = len(signal)
    # one-sided spectrum — negative frequencies carry no new information for real signals
    freqs = np.fft.rfftfreq(N, d=1.0 / sample_rate)
    magnitudes = np.abs(np.fft.rfft(signal)) * 2 / N

    fig2, ax2 = plt.subplots(figsize=(10, 3))
    ax2.plot(freqs, magnitudes, linewidth=0.8)
    ax2.set_xlabel("Frequency (Hz)")
    ax2.set_ylabel("|Magnitude|")
    ax2.set_title("Frequency domain (FFT)")
    ax2.set_xlim(0, sample_rate / 2)
    ax2.grid(True, alpha=0.3)
    plt.tight_layout()
    fig2
    return N, ax2, fig2, freqs, magnitudes


@app.cell(hide_code=True)
def _(mo, sample_rate):
    lp_cutoff = mo.ui.slider(1, sample_rate // 2 - 1, value=20, step=1, label="Cutoff (Hz)")
    lp_order = mo.ui.slider(1, 10, value=4, step=1, label="Filter order")
    lp_type = mo.ui.radio(["butter", "cheby1", "bessel"], value="butter", label="Filter type")
    lp_ripple = mo.ui.slider(0.1, 5.0, value=1.0, step=0.1, label="Chebyshev ripple (dB)")

    mo.vstack([
        mo.md("## Low-pass filter"),
        lp_type, lp_cutoff, lp_order, lp_ripple,
        mo.md("_Ripple only applies to Chebyshev type 1_"),
    ])
    return lp_cutoff, lp_order, lp_ripple, lp_type


@app.cell(hide_code=True)
def _(lp_cutoff, lp_order, lp_ripple, lp_type, np, plt, sample_rate, sp_signal):
    nyq = sample_rate / 2.0
    wn = lp_cutoff.value / nyq

    if lp_type.value == "butter":
        sos = sp_signal.butter(lp_order.value, wn, btype="low", output="sos")
    elif lp_type.value == "cheby1":
        sos = sp_signal.cheby1(lp_order.value, lp_ripple.value, wn, btype="low", output="sos")
    else:
        sos = sp_signal.bessel(lp_order.value, wn, btype="low", output="sos")

    # frequency response on the same frequency axis as our FFT
    w, h = sp_signal.sosfreqz(sos, worN=2048, fs=sample_rate)

    fig3, ax3 = plt.subplots(figsize=(10, 3))
    ax3.plot(w, 20 * np.log10(np.abs(h) + 1e-12), linewidth=0.8)
    ax3.axvline(lp_cutoff.value, color="red", linestyle="--", linewidth=0.8, label=f"cutoff {lp_cutoff.value} Hz")
    ax3.set_xlabel("Frequency (Hz)")
    ax3.set_ylabel("Magnitude (dB)")
    ax3.set_title("Filter frequency response")
    ax3.set_xlim(0, sample_rate / 2)
    ax3.set_ylim(-80, 5)
    ax3.legend()
    ax3.grid(True, alpha=0.3)
    plt.tight_layout()
    fig3
    return ax3, fig3, h, sos, w, wn, nyq


@app.cell(hide_code=True)
def _(N, freqs, magnitudes, np, plt, sample_rate, sos, sp_signal):
    # evaluate filter response at the exact FFT bin frequencies
    _, h_at_bins = sp_signal.sosfreqz(sos, worN=N // 2 + 1, fs=sample_rate)
    filtered_magnitudes = magnitudes * np.abs(h_at_bins)

    fig4, ax4 = plt.subplots(figsize=(10, 3))
    ax4.plot(freqs, magnitudes, linewidth=0.8, alpha=0.4, label="Original")
    ax4.plot(freqs, filtered_magnitudes, linewidth=0.8, label="After LPF")
    ax4.set_xlabel("Frequency (Hz)")
    ax4.set_ylabel("|Magnitude|")
    ax4.set_title("FFT — original vs filtered")
    ax4.set_xlim(0, sample_rate / 2)
    ax4.legend()
    ax4.grid(True, alpha=0.3)
    plt.tight_layout()
    fig4
    return ax4, fig4, filtered_magnitudes, h_at_bins


@app.cell(hide_code=True)
def _(plt, signal, sos, sp_signal, t):
    filtered_signal = sp_signal.sosfiltfilt(sos, signal)

    fig5, ax5 = plt.subplots(figsize=(10, 3))
    ax5.plot(t, signal, linewidth=0.8, alpha=0.4, label="Original")
    ax5.plot(t, filtered_signal, linewidth=0.8, label="Filtered")
    ax5.set_xlabel("Time (s)")
    ax5.set_ylabel("Amplitude")
    ax5.set_title("Time domain — filtered signal")
    ax5.legend()
    ax5.grid(True, alpha=0.3)
    plt.tight_layout()
    fig5
    return ax5, fig5, filtered_signal


if __name__ == "__main__":
    app.run()
