# Snack Attack

Original AI-authored A-minor chip-funk for Bratdog, CC0-1.0; no borrowed melodies,
recordings or sample banks. High/low call-and-response, repeated notes and displaced
accents make the springy hook distinct from the previous games' arrangements.
Skipping bass and dry offbeat chords leave space for snack feedback. Bars 1–8
introduce, 9–16 reach into the upper register, 17–24 reduce to bass/drums with two
hook phrases per four bars, and 25–32 reprise with fills. Tempo 132 BPM, 4/4,
480 PPQ; 32 bars = 61440 ticks = ~58.1818 seconds. All pitched notes use A/C/E/G,
so every cue/backing pair avoids semitones and tritones across all sections.

`snack_attack.evil` is editable in MIDI Evil. **Regenerating with compose.py replaces
hand-edited project and patch sources.** Seven original synth patches live in `patches/`
(plus built-in `chiptune` drum-kit instruments for kick, snare, and hat): hard-sync
`skip_bass` (`pulse30` with waveshaper), single-slave hard-sync `spring_chip` lead,
detuned `pulse30`/`saw_soft` `crumb_chord`, `chiptune` `BD 8b` / `Snare 8b` / `HH-CL 8b`,
hard-sync `golden_bite`, `Ring2` (`Sine3` x `SquareTriangle`) `silver_bite` with drive,
crisp `Ring2` `paw_click`, and `Ring` `dog_down` wipeout. `render.json` records seed
base 9300 (index added), 32000 Hz, velocity 127, master gain 0.8 and 720-tick render
gates. `bank.json` has exact-key zones, no transposition or loop points; pitched zones
use 50 ms release and 0.35 s maximum note budget (longest composed gate is 360 ticks,
~0.341 s; rendered pitched notes last ~0.732 s), while percussion zones match each
pad's natural length (`0.08/0.05`, `0.07/0.11`, `0.04/0.05`). No sample is truncated
to fit the bank. Final bank size: `1,492,238` bytes (`ai_bratdog.sf2`, `< 4 MiB`),
`9,336` bytes (`ai_bratdog.mid`).

Existing identifiers/parts/actions remain intact: snacks share `romp` on programs
21/71; turn walks `paws` on 115; death walks `dirge` on 57; menu walks `jam` on 21.
All are Loop/Off. Preset 58 remains declared and loadable despite being unbound to
action; the new backing bass uses it. Every sample is original synthesis, including
this retained historical `tuba` identifier. No new runtime dependencies or routing
changes are needed.

## Rebuild and install

From games/snake, with the working-set sibling layout:

```sh
python3 music-source/compose.py
python3 music-source/build.py /tmp/snake-verified-a
python3 music-source/build.py /tmp/snake-verified-b
cmp /tmp/snake-verified-a/ai_bratdog.mid /tmp/snake-verified-b/ai_bratdog.mid
cmp /tmp/snake-verified-a/ai_bratdog.sf2 /tmp/snake-verified-b/ai_bratdog.sf2
cp /tmp/snake-verified-a/ai_bratdog.mid assets/ai/music/ai_bratdog.mid
cp /tmp/snake-verified-a/ai_bratdog.sf2 assets/soundfonts/ai_bratdog.sf2
cargo run --manifest-path ../../insiculous_2d/Cargo.toml -p editor --example remap_soundfont -- \
  assets ai/music/ai_bratdog.mid soundfonts/ai_bratdog.sf2 \
  'Original AI composition and MIDI Evil synthesis for Be Insiculous, 2026' CC0-1.0
```

Retain the existing `.mid.ron` during export. The remapper uses SongDocument
apply/save, validates exact-key coverage and native Conductor load (including all
declared instruments), preserves actions and writes provenance/fingerprint. Never
serialize or edit the map/fingerprint yourself. Remove the former bank only after
this closure verifies. `build.py` and `scripts/prepare_soundfont.sh` are thin wrappers
around shared `../../insiculous_2d/scripts/build_music.py`; default output is ignored
`music-source/rendered/`. Sources and WAVs are not runtime assets. Failure leaves
staging incomplete; install only after success. No source tool is needed at runtime.

Tools: Python 3.12.3, Rust 1.94.0, x86_64 Linux, Cargo.lock dependencies. MIDI Evil's
project_audio baseline is 46ae908; the actual build used revision
3d061afafc64c71266e643271cb25ee88f4e84e8. Engine packer/remapper/audition is
3623e73c04906f6a4d601908c366c1bc5b6b6f5d, with the shared builder from Batch 2 and
its reviewed argument/staging/Cargo-JSON hardening. Two clean same-platform builds
must match byte-for-byte; cross-platform floating-point identity is not promised.

Historical editor songs retain their own bank contract. The pre-migration revision
is fdfe3e0b4ff92b6938bb1d7faf993ecd97e2f04d. To audition them, restore that complete
old asset closure in a separate worktree, including `assets/soundfonts/bratdog.sf2`
and its LICENSE, rather than renaming/retargeting it to the new bank:

```sh
git worktree add --detach /tmp/bratdog-historical fdfe3e0b4ff92b6938bb1d7faf993ecd97e2f04d
```

Use its assets with the engine editor/audition; compiling that detached worktree
would additionally require the usual relative engine checkout layout.

## Auditions

```sh
python3 music-source/preview.py
```

The committed closure is rendered through real Conductor::render_at, unity runtime
buses and the production limiter. Ignored `previews/idle.wav`, `sparse.wav` and
`dense.wav` last 118 seconds, across two full wraps. Every recipe exercises all five
actions except idle. Dense has continuous 40 turn cues/s on two dog sources,
simultaneous two-player snack bursts (20/s combined with recovery gaps), paired
head-on death cues and menu navigation. Short action TSVs remain sources; the long
dense TSV is regenerated and ignored.

Eight-second `demo-{snack,snack_two,turn,death,menu}.wav` files each mix seven action
cues with backing. `isolated-*.wav` subtracts identical idle engine PCM only after
checking neither render activated the limiter. Original gains remain unchanged,
with at most one PCM16 step of subtraction error. Logs include peak/RMS and onset
energy relative to backing in the first 100 ms. These are synthetic event mixes,
not recordings of gameplay; human listening/browser acceptance is the planner's
separate checkpoint. No old-song comparison is needed for this batch.

Five declared slots (<8), one layer per note (<6), native 24-voice ceiling per slot.
At dense recipe rates, each snack voice overlaps at most two 104 ms gates plus 50 ms
releases (menu can add one in the first snack slot). Turn's 33 ms gate plus 50 ms
release at 40/s needs at most four voices. A simultaneous head-on uses four death
voices. Background peak is six voices. The final bank remains below 4 MiB; no
limiting, rejection or silent cue is acceptable in these auditions.

Shared build helper revision: engine `7c8fed0`; native MIDI Evil synthesis revalidated
with `3d061af`. Runtime assets remain byte-identical after the helper validation fixes.
