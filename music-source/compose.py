#!/usr/bin/env python3
"""Recreate Snack Attack; regeneration REPLACES hand-edited project and patch sources."""
import json
from pathlib import Path

SOURCE = Path(__file__).resolve().parent


def save(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n')


def note(key, tick, duration=90, velocity=96):
    return dict(pitch=key, start_tick=tick, duration_ticks=duration, velocity=velocity)


def main():
    specifications = [
        ('skip_bass', 58, 'square', 0.30, 0.16, True),
        ('spring_chip', 0, 'triangle', 0.24, 0.15, True),
        ('crumb_chord', 1, 'saw', 0.14, 0.085, True),
        ('snack_kick', 0, 'sine', 0.82, 0.14, False),
        ('snack_snare', 0, 'noise', 0.46, 0.11, False),
        ('crisp_hat', 0, 'noise', 0.13, 0.024, False),
        ('golden_bite', 21, 'square', 0.80, 0.12, True),
        ('silver_bite', 71, 'triangle', 0.95, 0.17, True),
        ('paw_click', 115, 'sine', 0.22, 0.028, True),
        ('dog_down', 57, 'saw', 1.0, 0.28, True),
    ]
    instruments = []
    for index, (name, program, waveform, gain, decay, pitched) in enumerate(specifications):
        frequency = 220.0 if name == 'dog_down' else 440.0
        patch = dict(name=name, sample_rate=32000, seed=9300+index, gain=gain,
                     duration_seconds=1.0, pitch_tracking=pitched,
                     oscillators=[dict(waveform=waveform,
                                       start_frequency_hz=frequency if pitched else 160.0,
                                       end_frequency_hz=frequency if pitched else 42.0, amplitude=1.0)],
                     envelope=dict(attack_seconds=0.002, decay_seconds=decay,
                                   sustain_level=0.0, release_seconds=0.05))
        if name in ('skip_bass', 'dog_down', 'crumb_chord'):
            patch['filter'] = dict(cutoff_hz={'skip_bass':650.0,'dog_down':800.0,'crumb_chord':1800.0}[name],
                                   envelope_amount=1.8, resonance=0.16, stages=2)
        if name == 'spring_chip':
            patch['oscillators'].append(dict(waveform='sine',start_frequency_hz=880.0,
                                             end_frequency_hz=880.0,amplitude=0.20))
        if name == 'silver_bite':
            patch['oscillators'].append(dict(waveform='sine',start_frequency_hz=2200.0,
                                             end_frequency_hz=2200.0,amplitude=0.28))
        if name in ('snack_snare','crisp_hat'):
            patch['filter'] = dict(mode='high_pass',cutoff_hz=1000.0 if name=='snack_snare' else 7200.0,stages=1)
        save(SOURCE/'patches'/f'{name}.json',patch)
        instruments.append(dict(name=name,source=dict(type='synth',patch=f'patches/{name}.json'),
                                midi_program=program,gain=1.0,pan=0.0))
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
    for index,(name,program,_,_,_,pitched) in enumerate(specifications):
        keys=sorted({entry['pitch'] for track in tracks if track['instrument']==index for entry in track['notes']})
        if name=='silver_bite':
            keys=sorted({entry['pitch'] for entry in tracks[6]['notes']})
        zones=[]
        for key in keys:
            filename=f'rendered/{name}_{key}.wav'
            renders.append(dict(instrument=index,key=key,ticks=720,wav=filename))
            zones.append(dict(wav=filename,keys=[key,key],root=key,release_seconds=0.05,longest_note_seconds=0.35))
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
