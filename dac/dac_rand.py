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
    f1_input = mo.ui.text(value="440", label="Signal frequency f1 (Hz)")
    f2_input = mo.ui.text(value="44100", label="Sample frequency f2 (Hz)")
    mo.vstack([f1_input, f2_input])


@app.cell
def __(f1_input, f2_input, np, plt):
    f1 = float(f1_input.value)
    f2 = float(f2_input.value)

    t_end = 1 / f1

    t_cont = np.linspace(0, t_end, 10000)
    y_cont = np.sin(2 * np.pi * f1 * t_cont)

    # sample points — only keep samples within the window
    t_samples = np.arange(0, t_end, 1 / f2)
    y_samples = np.sin(2 * np.pi * f1 * t_samples)

    fig, ax = plt.subplots(figsize=(10, 4))
    ax.plot(t_cont * 1000, y_cont, label=f"sine {f1} Hz", linewidth=1.5)
    ax.stem(
        t_samples * 1000,
        y_samples,
        linefmt="C1-",
        markerfmt=" ",
        basefmt=" ",
        label=f"samples @ {f2} Hz ({len(t_samples)} pts)",
    )
    ax.set_xlabel("Time (ms)")
    ax.set_ylabel("Amplitude")
    ax.set_title(f"f1={f1} Hz  |  f2={f2} Hz  |  ratio={f2/f1:.1f}×")
    ax.legend()
    ax.grid(True, alpha=0.3)
    plt.tight_layout()
    return fig, y_samples


@app.cell
def __(fig, y_samples):
    fig


@app.cell
def __(f1_input, f2_input, np, plt, y_samples):
    # p = (y+1)/2 maps [-1,1] → [0,1], giving E[coin] = y
    p_plus = (y_samples + 1) / 2
    coins = np.where(np.random.uniform(size=len(y_samples)) < p_plus, 1, -1)

    f1_c = float(f1_input.value)
    f2_c = float(f2_input.value)
    t_end_c = 1 / f1_c
    t_samples_c = np.arange(0, t_end_c, 1 / f2_c)

    fig2, ax2 = plt.subplots(figsize=(10, 4))
    ax2.stem(
        t_samples_c * 1000,
        coins,
        linefmt="C2-",
        markerfmt=" ",
        basefmt="k-",
    )
    ax2.set_xlabel("Time (ms)")
    ax2.set_ylabel("Value (+1 / -1)")
    ax2.set_title("Stochastic bitstream")
    ax2.legend()
    ax2.grid(True, alpha=0.3)
    plt.tight_layout()
    return coins, fig2, t_samples_c


@app.cell
def __(fig2, mo):
    fig2
    fc_input = mo.ui.text(value="1000", label="Butterworth cutoff frequency (Hz)")
    fc_input


@app.cell
def __(coins, f2_input, fc_input, np, plt, signal, t_samples_c):
    f2_b = float(f2_input.value)
    fc = float(fc_input.value)

    # nyquist-normalised cutoff for scipy; fc must be < f2/2
    fc_norm = min(fc, f2_b / 2 * 0.9999) / (f2_b / 2)
    b, a = signal.butter(1, fc_norm, btype="low")
    filtered = signal.lfilter(b, a, coins)

    # FFT of bitstream before filter
    n = len(coins)
    freqs = np.fft.rfftfreq(n, d=1 / f2_b)
    fft_coins = np.abs(np.fft.rfft(coins)) / n
    fft_filtered = np.abs(np.fft.rfft(filtered)) / n

    fig3, (ax_pre, ax_time, ax_post) = plt.subplots(3, 1, figsize=(10, 10))

    ax_pre.semilogy(freqs, fft_coins, linewidth=0.8)
    ax_pre.set_xlabel("Frequency (Hz)")
    ax_pre.set_ylabel("Magnitude")
    ax_pre.set_title("FFT — bitstream (before filter)")
    ax_pre.grid(True, alpha=0.3)

    ax_time.plot(t_samples_c * 1000, filtered, linewidth=1.0, color="C2")
    ax_time.set_xlabel("Time (ms)")
    ax_time.set_ylabel("Amplitude")
    ax_time.set_title(f"Filtered signal (fc={fc} Hz)")
    ax_time.grid(True, alpha=0.3)

    ax_post.semilogy(freqs, fft_filtered, linewidth=0.8, color="C1")
    ax_post.axvline(fc, color="C3", linestyle="--", label=f"cutoff {fc} Hz")
    ax_post.set_xlabel("Frequency (Hz)")
    ax_post.set_ylabel("Magnitude")
    ax_post.set_title(f"FFT — after Butterworth order-1 (fc={fc} Hz)")
    ax_post.legend()
    ax_post.grid(True, alpha=0.3)

    plt.tight_layout()
    fig3


if __name__ == "__main__":
    app.run()
