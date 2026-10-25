import argparse
import wave
from dataclasses import dataclass
from pathlib import Path

import numpy as np

# "1 us" is read as a 1 us sample period, so the rate is 1 MHz.
SAMPLE_RATE_HZ = 1_000_000
NOTE_BASE_LENGTH_S = 0.5
FULL_NOTE_LENGTH_S = 2.0
OUTPUT_DIR = Path(".")

FREQUENCY_HZ = {
    "c": 261.63,
    "d": 293.66,
    "e": 329.63,
    "f": 349.23,
    "g": 392.00,
}


@dataclass(frozen=True)
class Note:
    name: str
    # Fraction of a full note, so Fraction(1, 4) is 500 ms.
    length: float


SEQUENCE = [
    Note("c", 1 / 4),
    Note("d", 1 / 4),
    Note("e", 1 / 4),
    Note("c", 1 / 4),
    #
    Note("c", 1 / 4),
    Note("d", 1 / 4),
    Note("e", 1 / 4),
    Note("c", 1 / 4),
    #
    Note("e", 1 / 4),
    Note("f", 1 / 4),
    Note("g", 1 / 2),
    #
    Note("e", 1 / 4),
    Note("f", 1 / 4),
    Note("g", 1 / 2),
]


def make_note(name: str, length_s: float) -> np.ndarray:
    sample_count = round(SAMPLE_RATE_HZ * length_s)
    time_s = np.arange(sample_count) / SAMPLE_RATE_HZ
    return np.sin(2 * np.pi * FREQUENCY_HZ[name] * time_s)


def make_sequence(notes: list[Note]) -> np.ndarray:
    # Notes are concatenated back to back, not mixed, so each one keeps its own slot.
    return np.concatenate(
        [
            make_note(note.name, float(note.length) * FULL_NOTE_LENGTH_S)
            for note in notes
        ]
    )


def write_wav(path: Path, samples: np.ndarray) -> None:
    # 16-bit PCM is the most widely supported WAV format for playback.
    pcm = np.clip(samples, -1.0, 1.0) * np.iinfo(np.int16).max
    with wave.open(str(path), "wb") as wav_file:
        wav_file.setnchannels(1)
        wav_file.setsampwidth(2)
        wav_file.setframerate(SAMPLE_RATE_HZ)
        wav_file.writeframes(pcm.astype("<i2").tobytes())


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--generate-wav", action="store_true")
    args = parser.parse_args()

    if not args.generate_wav:
        return

    for name in FREQUENCY_HZ:
        write_wav(OUTPUT_DIR / f"note_{name}.wav", make_note(name, NOTE_BASE_LENGTH_S))
    write_wav(OUTPUT_DIR / "sequence.wav", make_sequence(SEQUENCE))


if __name__ == "__main__":
    main()
