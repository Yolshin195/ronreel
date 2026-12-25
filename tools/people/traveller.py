"""Путник с заставки (рюкзак, красная шапка) как персонаж с суставами.

    python3 tools/people/traveller.py assets/worlds/dusk/pieces.glb assets/people/traveller.glb

Берёт его части из библиотеки карты (`hero_body`, `hero_leg`, `hero_arm`, их
собирает tools/world/camp.py) и раскладывает по узлам, которые крутит
crates/home_walk/src/figure.rs. Нужен только numpy.
"""
import json, struct, sys
import numpy as np

HIP, KNEE, SH, NECK = .88, .43, 1.44, 1.52
TYPES = {5120: 'i1', 5121: 'u1', 5122: '<i2', 5123: '<u2', 5125: '<u4', 5126: '<f4'}; NUM = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}

def load(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); d = b[28 + n:]
    def acc(k):
        a = j['accessors'][k]; v = j['bufferViews'][a['bufferView']]; t = np.dtype(TYPES[a['componentType']]); c = NUM[a['type']]; o = v.get('byteOffset', 0) + a.get('byteOffset', 0); s = v.get('byteStride', t.itemsize * c)
        r = np.stack([np.frombuffer(d, t, c, o + i * s) for i in range(a['count'])])
        if a.get('normalized') or t.kind == 'u' and c == 4: r = r.astype('f4') / np.iinfo(t).max
        return r
    out = {}
    for x in j['nodes']:
        if x.get('name', '').startswith('hero_'):
            p = j['meshes'][x['mesh']]['primitives'][0]; P, C = acc(p['attributes']['POSITION']), acc(p['attributes']['COLOR_0']); I = acc(p['indices'])[:, 0] if 'indices' in p else np.arange(len(P))
            if C.shape[1] == 3: C = np.concatenate([C, np.ones((len(C), 1), 'f4')], 1)
            # лицом к +Z, как остальные персонажи; тройками вершин
            out[x['name']] = (P[I].astype('f8') * (-1, 1, -1), C[I].astype('f8'))
    return out

def clip(P, C, y):
    """разрезать треугольники плоскостью высоты y: выше и ниже"""
    res = [([], []), ([], [])]
    for t in range(0, len(P), 3):
        p, c = P[t:t + 3], C[t:t + 3]
        for side, s in ((0, 1), (1, -1)):
            q, k = [], []
            for i in range(3):
                a, b = i, (i + 1) % 3; da, db = s * (p[a, 1] - y), s * (p[b, 1] - y)
                if da >= 0: q.append(p[a]); k.append(c[a])
                if da * db < 0: u = da / (da - db); q.append(p[a] + (p[b] - p[a]) * u); k.append(c[a])
            for i in range(1, len(q) - 1): res[side][0].extend((q[0], q[i], q[i + 1])); res[side][1].extend((k[0], k[i], k[i + 1]))
    return [(np.array(a), np.array(b)) for a, b in res]

def pick(P, C, keep): m = np.repeat(keep(P.reshape(-1, 3, 3).mean(1)), 3); return (P[m], C[m]), (P[~m], C[~m])

def main(src, dst):
    L = load(src); nodes, order = [], {}; data = bytearray(); acc, views, meshes = [], [], []
    def put(a, ty, extra={}):
        a = a.astype('<f4'); views.append({'buffer': 0, 'byteOffset': len(data), 'byteLength': a.nbytes, 'target': 34962}); data.extend(a.tobytes()); acc.append(dict(bufferView=len(views) - 1, componentType=5126, count=len(a), type=ty, **extra)); return len(acc) - 1
    def node(name, parent, at, part=None):
        x = {'name': name, 'translation': [round(float(v), 4) for v in np.array(at, float) - (order[parent][1] if parent else 0)]}
        if part is not None:
            P, C = part; N = np.cross(P[1::3] - P[::3], P[2::3] - P[::3]); N /= np.linalg.norm(N, axis=1, keepdims=True) + 1e-12
            meshes.append({'name': name, 'primitives': [{'attributes': {'POSITION': put(P, 'VEC3', {'min': P.min(0).tolist(), 'max': P.max(0).tolist()}), 'NORMAL': put(np.repeat(N, 3, 0), 'VEC3'), 'COLOR_0': put(C, 'VEC4')}, 'material': 0}]}); x['mesh'] = len(meshes) - 1
        order[name] = (len(nodes), np.array(at, float)); nodes.append(x)
        if parent: nodes[order[parent][0]].setdefault('children', []).append(len(nodes) - 1)
    body = L['hero_body']; head, trunk = pick(*body, lambda c: (c[:, 1] > NECK + .04) & (abs(c[:, 0]) < .21) & (abs(c[:, 2]) < .235))
    leg, arm = L['hero_leg'], L['hero_arm']; sh = lambda part, d: (part[0] - np.array(d), part[1])
    node('hips', None, (0, HIP, 0)); node('spine', 'hips', (0, HIP + .06, 0), sh(trunk, (0, HIP + .06, 0))); node('neck', 'spine', (0, NECK, 0)); node('head', 'neck', (0, NECK, 0), sh(head, (0, NECK, 0))); node('point_eye', 'head', (0, 1.74, .16))
    up, low = clip(*leg, -KNEE); a1, a2 = clip(*arm, -.28)
    for s, x in (('l', -1), ('r', 1)):
        node('leg_' + s, 'hips', (x * .115, HIP - .02, 0), up); node('shin_' + s, 'leg_' + s, (x * .115, HIP - .02 - KNEE, 0), sh(low, (0, -KNEE, 0)))
        node('arm_' + s, 'spine', (x * .27, SH, 0), a1); node('fore_' + s, 'arm_' + s, (x * .27, SH - .28, .03), sh(a2, (0, -.28, .03)))
    j = dict(asset={'version': '2.0'}, scene=0, scenes=[{'nodes': [0]}], nodes=nodes, meshes=meshes, accessors=acc, bufferViews=views, buffers=[{'byteLength': len(data)}], materials=[{'name': 'matte', 'doubleSided': True, 'pbrMetallicRoughness': {'metallicFactor': 0, 'roughnessFactor': .8}}])
    t = json.dumps(j, separators=(',', ':')).encode(); t += b' ' * (-len(t) % 4)
    open(dst, 'wb').write(struct.pack('<4sII', b'glTF', 2, 28 + len(t) + len(data)) + struct.pack('<I4s', len(t), b'JSON') + t + struct.pack('<I4s', len(data), b'BIN\0') + data)
    print(dst, sum(acc[m['primitives'][0]['attributes']['POSITION']]['count'] for m in meshes) // 3, 'треугольников')

if __name__ == '__main__': main(*sys.argv[1:3])
