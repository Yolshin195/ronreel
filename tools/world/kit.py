"""Низкополигональный конструктор: всё копится в сетки с цветом на каждой грани.

Взят из набора заставки (game-keyart/kit.py). Отличие: вместо объекта Blender
сетка отдаётся массивами для записи в .glb (glb.py), а вид поверхности
(матовая, светится, листва, огонь...) едет в альфа-канале цвета вершины,
поэтому на весь мир хватает одного материала."""
import bpy, bmesh, math, random, numpy as np
from mathutils import Vector as V, Matrix, Euler
from mathutils.noise import noise as pn
from mathutils.geometry import normal, tessellate_polygon
T=Matrix.Translation
def R(a,ax): return Matrix.Rotation(a,4,ax)
def S(x,y=None,z=None): return Matrix.Diagonal((x,x if y is None else y,x if z is None else z,1))
def hexc(h):
    h=h.lstrip('#'); c=[int(h[i:i+2],16)/255 for i in(0,2,4)]
    return np.array([x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in c])
rng=random.Random(11)
class MB:
    def __init__(s): s.v=[];s.f=[];s.c=[];s.m=[];s.w=[];s.n=0;s.M=Matrix.Identity(4)
    def add(s,v,f,c,mt=0,j=.07,M=None,w=None):
        A=np.array(s.M@(M or Matrix.Identity(4))); v=np.asarray(v,float); v=v@A[:3,:3].T+A[:3,3]
        c=hexc(c) if isinstance(c,str) else np.asarray(c,float); s.v.append(v)
        for q in f: s.f.append(tuple(i+s.n for i in q)); s.c.append(c*(1+rng.uniform(-j,j))); s.m.append(mt)
        s.w.append(np.zeros(len(v)) if w is None else np.asarray(w,float)); s.n+=len(v)
    def box(s,p,z,c,rot=(0,0,0),taper=1,mt=0,j=.07,cham=0):
        x,y,h=[q/2 for q in z]; t=taper; tx,ty=(t if isinstance(t,tuple) else (t,t))
        M=T(p)@Euler(rot).to_matrix().to_4x4()
        if cham:
            k=min(cham,x*.9,y*.9,h*.9); P=[]
            for zz,ins in((-h,k),(-h+k,0),(h-k,0),(h,k)):
                X,Y=(x-ins),(y-ins); u=(zz+h)/(2*h); X*=1+(tx-1)*u; Y*=1+(ty-1)*u; q=k if ins==0 else k*.6
                P+=[(X-q,-Y,zz),(X,-Y+q,zz),(X,Y-q,zz),(X-q,Y,zz),(-X+q,Y,zz),(-X,Y-q,zz),(-X,-Y+q,zz),(-X+q,-Y,zz)]
            F=[tuple(range(8))[::-1],tuple(range(24,32))]+[(l*8+i,l*8+(i+1)%8,l*8+8+(i+1)%8,l*8+8+i) for l in range(3) for i in range(8)]
            return s.add(P,F,c,mt,j,M)
        v=[(-x,-y,-h),(x,-y,-h),(x,y,-h),(-x,y,-h),(-x*tx,-y*ty,h),(x*tx,-y*ty,h),(x*tx,y*ty,h),(-x*tx,y*ty,h)]
        s.add(v,[(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],c,mt,j,M)
    def cyl(s,a,b,r0,r1,c,n=8,mt=0,j=.07,ph=0):
        a=V(a);b=V(b);d=b-a;q=d.to_track_quat('Z','Y').to_matrix().to_4x4(); L=d.length
        v=[(r*math.cos(2*math.pi*i/n+ph),r*math.sin(2*math.pi*i/n+ph),z) for r,z in((r0,0),(max(r1,1e-4),L)) for i in range(n)]
        s.add(v,[tuple(range(n))[::-1],tuple(range(n,2*n))]+[(i,(i+1)%n,n+(i+1)%n,n+i) for i in range(n)],c,mt,j,T(a)@q)
    def path(s,P,r,c,n=6,mt=0):
        for a,b in zip(P[:-1],P[1:]): s.cyl(a,b,r,r,c,n,mt)
    def prism(s,poly,y0,y1,c,mt=0,j=.07,M=None):
        """контур в XZ, вытянутый по Y"""
        n=len(poly); v=[(x,y0,z) for x,z in poly]+[(x,y1,z) for x,z in poly]
        s.add(v,[tuple(range(n)),tuple(range(n,2*n))[::-1]]+[((i+1)%n,i,n+i,n+(i+1)%n) for i in range(n)],c,mt,j,M)
    def ico(s,p,r,c,sub=2,jit=.12,sc=(1,1,1),mt=0,j=.07,rz=0,flat=None):
        v,f=ICO[sub]; o=V((rng.uniform(0,99),rng.uniform(0,99),0)); P=[]
        for q in v:
            k=r*(1+jit*2*pn(V(q)*1.3+o)); z=q[2]*sc[2]*k
            if flat is not None: z=max(z,flat*r)
            P.append((q[0]*sc[0]*k,q[1]*sc[1]*k,z))
        s.add(P,f,c,mt,j,T(p)@R(rz,'Z'))
    def quad(s,P,c,mt=0,j=.05): s.add(P,[tuple(range(len(P)))],c,mt,j)
    def raw(s,v,f,cols,mt=0,w=None):
        s.v.append(np.asarray(v,float)); s.f+= [tuple(int(i)+s.n for i in q) for q in f]; s.c+=list(cols); s.m+=[mt]*len(f); s.w.append(np.zeros(len(v)) if w is None else np.asarray(w,float)); s.n+=len(v)
    def tris(s,kinds):
        """(позиции Nx3x3, цвета Nx3x4): треугольники с видом поверхности в альфе.
        kinds: номер материала сетки -> вид (KIND). Вес вершины s.w двигает вид
        от «корня» к «кончику» (качание листвы, языки огня)."""
        P=np.concatenate(s.v); W=np.concatenate(s.w); T_,C,K=[],[],[]
        for q,c,m in zip(s.f,s.c,s.m):
            if len(q)>4:
                pts=[V(P[i]) for i in q]; loc=[tuple(q[i] for i in t) for t in tessellate_polygon([pts])]
                n0=normal(pts)
                for t in loc:
                    a,b,c_=[V(P[i]) for i in t]
                    if (b-a).cross(c_-a).dot(n0)<0: t=t[::-1]
                    T_.append(t); C.append(c); K.append(kinds[m])
            else:
                for i in range(1,len(q)-1): T_.append((q[0],q[i],q[i+1])); C.append(c); K.append(kinds[m])
        T_=np.array(T_); C=np.array(C); K=np.array(K,float); C[K>=9]*=.7   # пламя ярче 1: шейдер вернёт
        k=K[:,None]+W[T_]; pos=P[T_]
        area=np.linalg.norm(np.cross(pos[:,1]-pos[:,0],pos[:,2]-pos[:,0]),axis=1); ok=area>1e-9
        col=np.concatenate([np.repeat(C[:,None],3,1),(1-k/16)[:,:,None]],2); return pos[ok],col[ok]
# вид поверхности: альфа = 1 - вид/16 (так же читает dusk.wesl)
KIND=dict(matte=0,stone=1,glow=2,water=3,cloud=4,asphalt=5,leaf=6,fire=9)
ICO={}
def init():
    for k in(1,2,3):
        bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=k,radius=1); bm.verts.ensure_lookup_table(); ICO[k]=([tuple(v.co) for v in bm.verts],[tuple(v.index for v in f.verts) for f in bm.faces]); bm.free()
