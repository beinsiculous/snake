#!/usr/bin/env python3
"""Stage Snack Attack with the shared MIDI Evil export/render/pack pipeline."""
from pathlib import Path
import subprocess
import sys

source = Path(__file__).resolve().parent
subprocess.run(['python3', str(source.parents[2]/'insiculous_2d/scripts/build_music.py'),
                str(source/'snack_attack.evil'), 'ai_bratdog', *sys.argv[1:]], check=True)
