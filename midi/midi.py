#!/usr/bin/env python3
import sys
import argparse
import logging
from collections import defaultdict
import mido

log = logging.getLogger(__name__)

GENERAL_MIDI_PROGRAMS = {
    0: "Acoustic Grand Piano",
    1: "Bright Acoustic Piano",
    2: "Electric Grand Piano",
    3: "Honky-tonk Piano",
    4: "Electric Piano 1",
    5: "Electric Piano 2",
    6: "Harpsichord",
    7: "Clavi",
    8: "Celesta",
    9: "Glockenspiel",
    10: "Music Box",
    11: "Vibraphone",
    12: "Marimba",
    13: "Xylophone",
    14: "Tubular Bells",
    15: "Dulcimer",
    16: "Drawbar Organ",
    17: "Percussive Organ",
    18: "Rock Organ",
    19: "Church Organ",
    20: "Reed Organ",
    21: "Accordion",
    22: "Harmonica",
    23: "Tango Accordion",
    24: "Acoustic Guitar (nylon)",
    25: "Acoustic Guitar (steel)",
    26: "Electric Guitar (jazz)",
    27: "Electric Guitar (clean)",
    28: "Electric Guitar (muted)",
    29: "Overdriven Guitar",
    30: "Distortion Guitar",
    31: "Guitar harmonics",
    32: "Acoustic Bass",
    33: "Electric Bass (finger)",
    34: "Electric Bass (pick)",
    35: "Fretless Bass",
    36: "Slap Bass 1",
    37: "Slap Bass 2",
    38: "Synth Bass 1",
    39: "Synth Bass 2",
    40: "Violin",
    41: "Viola",
    42: "Cello",
    43: "Contrabass",
    44: "Tremolo Strings",
    45: "Pizzicato Strings",
    46: "Orchestral Harp",
    47: "Timpani",
    48: "String Ensemble 1",
    49: "String Ensemble 2",
    50: "SynthStrings 1",
    51: "SynthStrings 2",
    52: "Choir Aahs",
    53: "Voice Oohs",
    54: "Synth Voice",
    55: "Orchestra Hit",
    56: "Trumpet",
    57: "Trombone",
    58: "Tuba",
    59: "Muted Trumpet",
    60: "French Horn",
    61: "Brass Section",
    62: "SynthBrass 1",
    63: "SynthBrass 2",
    64: "Soprano Sax",
    65: "Alto Sax",
    66: "Tenor Sax",
    67: "Baritone Sax",
    68: "Oboe",
    69: "English Horn",
    70: "Bassoon",
    71: "Clarinet",
    72: "Piccolo",
    73: "Flute",
    74: "Recorder",
    75: "Pan Flute",
    76: "Blown Bottle",
    77: "Shakuhachi",
    78: "Whistle",
    79: "Ocarina",
    80: "Lead 1 (square)",
    81: "Lead 2 (sawtooth)",
    82: "Lead 3 (calliope)",
    83: "Lead 4 (chiff)",
    84: "Lead 5 (charang)",
    85: "Lead 6 (voice)",
    86: "Lead 7 (fifths)",
    87: "Lead 8 (bass+lead)",
    88: "Pad 1 (new age)",
    89: "Pad 2 (warm)",
    90: "Pad 3 (polysynth)",
    91: "Pad 4 (choir)",
    92: "Pad 5 (bowed)",
    93: "Pad 6 (metallic)",
    94: "Pad 7 (halo)",
    95: "Pad 8 (sweep)",
    96: "FX 1 (rain)",
    97: "FX 2 (soundtrack)",
    98: "FX 3 (crystal)",
    99: "FX 4 (atmosphere)",
    100: "FX 5 (brightness)",
    101: "FX 6 (goblins)",
    102: "FX 7 (echoes)",
    103: "FX 8 (sci-fi)",
    104: "Sitar",
    105: "Banjo",
    106: "Shamisen",
    107: "Koto",
    108: "Kalimba",
    109: "Bag pipe",
    110: "Fiddle",
    111: "Shanai",
    112: "Tinkle Bell",
    113: "Agogo",
    114: "Steel Drums",
    115: "Woodblock",
    116: "Taiko Drum",
    117: "Melodic Tom",
    118: "Synth Drum",
    119: "Reverse Cymbal",
    120: "Guitar Fret Noise",
    121: "Breath Noise",
    122: "Seashore",
    123: "Bird Tweet",
    124: "Telephone Ring",
    125: "Helicopter",
    126: "Applause",
    127: "Gunshot",
}

NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]


def note_name(n):
    return f"{NOTE_NAMES[n % 12]}{n // 12 - 1}"


def collect_stats(mid):
    stats = defaultdict(
        lambda: {
            "notes": [],
            "velocities": [],
            "programs": set(),
            "controls": defaultdict(set),
            "pitch_bends": [],
            "tracks": set(),
            "aftertouch": False,
        }
    )

    for track_idx, track in enumerate(mid.tracks):
        track_name = track.name.strip() if track.name else f"Track {track_idx}"
        for msg in track:
            if not hasattr(msg, "channel"):
                continue
            ch = msg.channel
            s = stats[ch]
            s["tracks"].add(track_name)

            if msg.type == "note_on" and msg.velocity > 0:
                s["notes"].append(msg.note)
                s["velocities"].append(msg.velocity)
            elif msg.type == "program_change":
                s["programs"].add(msg.program)
            elif msg.type == "control_change":
                s["controls"][msg.control].add(msg.value)
            elif msg.type == "pitchwheel":
                s["pitch_bends"].append(msg.pitch)
            elif msg.type in ("aftertouch", "polytouch"):
                s["aftertouch"] = True

    return stats


def cmd_info(args):
    mid = mido.MidiFile(args.file)

    print(f"File:        {args.file}")
    print(
        f"Type:        {mid.type}  (0=single track, 1=multi-track sync, 2=multi-track async)"
    )
    print(f"Tracks:      {len(mid.tracks)}")
    print(f"Ticks/beat:  {mid.ticks_per_beat}")

    tempos = []
    for track in mid.tracks:
        for msg in track:
            if msg.type == "set_tempo":
                tempos.append(msg.tempo)
    if tempos:
        bpms = [round(mido.tempo2bpm(t), 1) for t in tempos]
        if len(set(bpms)) == 1:
            print(f"Tempo:       {bpms[0]} BPM")
        else:
            print(f"Tempo:       {bpms[0]} BPM (changes: {bpms})")

    print(f"Duration:    {mid.length:.2f}s")

    stats = collect_stats(mid)
    print(f"\nChannels:    {len(stats)}\n")

    for ch in sorted(stats):
        s = stats[ch]
        label = "DRUMS" if ch == 9 else f"Channel {ch}"
        print(f"--- {label} ---")

        if s["tracks"]:
            print(f"  Tracks:      {', '.join(sorted(s['tracks']))}")

        if s["programs"] and ch != 9:
            names = [
                f"{p} ({GENERAL_MIDI_PROGRAMS.get(p, 'Unknown')})"
                for p in sorted(s["programs"])
            ]
            print(f"  Instrument:  {', '.join(names)}")

        if s["notes"]:
            print(
                f"  Notes:       {len(s['notes'])}  range {note_name(min(s['notes']))}–{note_name(max(s['notes']))}"
            )
            avg_vel = sum(s["velocities"]) / len(s["velocities"])
            print(
                f"  Velocity:    min={min(s['velocities'])}  max={max(s['velocities'])}  avg={avg_vel:.0f}"
            )

        if s["controls"]:
            cc_summary = []
            for cc in sorted(s["controls"]):
                vals = s["controls"][cc]
                cc_summary.append(f"CC{cc}({min(vals)}–{max(vals)})")
            print(f"  Controllers: {', '.join(cc_summary)}")

        if s["pitch_bends"]:
            print(
                f"  Pitch bend:  min={min(s['pitch_bends'])}  max={max(s['pitch_bends'])}"
            )

        if s["aftertouch"]:
            print(f"  Aftertouch:  yes")

        print()


