#!/usr/bin/env python3
"""Recreate Snack Attack; regeneration REPLACES hand-edited project and patch sources."""
import json
from pathlib import Path

SOURCE = Path(__file__).resolve().parent


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


def note(key, tick, duration=90, velocity=96):
    return dict(pitch=key, start_tick=tick, duration_ticks=duration, velocity=velocity)


def osc(waveform, frequency=440.0, amplitude=1.0, detune_cents=0.0):
    return dict(
        waveform=waveform,
        start_frequency_hz=frequency,
        end_frequency_hz=frequency,
        amplitude=amplitude,
        detune_cents=detune_cents,
    )


def env(attack, decay, sustain, release=0.05):
    return dict(
        attack_seconds=attack,
        decay_seconds=decay,
        sustain_level=sustain,
        release_seconds=release,
    )


def low_pass(cutoff_hz, envelope_amount, resonance, stages=4, key_tracking_ratio=0.6):
    return dict(
        mode='low_pass',
        cutoff_hz=cutoff_hz,
        envelope_amount=envelope_amount,
        resonance=resonance,
        stages=stages,
        key_tracking=True,
        key_tracking_ratio=key_tracking_ratio,
    )


def synth_patch(name, seed, gain, envelope, **extra):
    patch = dict(
        name=name,
        sample_rate=32000,
        seed=seed,
        gain=gain,
        duration_seconds=1.0,
        pitch_tracking=True,
        envelope=envelope,
    )
    patch.update(extra)
    return patch


