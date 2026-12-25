"""Запись сеток в .glb без Blender: позиция и цвет вершины (вид поверхности в
альфе), один общий материал. Нормали не пишем: Bevy сам считает плоские."""
import json, struct, numpy as np

def to_bevy(p):
    """Blender (Z вверх, Y вперёд) -> Bevy (Y вверх, -Z вперёд)"""
    return np.stack([p[...,0],p[...,2],-p[...,1]],-1)

def write(path,meshes):
    """meshes: {имя: (позиции Nx3x3, цвета Nx3x4)}; возвращает треугольники по именам"""
    blob=bytearray(); views=[]; acc=[]; ms=[]; stat={}
    def push(b,target):
        while len(blob)%4: blob.append(0)
        views.append(dict(buffer=0,byteOffset=len(blob),byteLength=len(b),target=target)); blob.extend(b); return len(views)-1
    for name,(p,c) in meshes.items():
        n=len(p); stat[name]=n; p=to_bevy(p).reshape(-1,3).astype(np.float32); c=np.clip(np.round(c.reshape(-1,4)*65535),0,65535).astype(np.uint16)
        rec=np.zeros(len(p),dtype=[('p','<f4',3),('c','<u2',4)]); rec['p']=np.round(p,4)+0.0; rec['c']=c
        u,inv=np.unique(rec.view('V20'),return_inverse=True); u=u.view(rec.dtype); inv=inv.ravel(); it=np.uint16 if len(u)<65535 else np.uint32
        a=len(acc); acc.append(dict(bufferView=push(u['p'].tobytes(),34962),componentType=5126,count=len(u),type='VEC3',min=[float(x) for x in u['p'].min(0)],max=[float(x) for x in u['p'].max(0)]))
        acc.append(dict(bufferView=push(u['c'].tobytes(),34962),componentType=5123,normalized=True,count=len(u),type='VEC4'))
        acc.append(dict(bufferView=push(inv.astype(it).tobytes(),34963),componentType=5123 if it is np.uint16 else 5125,count=3*n,type='SCALAR'))
        ms.append(dict(name=name,primitives=[dict(attributes=dict(POSITION=a,COLOR_0=a+1),indices=a+2,material=0)]))
    while len(blob)%4: blob.append(0)
    g=dict(asset=dict(version='2.0',generator='ronreel tools/world'),scene=0,scenes=[dict(nodes=list(range(len(ms))))],nodes=[dict(mesh=i,name=m['name']) for i,m in enumerate(ms)],meshes=ms,
        materials=[dict(name='dusk',doubleSided=True,pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=.85))],accessors=acc,bufferViews=views,buffers=[dict(byteLength=len(blob))])
    j=json.dumps(g,separators=(',',':'),ensure_ascii=False).encode(); j+=b' '*(-len(j)%4)
    with open(path,'wb') as f: f.write(struct.pack('<III',0x46546C67,2,28+len(j)+len(blob))+struct.pack('<II',len(j),0x4E4F534A)+j+struct.pack('<II',len(blob),0x004E4942)+bytes(blob))
    return stat