def collect_note_events(mid, channel):
    """Return list of (start_sec, end_sec, note, velocity) for the given channel.

    mid.play() sleeps in real-time, so we manually walk tracks and convert
    ticks to seconds by tracking tempo changes ourselves.
    """
    # merge all tracks into a single flat event list with absolute tick times,
    # then sort by tick so tempo changes are applied in the right order
    DEFAULT_TEMPO = 500000  # 120 BPM

    events = []  # (abs_tick, msg, track_idx)
    for track_idx, track in enumerate(mid.tracks):
        abs_tick = 0
        for msg in track:
            abs_tick += msg.time
            events.append((abs_tick, track_idx, msg))
    events.sort(key=lambda e: e[0])

    log.debug("%d events across %d tracks", len(events), len(mid.tracks))

    tempo = DEFAULT_TEMPO
    prev_tick = 0
    elapsed = 0.0
    active = {}  # note -> (start_sec, velocity)
    segments = []

    for abs_tick, track_idx, msg in events:
        tick_delta = abs_tick - prev_tick
        elapsed += mido.tick2second(tick_delta, mid.ticks_per_beat, tempo)
        prev_tick = abs_tick

        if msg.type == "set_tempo":
            tempo = msg.tempo
            log.debug("t=%.3fs  tempo -> %.1f BPM", elapsed, mido.tempo2bpm(tempo))
            continue

        if not hasattr(msg, "channel") or msg.channel != channel:
            continue

        if msg.type == "note_on" and msg.velocity > 0:
            active[msg.note] = (elapsed, msg.velocity)
            log.debug(
                "t=%.3fs  note_on  %s vel=%d",
                elapsed,
                note_name(msg.note),
                msg.velocity,
            )
        elif msg.type == "note_off" or (msg.type == "note_on" and msg.velocity == 0):
            if msg.note in active:
                start, vel = active.pop(msg.note)
                segments.append((start, elapsed, msg.note, vel))
                log.debug(
                    "t=%.3fs  note_off %s dur=%.3fs",
                    elapsed,
                    note_name(msg.note),
                    elapsed - start,
                )

    for note, (start, vel) in active.items():
        segments.append((start, elapsed, note, vel))
        log.debug(
            "note %s still active at end, closing at t=%.3fs", note_name(note), elapsed
        )

    log.debug("%d note segments collected", len(segments))

    return segments


def cmd_plot(args):
    mid = mido.MidiFile(args.file)
    ch = args.channel

    log.debug("loading %s", args.file)
    log.debug("collecting events for channel %d", ch)
    segments = collect_note_events(mid, ch)
    if not segments:
        print(f"No notes found on channel {ch}.")
        sys.exit(1)

    notes_present = sorted({s[2] for s in segments})
    total_duration = max(s[1] for s in segments)

    # one row per step; cap rows so output fits a terminal reasonably
    step = args.step
    num_steps = int(total_duration / step) + 1

    # header: note names as columns
    col_w = 4  # characters per note column
    time_w = 7
    header_names = [note_name(n).ljust(col_w) for n in notes_present]
    print(" " * time_w + "".join(header_names))
    print(" " * time_w + "-" * (col_w * len(notes_present)))

    for i in range(num_steps):
        t = i * step
        t_end = t + step

        # which notes overlap this time slice
        active = {seg[2] for seg in segments if seg[0] < t_end and seg[1] > t}

        row = ""
        for n in notes_present:
            row += ("*" if n in active else ".").ljust(col_w)

        # skip silent rows to avoid flooding the output with blank lines
        if active or i == 0:
            print(f"{t:6.2f}s {row}")


def note_freq(n):
    # equal temperament: A4 (MIDI 69) = 440 Hz
    return 440.0 * (2 ** ((n - 69) / 12))