# --- шум на numpy
def _h(i,j,s):
    n=(i*374761393+j*668265263+s*1274126177)&0xffffffff; n=((n^(n>>13))*1274126177)&0xffffffff; return ((n^(n>>16))&0xffff)/65535.
def vn(x,y,s=0):
    x=np.asarray(x,float);y=np.asarray(y,float); i=np.floor(x).astype(np.int64);j=np.floor(y).astype(np.int64); u=x-i;v=y-j; u=u*u*u*(u*(u*6-15)+10);v=v*v*v*(v*(v*6-15)+10)
    return (_h(i,j,s)*(1-u)+_h(i+1,j,s)*u)*(1-v)+(_h(i,j+1,s)*(1-u)+_h(i+1,j+1,s)*u)*v
def fbm(x,y,s=0,o=4): return sum(vn(x*2**k,y*2**k,s+k)*.5**k for k in range(o))/sum(.5**k for k in range(o))
def ridged(x,y,s=0,o=4): return sum((1-abs(2*vn(x*2**k,y*2**k,s+k)-1))**1.5*.5**k for k in range(o))/sum(.5**k for k in range(o))
def ss(a,b,x): t=np.clip((np.asarray(x,float)-a)/(b-a),0,1); return t*t*(3-2*t)
def crom(P,n):
    P=[np.array(p,float) for p in P]; Q=[2*P[0]-P[1]]+P+[2*P[-1]-P[-2]]; o=[]
    for i in range(1,len(Q)-2):
        a,b,c,d=Q[i-1:i+3]
        for t in np.linspace(0,1,n,endpoint=False): o.append(.5*((2*b)+(-a+c)*t+(2*a-5*b+4*c-d)*t*t+(-a+3*b-3*c+d)*t**3))
    o.append(P[-1]); return np.array(o)

init()
