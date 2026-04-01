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
    n_cycles_input = mo.ui.text(value="1", label="Cycles (N)")
    mo.vstack([f1_input, f2_input, n_cycles_input])


@app.cell
def __(f1_input, f2_input, n_cycles_input, np, plt):
    f1 = float(f1_input.value)
    f2 = float(f2_input.value)
    n_cycles = int(n_cycles_input.value)

    t_end = n_cycles / f1

    t_cont = np.linspace(0, t_end, 10000 * n_cycles)
    y_cont = np.sin(2 * np.pi * f1 * t_cont)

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
    ax.set_title(f"Input sine  |  f1={f1} Hz  |  f2={f2} Hz  |  {n_cycles} cycle(s)")
    ax.legend()
    ax.grid(True, alpha=0.3)
    plt.tight_layout()
    return f1, f2, fig, t_end, t_samples, y_samples


@app.cell
def __(fig):
    fig


@app.cell
def __(np, plt, t_samples, y_samples):
    # first-order sigma-delta: integrator accumulates error between input and
    # quantised output, driving the output to track the input over time
    integrator = 0.0
    bitstream = np.empty(len(y_samples), dtype=np.float64)
    for i, sample in enumerate(y_samples):
        bit = 1.0 if integrator >= 0 else -1.0
        integrator += sample - bit
        bitstream[i] = bit

    fig2, ax2 = plt.subplots(figsize=(10, 4))
    ax2.stem(
        t_samples * 1000,
        bitstream,
        linefmt="C2-",
        markerfmt=" ",
        basefmt="k-",
    )
    ax2.set_xlabel("Time (ms)")
    ax2.set_ylabel("Value (+1 / -1)")
    ax2.set_title("Sigma-delta bitstream")
    ax2.grid(True, alpha=0.3)
    plt.tight_layout()
    return bitstream, fig2


@app.cell
def __(fig2):
    fig2


@app.cell
def __(bitstream, f2, np, plt):
    n = len(bitstream)
    freqs = np.fft.rfftfreq(n, d=1 / f2)
    fft_bits = np.abs(np.fft.rfft(bitstream)) / n

    fig3, ax3 = plt.subplots(figsize=(10, 4))
    ax3.semilogy(freqs, fft_bits, linewidth=0.8, color="C2")
    ax3.set_xlabel("Frequency (Hz)")
    ax3.set_ylabel("Magnitude")
    ax3.set_title("FFT — sigma-delta bitstream")
    ax3.grid(True, alpha=0.3)
    plt.tight_layout()
    return fig3, freqs, fft_bits, n


@app.cell
def __(fig3):
    fig3


@app.cell
def __(mo):
    fc_input = mo.ui.text(value="1000", label="Butterworth cutoff frequency (Hz)")
    order_input = mo.ui.text(value="1", label="Filter order")
    mo.vstack([fc_input, order_input])


@app.cell
def __(bitstream, f2, fc_input, freqs, n, np, order_input, plt, signal, t_samples):
    fc = float(fc_input.value)
    order = int(order_input.value)

    # nyquist-normalised cutoff; fc must be < f2/2
    fc_norm = min(fc, f2 / 2 * 0.9999) / (f2 / 2)
    b, a = signal.butter(order, fc_norm, btype="low")
    filtered = signal.lfilter(b, a, bitstream)

    fft_filtered = np.abs(np.fft.rfft(filtered)) / n

    fig4, axes = plt.subplots(2, 1, figsize=(10, 8))

    axes[0].semilogy(freqs, fft_filtered, linewidth=0.8, color="C1")
    axes[0].axvline(fc, color="C3", linestyle="--", label=f"cutoff {fc} Hz")
    axes[0].set_xlabel("Frequency (Hz)")
    axes[0].set_ylabel("Magnitude")
    axes[0].set_title(f"FFT — after Butterworth order-{order} (fc={fc} Hz)")
    axes[0].legend()
    axes[0].grid(True, alpha=0.3)

    axes[1].plot(t_samples * 1000, filtered, linewidth=1.0, color="C2")
    axes[1].set_xlabel("Time (ms)")
    axes[1].set_ylabel("Amplitude")
    axes[1].set_title(f"Filtered signal (fc={fc} Hz, order={order})")
    axes[1].grid(True, alpha=0.3)

    plt.tight_layout()
    return fig4


@app.cell
def __(fig4):
    fig4


if __name__ == "__main__":
    app.run()