def cmd_freq(args):
    mid = mido.MidiFile(args.file)
    ch = args.channel

    segments = collect_note_events(mid, ch)
    if not segments:
        print(f"No notes found on channel {ch}.")
        sys.exit(1)

    counts = defaultdict(int)
    for _, _, note, _ in segments:
        counts[note] += 1

    print(f"{'Note':<6} {'Freq (Hz)':>10} {'Count':>6}")
    print("-" * 26)
    for note in sorted(counts):
        print(f"{note_name(note):<6} {note_freq(note):>10.3f} {counts[note]:>6}")


def cmd_json(args):
    import json

    mid = mido.MidiFile(args.file)
    ch = args.channel
    step = args.step

    segments = collect_note_events(mid, ch)
    if not segments:
        print(json.dumps({}))
        sys.exit(1)

    notes_present = sorted({s[2] for s in segments})
    total_duration = max(s[1] for s in segments)
    num_steps = int(total_duration / step) + 1

    tones = {note_name(n): {"freq": round(note_freq(n), 4)} for n in notes_present}

    samples = []
    for i in range(num_steps):
        t = i * step
        t_end = t + step
        active = [note_name(s[2]) for s in segments if s[0] < t_end and s[1] > t]
        # preserve pitch order within each sample
        active = sorted(set(active), key=lambda name: next(n for n in notes_present if note_name(n) == name))
        samples.append(active)

    stats = collect_stats(mid)
    ch_stats = stats.get(ch, {})

    tempos = []
    for track in mid.tracks:
        for msg in track:
            if msg.type == "set_tempo":
                tempos.append(round(mido.tempo2bpm(msg.tempo), 1))

    velocities = [s[3] for s in segments]
    programs = sorted(ch_stats.get("programs", set()))

    meta = {
        "channel": ch,
        "step": step,
        "duration_seconds": round(total_duration, 3),
        "tracks": sorted(ch_stats.get("tracks", set())),
        "instrument": [GENERAL_MIDI_PROGRAMS.get(p, "Unknown") for p in programs] if ch != 9 else ["Drums"],
        "tempo_bpm": tempos[0] if len(set(tempos)) == 1 else tempos,
    }

    out = {
        "meta": meta,
        "tones": tones,
        "samples": samples,
    }
    print(json.dumps(out, indent=2))


def main():
    parser = argparse.ArgumentParser(description="MIDI file inspector")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_info = sub.add_parser("info", help="Print channel and file metadata")
    p_info.add_argument("-f", "--file", help="MIDI file")

    p_plot = sub.add_parser("plot", help="ASCII piano-roll of a single channel")
    p_plot.add_argument(
        "-c",
        "--channel",
        type=int,
        required=True,
        help="Channel number (0-based, drums=9)",
    )
    p_plot.add_argument("-f", "--file", help="MIDI file")
    p_plot.add_argument(
        "--step",
        type=float,
        default=0.1,
        metavar="SEC",
        help="Time resolution per row in seconds (default: 0.1)",
    )

    p_freq = sub.add_parser(
        "freq", help="List notes and their frequencies for a channel"
    )
    p_freq.add_argument(
        "-c",
        "--channel",
        type=int,
        required=True,
        help="Channel number (0-based, drums=9)",
    )
    p_freq.add_argument("-f", "--file", help="MIDI file")

    p_json = sub.add_parser("json", help="Output channel data as JSON")
    p_json.add_argument("-c", "--channel", type=int, required=True, help="Channel number (0-based, drums=9)")
    p_json.add_argument("-f", "--file", required=True, help="MIDI file")
    p_json.add_argument("--step", type=float, default=0.1, metavar="SEC",
                        help="Sample step in seconds (default: 0.1)")

    parser.add_argument(
        "-v", "--verbose", action="store_true", help="Enable debug logging to stderr"
    )

    args = parser.parse_args()

    logging.basicConfig(
        level=logging.DEBUG if args.verbose else logging.INFO,
        format="%(levelname)s %(message)s",
        stream=sys.stderr,
    )

    if args.cmd == "info":
        cmd_info(args)
    elif args.cmd == "plot":
        cmd_plot(args)
    elif args.cmd == "freq":
        cmd_freq(args)
    elif args.cmd == "json":
        cmd_json(args)


if __name__ == "__main__":
    main()
