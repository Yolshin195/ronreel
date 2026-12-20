#!/bin/sh
# Пересобрать модели: каждый tools/models/<имя>.py → assets/models/<имя>.glb
# (кроме общих lowpoly.py, painted.py, preview.py и библиотек _*.py). Нужен Blender 4.x:
#   sh tools/models/build.sh            # все модели
#   sh tools/models/build.sh xmas_tree  # одна
set -e
cd "$(dirname "$0")/../.."
names="$*"
if [ -z "$names" ]; then
  names=$(ls tools/models/*.py | xargs -n1 basename | sed 's/\.py$//' | grep -v -e '^lowpoly$' -e '^preview$' -e '^painted$' -e '^_')
fi
for n in $names; do
  echo "== $n"
  blender -b --factory-startup --python "tools/models/$n.py" -- "assets/models/$n.glb" 2>&1 | grep -E "Error|Traceback|Finished" || true
done
