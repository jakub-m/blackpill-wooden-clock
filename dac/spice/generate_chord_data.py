# The script uses the following conventions:
#
# a "note" is a single basic sound. for now, each "note" is a pure tone (pure sine wave at specific frequecy).
#
# a "chord" is combination of one or more notes. Just an overlap of those notes.
#
# there is a single sample rate that is 1 us for now. this is sampling of all
# the chords and notes.
#
# for now assme the notes to be:
# C 261.63 Hz
# D 293.66 Hz
# E 329.63 Hz
# F 349.23 Hz
# G 392.00 Hz
#
# a "chord" will be a totality of all the notes played at the same time. that
# is , if C and D is played at the same time, there is a chord CD that combines
# both notes.
#
# a single "note" is a chord, but not every chord is a single note.
#
# "note base length" is a base length of the single note. here each sound (each note) has a base length of 500ms.
#
# a "sampling" or "samples" means taking the notes or chords, and producing samples at "sample rate".
#
# the samples nominally are between -1 and 1.
#
# give me a script that produces those samples.
# it will produce the wav files, like "note_c.wav", "note_d.wav"
#
#
# Assume this sequence of chords (notes)
# each note takes 500ms
# I want to play those notes one after another.
# combine the notes into single wave.
#
# Assume full note length is 2000ms . 1/2 is 1000ms, 1/4 is 500ms
# For each chord and note specify its length. the sequence should now be:
#
# Use this notation to tell which notes are played at which moment and at which length:
# SEQUENCE =  [
# Note(C, 1/4), Note(C, 1/4) Note(D, 1/4), Note(E, 1/4)
# Note(C, 1/4), Note(C, 1/4) Note(D, 1/4), Note(E, 1/4)
# Note(E, 1/4), Note(F, 1/4) Note(G, 1/2)
# Note(E, 1/4), Note(F, 1/4) Note(G, 1/2)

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
    for name in FREQUENCY_HZ:
        write_wav(OUTPUT_DIR / f"note_{name}.wav", make_note(name, NOTE_BASE_LENGTH_S))
    write_wav(OUTPUT_DIR / "sequence.wav", make_sequence(SEQUENCE))


if __name__ == "__main__":
    main()
