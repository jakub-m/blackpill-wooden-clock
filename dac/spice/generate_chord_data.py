import argparse
import wave
from dataclasses import dataclass
from pathlib import Path

import numpy as np

SINGLE_SAMPLE_SIZE_US = 5
SAMPLE_RATE_HZ = 1_000_000 // SINGLE_SAMPLE_SIZE_US
FULL_NOTE_LENGTH_MS = 2000
OUTPUT_DIR = Path(".")

FREQ_C = 261.63
FREQ_D = 293.66
FREQ_E = 329.63
FREQ_F = 349.23
FREQ_G = 392.00


# A set of samples, that can form a note. a note can repeat those samples.
@dataclass(frozen=True)
class Sound:
    name: str
    frequency_hz: float


@dataclass(frozen=True)
class Note:
    sound: Sound
    # Fraction of a full note, so 1 / 4 is 500 ms. None means one cycle of the frequency.
    # The samples from the Sound are repeated.
    length: float


SOUND_C = Sound("c", FREQ_C)
SOUND_D = Sound("d", FREQ_D)
SOUND_E = Sound("e", FREQ_E)
SOUND_F = Sound("f", FREQ_F)
SOUND_G = Sound("g", FREQ_G)


def unique_sounds() -> list[Sound]:
    sounds: list[Sound] = []
    for note in SEQUENCE:
        if note.sound not in sounds:
            sounds.append(note.sound)
    return sorted(sounds, key=lambda sound: sound.name)


SEQUENCE = [
    Note(SOUND_C, 1 / 4),
    Note(SOUND_D, 1 / 4),
    Note(SOUND_E, 1 / 4),
    Note(SOUND_C, 1 / 4),
    Note(SOUND_C, 1 / 4),
    Note(SOUND_D, 1 / 4),
    Note(SOUND_E, 1 / 4),
    Note(SOUND_C, 1 / 4),
    Note(SOUND_E, 1 / 4),
    Note(SOUND_F, 1 / 4),
    Note(SOUND_G, 1 / 2),
    Note(SOUND_E, 1 / 4),
    Note(SOUND_F, 1 / 4),
    Note(SOUND_G, 1 / 2),
]


def note_duration_s(note: Note) -> float:
    return note.length * FULL_NOTE_LENGTH_MS / 1000


def make_note(frequency_hz: float, length_s: float) -> np.ndarray:
    sample_count = round(SAMPLE_RATE_HZ * length_s)
    time_s = np.arange(sample_count) / SAMPLE_RATE_HZ
    return np.sin(2 * np.pi * frequency_hz * time_s)


def make_sequence(notes: list[Note]) -> np.ndarray:
    # Notes are concatenated back to back, not mixed, so each one keeps its own slot.
    return np.concatenate(
        [make_note(note.sound.frequency_hz, note_duration_s(note)) for note in notes]
    )


def write_wav(path: Path, samples: np.ndarray) -> None:
    # 16-bit PCM is the most widely supported WAV format for playback.
    pcm = np.clip(samples, -1.0, 1.0) * np.iinfo(np.int16).max
    with wave.open(str(path), "wb") as wav_file:
        wav_file.setnchannels(1)
        wav_file.setsampwidth(2)
        wav_file.setframerate(SAMPLE_RATE_HZ)
        wav_file.writeframes(pcm.astype("<i2").tobytes())


def to_duty(samples: np.ndarray, min_duty: int, max_duty: int) -> np.ndarray:
    # Samples are in [-1, 1]. The PWM duty cycle is an integer, so rounding is needed.
    scaled = (samples + 1) / 2 * (max_duty - min_duty) + min_duty
    return np.round(scaled).astype(int)


def format_rust_values(values: np.ndarray) -> str:
    # Wrapped rows keep the generated file reviewable instead of one huge line.
    values_per_row = 16
    rows = [
        "    "
        + ", ".join(str(value) for value in values[start : start + values_per_row])
        + ","
        for start in range(0, len(values), values_per_row)
    ]
    return "\n".join(rows)


def rust_len_name(length: float | None) -> str:
    if length == 1 / 4:
        return "LEN_4"
    if length == 1 / 2:
        return "LEN_2"
    if length == 1:
        return "LEN_1"
    raise ValueError(f"no Rust length constant for {length}")


def make_rust_tables(min_duty: int, max_duty: int) -> str:
    sounds = unique_sounds()
    lines = []
    for sound in sounds:
        # One period is enough, because a note repeats the samples of its sound.
        duty = to_duty(
            make_note(sound.frequency_hz, 1 / sound.frequency_hz), min_duty, max_duty
        )
        lines.append(
            f"pub const NOTE_SAMPLES_{sound.name.upper()}: [u16; {len(duty)}] = [\n"
            f"{format_rust_values(duty)}\n"
            "];"
        )

    lines.append(
        f"pub const NOTES: [&[u16]; {len(sounds)}] = [\n"
        + "\n".join(
            f"    &NOTE_SAMPLES_{sound.name.upper()}, // NOTE_{sound.name.upper()}"
            for sound in sounds
        )
        + "\n];"
    )
    const_lines = [
        f"pub const NOTE_{sound.name.upper()}: usize = {index};"
        for index, sound in enumerate(sounds)
    ]
    const_lines += [
        f"pub const MIN_DUTY: u16 = {min_duty};",
        f"pub const MAX_DUTY: u16 = {max_duty};",
        f"pub const SINGLE_SAMPLE_SIZE_US: u32 = {SINGLE_SAMPLE_SIZE_US};",
        f"pub const FULL_NOTE_LENGTH_MS: u32 = {FULL_NOTE_LENGTH_MS};",
        "pub const LEN_4: usize = 1;",
        "pub const LEN_2: usize = 2;",
        "pub const LEN_1: usize = 4;",
    ]
    lines.append("\n".join(const_lines))

    sequence_rows = [
        f"    (NOTE_{note.sound.name.upper()}, {rust_len_name(note.length)}),"
        for note in SEQUENCE
    ]
    lines.append(
        f"pub const SEQUENCE: [(usize, usize); {len(SEQUENCE)}] = [\n"
        + "\n".join(sequence_rows)
        + "\n];"
    )
    return "\n\n".join(lines) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--generate-wav", action="store_true")
    parser.add_argument(
        "--generate-rust",
        nargs="?",
        const="data.rs",
        metavar="FILE",
        help="write the Rust tables to FILE (default: data.rs)",
    )
    parser.add_argument("--min-duty", type=int, default=0)
    parser.add_argument("--max-duty", type=int, default=360)
    args = parser.parse_args()

    if args.generate_wav:
        write_wav(OUTPUT_DIR / "sequence.wav", make_sequence(SEQUENCE))

    if args.generate_rust is not None:
        Path(args.generate_rust).write_text(
            make_rust_tables(args.min_duty, args.max_duty)
        )


if __name__ == "__main__":
    main()