def main():
    # Original NanoStudio-derived synthesis specs: keep exact MIDI programs, keys, and timings.
    patch_specs = [
        (
            'skip_bass',
            58,
            synth_patch(
                'skip_bass',
                9300,
                0.28,
                env(0.002, 0.16, 0.08),
                oscillator_mode='sync',
                oscillators=[osc('pulse30', 440.0, 0.92)],
                sync=dict(ratio=1.4, modulation_octaves=True, dc_block_hz=12.0),
                filter=low_pass(1100.0, 1.8, 0.48, stages=4, key_tracking_ratio=0.8),
                filter_envelope=env(0.002, 0.15, 0.10),
                waveshaper=dict(drive=1.8, contour=0.0, level=0.64),
            ),
        ),
        (
            'spring_chip',
            0,
            synth_patch(
                'spring_chip',
                9301,
                0.22,
                env(0.002, 0.16, 0.12),
                oscillator_mode='sync',
                oscillators=[osc('saw', 440.0, 0.86, detune_cents=3.0)],
                sync=dict(ratio=2.05, modulation_octaves=True, dc_block_hz=16.0),
                filter=low_pass(2500.0, 1.2, 0.32, stages=2, key_tracking_ratio=0.55),
                lfo=dict(
                    rate_hz=6.5,
                    destination='pitch',
                    waveform='sine',
                    depth_cents=14.0,
                ),
            ),
        ),
        (
            'crumb_chord',
            1,
            synth_patch(
                'crumb_chord',
                9302,
                0.14,
                env(0.002, 0.09, 0.0),
                oscillator_mode='mix',
                oscillators=[
                    osc('pulse30', 440.0, 0.68, detune_cents=-5.0),
                    osc('saw_soft', 440.0, 0.54, detune_cents=5.0),
                ],
                filter=low_pass(2100.0, 1.4, 0.24, stages=4, key_tracking_ratio=0.5),
            ),
        ),
        (
            'golden_bite',
            21,
            synth_patch(
                'golden_bite',
                9306,
                0.60,
                env(0.002, 0.13, 0.0),
                oscillator_mode='sync',
                oscillators=[osc('square', 440.0, 0.90)],
                sync=dict(ratio=1.65, modulation_octaves=True, dc_block_hz=14.0),
                filter=low_pass(2400.0, 1.5, 0.36, stages=4, key_tracking_ratio=0.65),
                aux_envelope=dict(
                    envelope=env(0.008, 0.10, 0.0),
                    pitch_depth_cents=280.0,
                ),
                waveshaper=dict(drive=1.5, contour=0.0, level=0.70),
            ),
        ),
        (
            'silver_bite',
            71,
            synth_patch(
                'silver_bite',
                9307,
                0.98,
                env(0.002, 0.16, 0.0),
                oscillator_mode='ring2',
                oscillators=[
                    osc('sine3', 440.0, 0.86, detune_cents=1200.0),
                    osc('square_triangle', 440.0, 0.80, detune_cents=700.0),
                ],
                filter=low_pass(2900.0, 1.5, 0.40, stages=4, key_tracking_ratio=0.7),
                aux_envelope=dict(
                    envelope=env(0.010, 0.13, 0.0),
                    pitch_depth_cents=420.0,
                ),
                waveshaper=dict(drive=2.2, contour=0.0, level=0.88),
            ),
        ),
        (
            'paw_click',
            115,
            synth_patch(
                'paw_click',
                9308,
                0.60,
                env(0.001, 0.028, 0.0),
                oscillator_mode='ring2',
                oscillators=[
                    osc('triangle', 440.0, 0.88),
                    osc('sine3', 440.0, 0.68, detune_cents=700.0),
                ],
                filter=low_pass(2200.0, 1.1, 0.22, stages=2, key_tracking_ratio=0.5),
                aux_envelope=dict(
                    envelope=env(0.001, 0.025, 0.0, 0.04),
                    pitch_depth_cents=-300.0,
                ),
                waveshaper=dict(drive=1.8, contour=0.0, level=0.80),
            ),
        ),
        (
            'dog_down',
            57,
            synth_patch(
                'dog_down',
                9309,
                0.78,
                env(0.002, 0.26, 0.08),
                oscillator_mode='ring',
                oscillators=[
                    osc('saw', 220.0, 0.86),
                    osc('square_triangle', 220.0, 0.76, detune_cents=700.0),
                ],
                filter=low_pass(1200.0, 1.6, 0.40, stages=4, key_tracking_ratio=0.6),
                aux_envelope=dict(
                    envelope=env(0.008, 0.25, 0.0),
                    pitch_depth_cents=-480.0,
                ),
                lfo=dict(
                    rate_hz=8.5,
                    destination='pitch',
                    waveform='sine',
                    depth_cents=65.0,
                ),
                waveshaper=dict(drive=1.8, contour=0.0, level=0.70),
            ),
        ),
    ]

    for name, _, patch in patch_specs:
        save(SOURCE / 'patches' / f'{name}.json', patch)

    drum_specs = {
        'snack_kick': ('chiptune', 36, 0.72, 0.08, 0.05),
        'snack_snare': ('chiptune', 37, 0.52, 0.07, 0.11),
        'crisp_hat': ('chiptune', 40, 0.24, 0.04, 0.05),
    }

    specifications = [
        ('skip_bass', 58, True),
        ('spring_chip', 0, True),
        ('crumb_chord', 1, True),
        ('snack_kick', 0, False),
        ('snack_snare', 0, False),
        ('crisp_hat', 0, False),
        ('golden_bite', 21, True),
        ('silver_bite', 71, True),
        ('paw_click', 115, True),
        ('dog_down', 57, True),
    ]
    instruments = []
    for name, program, pitched in specifications:
        if pitched:
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='synth', patch=f'patches/{name}.json'),
                    midi_program=program,
                    gain=1.0,
                    pan=0.0,
                )
            )
        else:
            kit_name, base_note, gain, _, _ = drum_specs[name]
            instruments.append(
                dict(
                    name=name,
                    source=dict(type='drum_kit', kit=kit_name, base_note=base_note),
                    midi_program=program,
                    gain=gain,
                    pan=0.0,
                )
            )

    tracks = [dict(name=name,instrument=instrument,notes=[]) for name,instrument in
              [('Skipping',0),('Spring',1),('Crumbs',2),('Kick',3),('Snare',4),('Hat',5),
               ('melody',6),('paws',8),('dirge',9),('jam',6)]]
    # Short high-low answers, syncopated gaps and repeated notes give the hook its bounce.
    hooks = [
        [(0,81,90),(180,76,90),(480,81,240),(900,79,90),(1140,84,90),(1440,81,240)],
        [(120,76,180),(480,72,90),(660,76,90),(960,79,240),(1500,76,300)],
        [(0,84,90),(240,84,90),(600,81,240),(1080,76,90),(1320,79,90),(1680,81,180)],
        [(0,79,180),(360,76,90),(720,72,300),(1200,76,90),(1440,81,360)],
        [(0,88,120),(300,84,90),(600,81,180),(960,88,240),(1440,91,120),(1680,84,180)],
        [(180,88,90),(420,79,180),(840,84,240),(1320,88,90),(1560,84,240)],
        [(0,81,180),(480,88,90),(720,88,90),(1080,84,180),(1500,79,300)],
        [(0,84,90),(180,81,90),(540,79,270),(960,76,180),(1440,81,360)],
    ]
    for bar in range(32):
        start = bar*1920
        reduced = 16 <= bar < 24
        for offset,key,length in [(0,45,90),(240,57,90),(660,52,120),(960,45,90),(1440,55,90),(1740,52,90)]:
            if not reduced or offset in (0,660,1440):
                tracks[0]['notes'].append(note(key,start+offset,length,110 if offset==0 else 94))
        if not reduced or bar%4 in (0,3):
            phrase=hooks[bar%4+(4 if 8<=bar<16 else 0)]
            for offset,key,length in phrase:
                tracks[1]['notes'].append(note(key,start+offset,length,90 if bar>=24 else 82))
        for offset in ([720] if reduced else [240,720,1320,1680]):
            for key in ([60,64,69] if bar%2==0 else [55,60,64]):
                tracks[2]['notes'].append(note(key,start+offset,75,73))
        for offset in ([0,1080] if reduced else [0,600,960,1320]):
            tracks[3]['notes'].append(note(36,start+offset,100,117 if offset in (0,960) else 95))
        for offset in [480,1440]:
            tracks[4]['notes'].append(note(38,start+offset,90,113))
        for step in range(8):
            if not reduced or step%2:
                tracks[5]['notes'].append(note(42,start+step*240,40,70 if step%2 else 45))
        if bar%8==7:
            for offset in [1560,1740,1800,1860]:
                tracks[4]['notes'].append(note(38,start+offset,40,55+(offset-1560)//8))
    tracks[0]['notes'].append(note(45,61320,120,112))
    for index,key in enumerate([81,76,84,81,79,76,72,81]):
        tracks[6]['notes'].append(note(key,index*240,110,114))
    for index,key in enumerate([69,72,76,79]):
        tracks[7]['notes'].append(note(key,index*240,35,78))
    for key in [45,52]:
        tracks[8]['notes'].append(note(key,0,360,115))
    for index,key in enumerate([76,81,79,84]):
        tracks[9]['notes'].append(note(key,index*240,85,90))
    project=dict(format='midi-evil-project',version=2,name='Snack Attack',tempo_bpm=132,
                 beats_per_bar=4,beat_unit=4,ticks_per_quarter=480,sample_rate=32000,
                 master_gain=0.8,instruments=instruments,tracks=tracks)
    (SOURCE/'snack_attack.evil').write_text(json.dumps(project,separators=(',',':'))+'\n')
    presets,renders=[],[]
    for index,(name,program,pitched) in enumerate(specifications):
        keys=sorted({entry['pitch'] for track in tracks if track['instrument']==index for entry in track['notes']})
        if name=='silver_bite':
            keys=sorted({entry['pitch'] for entry in tracks[6]['notes']})
        zones=[]
        for key in keys:
            filename=f'rendered/{name}_{key}.wav'
            renders.append(dict(instrument=index,key=key,ticks=720,wav=filename))
            if pitched:
                longest_note_seconds = 0.35
                release_seconds = 0.05
            else:
                _, _, _, longest_note_seconds, release_seconds = drum_specs[name]
            zones.append(dict(wav=filename,keys=[key,key],root=key,
                              release_seconds=release_seconds,
                              longest_note_seconds=longest_note_seconds))
        if pitched:
            presets.append(dict(name=name,bank=0,program=program,zones=zones))
        else:
            percussion=next((preset for preset in presets if preset['bank']==128),None)
            if percussion is None:
                percussion=dict(name='Snack drums',bank=128,program=0,zones=[])
                presets.append(percussion)
            percussion['zones'].extend(zones)
    save(SOURCE/'bank.json',dict(version=1,name='Snack Attack',copyright='Original AI synthesis; Be Insiculous; CC0-1.0',presets=presets))
    save(SOURCE/'render.json',dict(seed=9300,sample_rate=32000,velocity=127,gain=0.8,
                                  backing_pitch_classes=[0,4,7,9],cue_pitch_classes=[0,4,7,9],renders=renders))


if __name__=='__main__':
    main()
