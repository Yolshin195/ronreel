"""Персонаж Алексея со скелетом (сборка — _character.py). Кости названы
как суставы движка, позы и жесты задаёт движок.

blender -b --python tools/models/aleksey.py -- assets/models/aleksey.glb
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _character
import lowpoly as lp

_character.build()
lp.export(lp.output_path())
