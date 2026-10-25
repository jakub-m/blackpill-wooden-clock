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

import wave
from dataclasses import dataclass
from pathlib import Path

import numpy as np

# "1 us" is read as a 1 us sample period, so the rate is 1 MHz.
SAMPLE_RATE_HZ = 1_000_000
NOTE_BASE_LENGTH_S = 0.5
OUTPUT_DIR = Path(".")


@dataclass(frozen=True)
class Note:
    name: str
    frequency_hz: float


NOTES = (
    Note(name="c", frequency_hz=261.63),
    Note(name="d", frequency_hz=293.66),
    Note(name="e", frequency_hz=329.63),
    Note(name="f", frequency_hz=349.23),
    Note(name="g", frequency_hz=392.00),
)


def make_note(note: Note) -> np.ndarray:
    sample_count = int(SAMPLE_RATE_HZ * NOTE_BASE_LENGTH_S)
    time_s = np.arange(sample_count) / SAMPLE_RATE_HZ
    return np.sin(2 * np.pi * note.frequency_hz * time_s)


def write_wav(path: Path, samples: np.ndarray) -> None:
    # 16-bit PCM is the most widely supported WAV format for playback.
    pcm = np.clip(samples, -1.0, 1.0) * np.iinfo(np.int16).max
    with wave.open(str(path), "wb") as wav_file:
        wav_file.setnchannels(1)
        wav_file.setsampwidth(2)
        wav_file.setframerate(SAMPLE_RATE_HZ)
        wav_file.writeframes(pcm.astype("<i2").tobytes())


def main() -> None:
    for note in NOTES:
        write_wav(OUTPUT_DIR / f"note_{note.name}.wav", make_note(note))


if __name__ == "__main__":
    main()
