"""Наши четыре дома на колёсах для дальнего плана: из *_lod1.glb набора game-vehicles
в предметы карты van_0…3 (около 5000 треугольников, вблизи) и van_k_lo (около 500, издали)."""
import json, struct, os
from kit import *
NAMES=('bus','cricket','bruin','whale')
HERE=os.path.dirname(os.path.abspath(__file__))
def read(path):
    """треугольники в осях Blender: позиции Nx3x3, цвета Nx3x4 с видом поверхности в альфе"""
    d=open(path,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; j=json.loads(d[20:20+n]); b=d[28+n:]; N=j['nodes']; T_,C=[],[]
    TY={5120:np.int8,5121:np.uint8,5122:np.int16,5123:np.uint16,5125:np.uint32,5126:np.float32}; W=dict(SCALAR=1,VEC2=2,VEC3=3,VEC4=4)
    def acc(i):
        a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; t=np.dtype(TY[a['componentType']]); w=W[a['type']]; o=v.get('byteOffset',0)+a.get('byteOffset',0); st=v.get('byteStride') or t.itemsize*w
        q=np.ndarray((a['count'],w),t,b,o,(st,t.itemsize)).copy(); return q/np.iinfo(t).max if a.get('normalized') else q
    def walk(i,M):
        x=N[i]
        if x['name']=='awning_open' or x['name']=='awning_lights': return
        M=M@Matrix.LocRotScale(V(x.get('translation',(0,0,0))),__import__('mathutils').Quaternion([x['rotation'][k] for k in(3,0,1,2)]) if 'rotation' in x else None,V(x.get('scale',(1,1,1))))
        if 'mesh' in x:
            for p in j['meshes'][x['mesh']]['primitives']:
                k=acc(p['indices']).ravel().astype(int); P=acc(p['attributes']['POSITION'])@np.array(M)[:3,:3].T+np.array(M)[:3,3]; c=acc(p['attributes']['COLOR_0'])[:,:4].astype(float); c[:,3]=1-(KIND['glow']/16 if j['materials'][p['material']]['name']=='glow' else 0)
                P=np.stack([P[:,0],-P[:,2],P[:,1]],1); T_.append(P[k].reshape(-1,3,3)); C.append(c[k].reshape(-1,3,4))
        for c in x.get('children',[]): walk(c,M)
    kids={c for x in N for c in x.get('children',[])}
    for i in range(len(N)):
        if i not in kids: walk(i,Matrix.Identity(4))
    return np.concatenate(T_),np.concatenate(C)
def thin(P,C,goal):
    """упростить до goal треугольников; цвет берём у ближайшей исходной грани"""
    from scipy.spatial import cKDTree
    u,inv=np.unique(np.round(P.reshape(-1,3),3),axis=0,return_inverse=True); me=bpy.data.meshes.new('t'); f=[q for q in inv.reshape(-1,3).tolist() if len(set(q))==3]; me.from_pydata(u.tolist(),[],f); ob=bpy.data.objects.new('t',me); bpy.context.scene.collection.objects.link(ob)
    m=ob.modifiers.new('d','DECIMATE'); m.ratio=min(1,goal/len(f)); e=ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); v=np.array([x.co[:] for x in e.vertices]); t=np.array([x.vertices[:] for x in e.loop_triangles]); Q=v[t]
    k=cKDTree(P.mean(1)).query(Q.mean(1))[1]; bpy.data.objects.remove(ob); return Q,C[k]
def pieces(folder):
    m={}
    for k,n in enumerate(NAMES):
        P,C=read(os.path.join(folder,n+'_lod1.glb')); m[f'van_{k}']=(P,C); m[f'van_{k}_lo']=thin(P,C,520)
    return m
