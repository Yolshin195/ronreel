"""Модель человека из Blender → файл, который крутит crates/home_walk/src/figure.rs.

    python3 tools/people/rest.py персонаж.glb assets/people/hero.glb

Кости получают оси мира (Y вверх, лицом к +Z) и нулевые повороты покоя, клипы
выкидываются: позы считает код, одинаково для всех. К голове добавляется
`point_eye`. Нужен только numpy.
"""
import json, struct, sys
import numpy as np

EYE = (0, .215, .12)      # глаза относительно сустава головы

def quat(q):
    x, y, z, w = q
    return np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)], [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)], [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]])

def main(src, dst):
    b = open(src, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); data = bytearray(b[28 + n:])
    old = j['nodes']; at = {}
    def walk(i, M):
        x = old[i]; L = np.eye(4); L[:3, :3] = quat(x.get('rotation', (0, 0, 0, 1))) * np.array(x.get('scale', (1, 1, 1))); L[:3, 3] = x.get('translation', (0, 0, 0)); M = M @ L; at[i] = M[:3, 3]
        for c in x.get('children', []): walk(c, M)
    for r in j['scenes'][j.get('scene', 0)]['nodes']: walk(r, np.eye(4))
    skin = j['skins'][0]; bones = skin['joints']; new = {b: i for i, b in enumerate(bones)}; up = {c: p for p in bones for c in old[p].get('children', [])}
    nodes = [{'name': old[b]['name'], 'translation': [round(float(v), 5) for v in at[b] - (at[up[b]] if b in up else 0)]} for b in bones]
    for b in bones:
        c = [new[c] for c in old[b].get('children', []) if c in new]
        if c: nodes[new[b]]['children'] = c
    head = next(x for x in nodes if x['name'] == 'head'); head.setdefault('children', []).append(len(nodes)); nodes.append({'name': 'point_eye', 'translation': EYE})
    mesh = next(x['mesh'] for x in old if 'mesh' in x); nodes.append({'name': 'body', 'mesh': mesh, 'skin': 0}); j['meshes'][mesh]['name'] = 'body'
    inv = np.tile(np.eye(4, dtype='<f4'), (len(bones), 1, 1)); inv[:, 3, :3] = [-at[b] for b in bones]
    a = j['accessors'][skin['inverseBindMatrices']]; o = j['bufferViews'][a['bufferView']].get('byteOffset', 0) + a.get('byteOffset', 0); data[o:o + inv.nbytes] = inv.tobytes()
    root = next(new[b] for b in bones if b not in up); skin.clear(); skin.update(joints=list(range(len(bones))), skeleton=root, inverseBindMatrices=j['accessors'].index(a))
    # клипы и их данные не нужны
    j.pop('animations', None); used = [j['skins'][0]['inverseBindMatrices']] + [k for m in j['meshes'] for p in m['primitives'] for k in [*p['attributes'].values(), *([p['indices']] if 'indices' in p else [])]]
    used = sorted(set(used)); acc = [dict(j['accessors'][k]) for k in used]; m = {k: i for i, k in enumerate(used)}; out, views = bytearray(), []
    for a in acc:
        v = dict(j['bufferViews'][a['bufferView']]); o = v.get('byteOffset', 0); out += b'\0' * (-len(out) % 4); v['byteOffset'] = len(out); out += data[o:o + v['byteLength']]; views.append(v); a['bufferView'] = len(views) - 1
    skin['inverseBindMatrices'] = m[skin['inverseBindMatrices']]
    for me in j['meshes']:
        for p in me['primitives']:
            p['attributes'] = {k: m[v] for k, v in p['attributes'].items()}
            if 'indices' in p: p['indices'] = m[p['indices']]
    out += b'\0' * (-len(out) % 4)
    j.update(nodes=nodes, scenes=[{'nodes': [root, len(nodes) - 1]}], scene=0, accessors=acc, bufferViews=views, buffers=[{'byteLength': len(out)}])
    for i, x in enumerate(j['materials']): x['name'] = 'matte' if i == 0 else x['name']
    t = json.dumps(j, separators=(',', ':'), ensure_ascii=False).encode(); t += b' ' * (-len(t) % 4)
    open(dst, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(t) + len(out)) + struct.pack('<I4s', len(t), b'JSON') + t + struct.pack('<I4s', len(out), b'BIN\0') + out)
    print(dst, len(bones), 'костей,', len(t) + len(out) >> 10, 'КБ')

if __name__ == '__main__': main(*sys.argv[1:3])
