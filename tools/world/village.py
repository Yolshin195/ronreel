"""Дальняя деревня: просёлок от кольца, ручей, мост, лес вокруг и расстановка домов. Дома и вещи собирает
tools/village (assets/homes/village), здесь — где что стоит. Линии и рельеф — в layout.py (VC, VIL, CREEK)."""
import json, os
from land import *
from kit import _h
HERE=os.path.dirname(os.path.abspath(__file__)); MODELS=json.load(open(HERE+'/../village/models.json'))
L_=lambda x,y:(VC[0]+x,VC[1]+y)
SQ_R=15.                                          # радиус утоптанной площади
# дорожки: (ломаная относительно середины, полуширина)
PATHS=[([(3,90),(1,60),(0,16)],3.0),([(0,10),(-3,-10),(-4.4,-20)],1.7),([(-8,-4),(-17,-9),(-21,-10.5)],1.5),([(9,-4),(16,-7),(20,-8)],2.0),([(9,8),(18,14),(22.5,17)],1.5),([(-9,6),(-17,12),(-22,13)],1.6),([(3,-10),(9,-19),(12.5,-24)],1.5),([(-14,-12),(-30,-24),(-41,-27)],1.2),([(0,43),(-9,41),(-14,40)],1.4),([(0,48),(9,46),(15,45)],1.4),([(0,58),(-14,58),(-28,59)],1.7),([(17,-2),(32,2),(42,6)],1.8),([(2,34),(20,34),(36,36)],2.2),([(-12,4),(-34,3),(-46,4)],1.4)]
# дома: модель, где, куда фасад (град, 0 — на юг, 90 — на восток)
HOUSES_=[('smithy',(25.5,-9.5),-104),('izba',(28.5,18.5),-80),('workshop',(-27.5,14),94),('tower',(15.5,-30.5),-158),('cabin',(-18.5,40.5),88),('izba_b',(20.5,45.5),-92),('izba_b',(-46.5,-31),118),('hayshed',(46,-34),-140)]
HOMES_=[('village_tavern',(-5.5,-27.5),176),('village_cottage',(-26.5,-12.5),110)]
STEAM=((16.5,3.5),62)
SMOKE=dict(village_tavern=[(-3.6,1.7,10.7),(4.2,-.9,10.2)],village_cottage=[(1.9,1.2,7.3)],smithy=[(-2.6,2.2,7.1)],izba=[(1.35,1.5,6.9)],izba_b=[(1.35,1.5,6.9)],workshop=[(-4.2,-1.4,4.5)],tower=[(1.2,1.4,10.4)],cabin=[(-1.4,.6,8.1)],mill=[(-1.6,.9,7.7)])
def creek_at(x):
    """середина ручья при данном x (мир)"""
    k=np.argmin(abs(CREEK[:,0]-x)); return float(CREEK[k][1])
MILL_X=-31.; _my=creek_at(VC[0]+MILL_X)-VC[1]
MILL_AT=((MILL_X,_my-5.0),90)
BIG=[('tree_a',(-34.5,-18.5),20,1.),('tree_c',(3.5,-46),70,1.),('tree_b',(40,-20),0,1.1),('tree_b',(-47,-8),120,1.05),('tree_a',(35,62),200,.95),('tree_c',(-66,-48),10,1.),('tree_a',(63,-44),90,1.1),('tree_b',(-22,-56),40,1.15),('tree_b',(28,-54),140,1.2),('tree_a',(-13.5,92),250,.9),('tree_b',(58,22),310,1.)]
WHEEL_AT=(62,-127)      # старое колесо на холме за деревней: видно ещё с дороги
def rot(x,y,a): a=math.radians(a); return x*math.cos(a)-y*math.sin(a),x*math.sin(a)+y*math.cos(a)
def spots():
    """круги, где ни деревьев, ни травы: (x, y, радиус) в мире"""
    o=[]
    for n,(x,y),a in HOUSES_+HOMES_+[('mill',*MILL_AT)]: o.append((*L_(x,y),{'village_tavern':7.2,'smithy':5.8,'hayshed':3.6}.get(n,4.6)))
    o+=[(*L_(*STEAM[0]),5.2),(*L_(51,9),8.6),(*L_(44,37),8),(*L_(*WHEEL_AT),19)]; return o
def path_d(x,y):
    """расстояние до края утоптанного (меньше нуля — на нём), мир"""
    X,Y=np.asarray(x,float)-VC[0],np.asarray(y,float)-VC[1]; d=np.hypot(X,Y)-SQ_R
    for P,w in PATHS: d=np.minimum(d,dist(np.array(P,float),X,Y)[0]-w)
    return np.minimum(d,np.hypot(X-44,Y-37)-6.)
def plaza_parts():
    """утоптанная земля деревни мелкими гранями поверх лугов: {квадрат: MB}"""
    out={}; g=np.random.default_rng(77); h=.85; i0,i1=int(-60/h),int(60/h); I,J=np.meshgrid(np.arange(i0,i1+1),np.arange(i0,int(66/h)+1)); jit=lambda s:(_h(I+500,J+500,s)-.5)*.5*h
    X=I*h+jit(1)+VC[0]; Y=J*h+jit(2)+VC[1]; D=path_d(X,Y)+.8*(fbm(X/1.9,Y/1.9,5,2)-.5)*2; Z=np.full(X.shape,VZ0)
    A,B,DK,ED=[hexc(c) for c in('#8a6c4c','#ab8a5e','#6f543a','#6d7a3c')]
    for a in range(X.shape[0]-1):
        for b in range(X.shape[1]-1):
            q=[(a,b),(a,b+1),(a+1,b+1),(a+1,b)]
            if min(D[k] for k in q)>.25: continue
            for t in(((0,1,2),(0,2,3)) if (a+b)%2 else ((0,1,3),(1,2,3))):
                k=[q[i] for i in t]; d=np.array([D[c] for c in k])
                if d.min()>.25: continue
                P=np.array([(X[c],Y[c],Z[c]+(.045 if D[c]<0 else max(-.25,.045-.5*D[c]))) for c in k]); m=P.mean(0); u=float(fbm(np.array([m[0]/3.1]),np.array([m[1]/3.1]),8,2)[0]); c=A*(1-u)+B*u
                if d.max()>-.3: c=c*.5+ED*.5
                r=math.hypot(m[0]-VC[0],m[1]-VC[1]);                      # колеи кругом по площади
                if abs(abs(r-9.8)-.95)<.28: c=c*.72+DK*.2
                out.setdefault((int(m[0]//CH),int(m[1]//CH)),MB()).raw(P,[(0,1,2)],[c*g.uniform(.92,1.08)])
    return out
def dirt_road():
    """просёлок: две колеи, трава посередине, камешки. {квадрат: MB}"""
    out={}; g=np.random.default_rng(41); Q,s=resample(VIL,VZ,False,1.6); keep=s<VD[-1]-1; Q,s=Q[keep],s[keep]; P=Q[:,:2]; n=len(P); D=np.gradient(P,axis=0); D/=np.linalg.norm(D,axis=1)[:,None]; N=np.stack([-D[:,1],D[:,0]],1); br=ss(9,6.2,abs(s-BRIDGE))
    A,B,RUT,GR,ED=[hexc(c) for c in('#8f7152','#a98a62','#6b523b','#6f7d3e','#5f7a38')]
    C=[(-4.6,-.50,1),(-3.0,-.05,1),(-2.35,.015,0),(-1.35,.0,0),(-1.0,-.045,0),(-.65,.005,0),(0,.035,0),(.65,.005,0),(1.0,-.045,0),(1.35,.0,0),(2.35,.015,0),(3.0,-.05,1),(4.6,-.50,1)]; R_=[]
    for o,z,e in C:
        k=np.where(br>0,np.clip(o,-2.05,2.05)*br+o*(1-br),o); R_.append(np.c_[P+N*(k+g.uniform(-1,1,n)*(.28 if e else .07)*(1-br))[:,None],Q[:,2]+.02+z*(1-br)])
    big=fbm(P[:,0]/11,P[:,1]/11,63,3); m=len(C)-1
    dl,_=dist(LOOP,P[:,0],P[:,1],True)
    for i in range(n-1):
        if dl[i]<2.5: continue
        b=out.setdefault((int(P[i][0]//CH),int(P[i][1]//CH)),MB())
        for a in range(m):
            e=min(a,m-1-a); u=np.clip(big[i]*1.4-.2+g.uniform(-.15,.15),0,1); c=A*(1-u)+B*u
            if e==0: c=ED
            elif e==1: c=c*.45+ED*.55 if g.random()<.6 else c*.8
            elif e==3 or e==4: c=c*.55+RUT*.45
            elif e==5 and big[i]>.42 and br[i]==0: c=c*.4+GR*.6
            b.raw([R_[a][i],R_[a+1][i],R_[a+1][i+1],R_[a][i+1]][::-1],[(0,1,2,3)],[c*g.uniform(.93,1.07)])
        if g.random()<.5 and br[i]==0:
            o=g.choice((-1,1))*g.uniform(2.2,3.4); q=P[i]+N[i]*o; b.ico((q[0],q[1],Q[i][2]-.03),g.uniform(.07,.17),'#8c8078',1,.25,(1.2,1,.7))
    return out
def creek_parts():
    """вода ручья и камни по берегам: {квадрат: (вода, камни)}"""
    out={}; g=np.random.default_rng(43); n=len(CREEK); D=np.gradient(CREEK,axis=0); D/=np.linalg.norm(D,axis=1)[:,None]; N=np.stack([-D[:,1],D[:,0]],1); _,w,z=creek(CREEK[:,0],CREEK[:,1]); W=w+1.6
    get=lambda p:out.setdefault((int(p[0]//CH),int(p[1]//CH)),(MB(),MB()))
    for i in range(1,n-2):
        for a,b in((-1,-.4),(-.4,.4),(.4,1)): q=[(*(CREEK[i]+N[i]*W[i]*a),z[i]),(*(CREEK[i]+N[i]*W[i]*b),z[i]),(*(CREEK[i+1]+N[i+1]*W[i+1]*b),z[i+1]),(*(CREEK[i+1]+N[i+1]*W[i+1]*a),z[i+1])]; get(CREEK[i])[0].quad(q[::-1],'#2f7288',j=.03)
        for s in(-1,1):
            if g.random()<.62: p=CREEK[i]+N[i]*s*(w[i]+g.uniform(.2,1.6))+D[i]*g.uniform(-1,1); get(p)[1].ico((p[0],p[1],h1(*p)+.02),g.uniform(.18,.55),('#8c7f78','#7b726c','#9a8d80')[g.integers(3)],1,.25,(1.2,1,.7),flat=-.4)
    for e in(0,n-1):                                 # истоки: россыпь валунов
        for _ in range(16): p=CREEK[e]+g.normal(0,2.6,2); get(p)[1].ico((p[0],p[1],h1(*p)+.2),g.uniform(.5,1.5),('#8c7f78','#7b726c','#6d7a4a')[g.integers(3)],2,.25,(1.2,1,.8),flat=-.4)
    return out
def ground_tint(cx,cy,col):
    """земля вокруг просёлка и деревни: лесная подстилка, мягкая зелень без ядовитости"""
    m=(cx<-150)&(cy<-60)
    if not m.any(): return col
    d=vil_near(cx,cy); r=np.hypot(cx-VC[0],cy-VC[1]); k=fbm(cx/17,cy/17,71,3)[:,None]; soft=c_('#466f2c')*(1-k)+c_('#7b9038')*k; w=(np.maximum(ss(190,90,r),.75*ss(60,14,d))*m)[:,None]; steep=(col[:,0]>col[:,1])[:,None]; col=np.where(steep,col,col*(1-w)+soft*w)
    q=(ss(6.5,3.4,d+1.4*(fbm(cx/5,cy/5,33,2)-.5)*2)*.6*m)[:,None]; col=col*(1-q)+c_('#7d6a42')*q; dc,wc,_=creek(cx,cy); q=(ss(wc+2.6,wc+.4,dc)*m*.8)[:,None]; return col*(1-q)+c_('#7a6a50')*q
def skirt(i,j,b,keys):
    """край карты: юбка вниз, чтобы под землю не было видно"""
    n=24; u=np.arange(n+1)
    for di,dj,gx,gy in((-1,0,i*n+0*u,j*n+u),(1,0,i*n+n+0*u,j*n+u),(0,-1,i*n+u,j*n+0*u),(0,1,i*n+u,j*n+n+0*u)):
        if (i+di,j+dj) in keys: continue
        P=node_xyz(gx,gy); F=[]; C=[]; V_=np.r_[P,P-np.array((0,0,9.))]
        for a in range(n): F+=[(a,a+1,n+2+a,n+1+a),(a,n+1+a,n+2+a,a+1)]; C+=[hexc('#5f7a38')]*2
        b.raw(V_,F,C)
def patch_far(P,F,keys):
    """дальняя земля вокруг новых квадратов: крупные грани убрать, вписать мелкие ровно по краю карты"""
    from mathutils.geometry import delaunay_2d_cdt
    from mathutils import Vector
    lo=lambda x,y:np.min([np.hypot(np.maximum(abs(x-i*CH-32)-32,0),np.maximum(abs(y-j*CH-32)-32,0)) for i,j in VKEYS],axis=0); near=lo(P[:,0],P[:,1])<95; rm=near[F].any(1); hole=F[rm]; F=F[~rm]
    # край дыры: рёбра убранных граней, у которых сосед остался или грани нет
    E={}
    for t in hole:
        for a,b in((t[0],t[1]),(t[1],t[2]),(t[2],t[0])): k=(min(a,b),max(a,b)); E[k]=E.get(k,0)+1
    rim=[k for k,c in E.items() if c==1]; ids={}; V2=[]; Z=[]; ed=[]
    def vid(key,x,y,z):
        if key not in ids: ids[key]=len(V2); V2.append(Vector((x,y))); Z.append(z)
        return ids[key]
    for a,b in rim: ed.append((vid(('f',a),*P[a]),vid(('f',b),*P[b])))
    n=24; full=lambda i,j:(i,j) in keys
    for i,j in keys:                                 # край карты точка в точку
        for di,dj,A,B in((-1,0,(0,0),(0,1)),(1,0,(1,0),(0,1)),(0,-1,(0,0),(1,0)),(0,1,(0,1),(1,0))):
            if full(i+di,j+dj): continue
            gx=(i+A[0])*n+B[0]*np.arange(n+1); gy=(j+A[1])*n+B[1]*np.arange(n+1); Q=node_xyz(gx,gy)
            if lo(Q[:,0],Q[:,1]).min()>95: continue
            v=[vid(('m',int(gx[k]),int(gy[k])),*Q[k]) for k in range(n+1)]; ed+=list(zip(v,v[1:]))
    # точки внутри: чем дальше от карты, тем реже
    g=np.random.default_rng(6); x0,x1,y0,y1=P[hole].reshape(-1,3)[:,0].min(),P[hole].reshape(-1,3)[:,0].max(),P[hole].reshape(-1,3)[:,1].min(),P[hole].reshape(-1,3)[:,1].max(); T_=P[hole][:,:,:2]; cen=T_.mean(1); kd=cKDTree(cen)
    def inhole(X):
        idx=kd.query(X,8)[1]; ok=np.zeros(len(X),bool)
        for k in range(8):
            t=T_[idx[:,k]]; s=[(t[:,(c+1)%3,0]-t[:,c,0])*(X[:,1]-t[:,c,1])-(t[:,(c+1)%3,1]-t[:,c,1])*(X[:,0]-t[:,c,0]) for c in range(3)]; ok|=(np.all([q>=0 for q in s],0)|np.all([q<=0 for q in s],0))
        return ok
    onmap=lambda X:np.array([full(int(a//CH),int(b//CH)) for a,b in X])
    for st,d0,d1 in((7,4,24),(13,24,60),(22,60,200)):
        gx,gy=np.meshgrid(np.arange(x0,x1,st),np.arange(y0,y1,st)); X=np.stack([gx.ravel(),gy.ravel()],1)+g.uniform(-.3,.3,(gx.size,2))*st; d=lo(*X.T); X=X[(d>=d0)&(d<d1)]; X=X[~onmap(X)]; X=X[inhole(X)]
        for (x,y),z in zip(X,H(*X.T)): vid(('i',x,y),x,y,float(z))
    v,_,f,ov,_,_=delaunay_2d_cdt(V2,ed,[],0,1e-4); v=np.array([tuple(q) for q in v]); src=[o[0] if o else None for o in ov]; z=np.array([Z[s] if s is not None else 0. for s in src]); bad=[k for k,s in enumerate(src) if s is None]
    if bad: z[bad]=H(*v[bad].T)
    f=np.array(f); c=v[f].mean(1); ok=inhole(c)&~onmap(c); f=f[ok]; m=len(P); print('дальняя земля: убрано',len(hole),'вписано',len(f),'точек без хозяина',len(bad)); return np.r_[P,np.c_[v,z]],np.r_[F,f+m]
def forest():
    """лес вдоль просёлка и вокруг деревни"""
    g=np.random.default_rng(91); K=sorted(VKEYS); n=250*len(K); k=g.integers(0,len(K),n); x=np.array([K[i][0] for i in k])*CH+g.uniform(0,CH,n); y=np.array([K[i][1] for i in k])*CH+g.uniform(0,CH,n); z=H(x,y); sl=np.hypot(H(x+3,y)-z,H(x,y+3)-z)/3; d=vil_near(x,y); rx,ry=x-VC[0],y-VC[1]; r=np.hypot(rx,ry); e=np.hypot(rx/70,(ry+4)/74); m=fbm(x/85,y/85,131,3)
    thick=np.clip(.10+.9*ss(.44,.62,m)+.55*ss(230,120,r),0,1)*ss(7.5,16,d)*.52; ok=(g.random(n)<thick)&(d>7.8)&(e>1.02)&(sl<.7)&(z>FL+2.6); dc,wc,_=creek(x,y); ok&=dc>wc+3.
    az=np.degrees(np.arctan2(rx,ry)); s=np.where(r<240,g.uniform(9,15.5,n),g.uniform(7,12.5,n)); open_=(abs(az-10.6)<24)&(r<330)&(ry>60); ok&=~(open_&(z+s>VZ0+3.5)); ok&=~((rx>-45)&(rx<118)&(ry>58)&(ry<128))
    for a,b,c in spots()+[(*L_(*p),7.) for _,p,_,_ in BIG]: ok&=np.hypot(x-a,y-b)>c+2
    i=np.flatnonzero(ok)[:3000]; q=fbm(x/120,y/120,141,2); out=[]
    for a in i:
        u=g.random(3); far=r[a]>260; kind='fir' if (q[a]<.47 and u[0]<.85) or u[0]<.18 else ('aut' if u[1]<.24 else 'pink' if u[1]>.965 else 'oak'); out.append((kind,x[a],y[a],z[a]-.3,g.uniform(0,6.3),s[a]*(1 if kind=='fir' else .9),g.uniform(.72,1.12)))
    return out
def place(item,fire,smoke):
    """всё, что рисует сама карта: лес, трава, костры, дымы. item(имя, x, y, z, поворот, размер, оттенок)"""
    T_=forest(); print('деревья у деревни',len(T_)); [item(*t) for t in T_]; g=np.random.default_rng(93); S_=spots(); n=0
    fire(*L_(0,0),VZ0+.05,1.05,280); smoke(*L_(0,0),VZ0+1.1,8,.8); fire(*L_(44,37),h1(*L_(44,37))+.05,.8,150); smoke(*L_(44,37),h1(*L_(44,37))+1,6,.6)
    for x0,y0,r in((0,0,.95),(44,37,.8)):
        for i in range(9): a=i*.698; p=L_(x0+r*math.cos(a),y0+r*math.sin(a)); item('rock',*p,h1(*p)-.02,a*3,.24,.9)
    for name,(x,y),a in HOUSES_+HOMES_+[('mill',*MILL_AT)]:
        for sx,sy,sz in SMOKE.get(name,()): q=rot(sx,sy,a); smoke(*L_(x+q[0],y+q[1]),VZ0+sz,9,.7)
    X=np.c_[g.normal(0,38,4200),g.normal(0,38,4200)]; X=X[np.hypot(X[:,0]/84,X[:,1]/84)<1]; W=X+np.array(VC); pd=path_d(*W.T); dc,wc,_=creek(*W.T); dv=vil_near(*W.T); Z=H(*W.T)
    for (x,y),p,c,w,v,z in zip(W,pd,dc,wc,dv,Z):
        if p<.15 or c<w+.6 or v<3.1 or any(math.hypot(x-a,y-b)<r for a,b,r in S_): continue
        if -70<x-VC[0]<-49 and 3<y-VC[1]<30: continue
        u=g.random()
        if p>5 and u>.62: continue
        k='bush' if u<.025 else 'rock' if u<.035 else f'tuft_{g.integers(0,3)}'; item(k,x,y,z,g.uniform(0,6.3),g.uniform(.5,1.0) if k in('rock','bush') else g.uniform(.7,1.1),g.uniform(.7,1.0)); n+=1
    Q,s=resample(VIL,VZ,False,1.); D=np.gradient(Q[:,:2],axis=0); D/=np.linalg.norm(D,axis=1)[:,None]
    for i in range(12,len(Q)-30):                    # обочина просёлка
        for sd in(1,-1):
            if g.random()>.62: continue
            o=3.4+abs(g.normal(0,4.5)); p=Q[i,:2]+np.array((D[i][1],-D[i][0]))*sd*o+g.normal(0,.6,2); c,w,_=creek(p[:1],p[1:])
            if vil_near(p[:1],p[1:])[0]<3.0 or c[0]<w[0]+.6 or dist(LOOP,p[:1],p[1:],True)[0][0]<5 or math.hypot(p[0]-VC[0],p[1]-VC[1])<62: continue
            u=g.random(); k='rock' if u<.035 else 'bush' if u<.11 else f'tuft_{g.integers(0,3)}'; item(k,*p,h1(*p),g.uniform(0,6.3),g.uniform(.4,1.2) if k in('rock','bush') else g.uniform(.8,1.2),g.uniform(.78,1.08)); n+=1
    print('трава у деревни',n)
def scene():
    """что стоит в деревне из набора tools/village: [(модель, x, y, z, поворот, размер)]"""
    g=random.Random(5); o=[]; zz=lambda x,y:h1(*L_(x,y)); put=lambda n,x,y,a=0,s=1,dz=0:o.append((n,*L_(x,y),zz(x,y)+dz,a,s))
    for n,(x,y),a in HOUSES_: put(n,x,y,a)
    (x,y),a=MILL_AT; put('mill',x,y,a); wz=VZ0-1.6+1.75; o.append(('mill_wheel',*L_(x,_my),wz,a,1))
    for n,(x,y),a,s in BIG: put(n,x,y,a,s,-.1)
    k=int(np.argmin(abs(VD-BRIDGE))); d=VIL[k+1]-VIL[k-1]; o.append(('bridge',VIL[k][0],VIL[k][1],VZ0+.055,math.degrees(math.atan2(d[1],d[0]))+90,1)); put('gate_arch',1.2,61,1); put('great_wheel',*WHEEL_AT,212,1.7,-1.4)
    # указатель на развилке: слева, перед самым съездом, лицом к тому, кто едет от поляны
    k=int(np.searchsorted(VD,9)); d=VIL[k+2]-VIL[k-2]; d/=np.linalg.norm(d); q=VIL[k]+np.array((-d[1],d[0]))*5.8; o.append(('signpost',q[0],q[1],h1(*q),math.degrees(math.atan2(d[1],d[0]))-58,1.45))
    line=lambda P:[(np.array(a,float)+(np.array(b,float)-a)*(i+.5)/m,math.degrees(math.atan2(b[1]-a[1],b[0]-a[0])),math.dist(a,b)/m/3) for a,b in zip(P,P[1:]) for m in[max(1,round(math.dist(a,b)/3))] for i in range(m)]
    for P in([(6.0,58),(6.0,52)],[(-4.2,56.5),(-5.4,46)],[(24,27.5),(35.5,27),(36,12)],[(24.2,27.3),(24.3,21.2)],[(-32,-3.5),(-20.5,-4)],[(-20.2,-4),(-19.4,-7)],[(-19.8,-13.6),(-19.4,-20),(-23,-22.5)],[(-49,2.5),(-71,2.5),(-71,30.5),(-49,30.5),(-49,8)],[(14,51),(14,40),(17,38.3)],[(-13.6,46.5),(-13.6,43)],[(-13.6,38),(-13.6,33.5),(-20,33)]):
        for p,a,s in line(P): put('fence',p[0],p[1],a,s)
    for x,y,a in((-5.4,66,0),(6.6,48,180),(-4.6,35,0),(5.0,24,180),(-13.2,9.5,-40),(12.5,-13,130),(-15,-14.5,40),(33,3.5,180),(-33,53,90),(30,33.5,90),(4.5,-15.5,100)): put('lantern_post',x,y,a)
    for i in(0,1,2,3,4,5,7,8,9,10,11): a=i*30+90; put('palisade',51,9,a+0)           # проход — к площади
    put('dummy',52.5,11.5,-60); put('dummy',50,5.5,-120); put('dummy',55,7.5,-90)
    for x,y,a,s in((40.5,43.5,200,1),(49.5,42,140,1),(50.5,33,60,.95)): put('wagon',x,y,a,s)
    put('tent',38.5,31.5,150); put('goods',36.8,38.5,40); put('woodpile',47.5,30.8,12)
    for r,x0,y0,A in((2.25,0,0,(70,142,214,286)),(2.0,44,37,(20,130,250))):
        for a in A: b=math.radians(a); put('log_seat',x0+r*math.cos(b),y0+r*math.sin(b),a+90)
    put('well',-14.8,-10.6,35); put('market',-10.8,17.5,65); put('market',7.6,20.2,-120); put('cart',16.2,-8.2,205); put('cart',-9.5,30,80)
    put('garden',30.2,9.3,8); put('garden',-23.5,28.5,95); put('garden',-37,-27.5,28); 
    put('goods',-20.4,5.8,100); put('goods',18.2,-16.8,-100); put('goods',6.6,-22.4,170); put('goods',4.8,63.5,95); put('woodpile',34.2,-4.5,80); put('woodpile',-22.2,-21.5,20); put('woodpile',24.8,39.6,0)
    for x,y,s in((-54,-14,1),(-59,-9,.85),(-52,-20,.9),(40,-39,1),(51,-27,.9),(42,-43,.8)): put('haystack',x,y,g.uniform(0,360),s)
    for i in range(10):
        for j in range(13): put('wheat',-69.5+2*i+g.uniform(-.2,.2),4.8+2*j+g.uniform(-.2,.2),g.choice((0,90,180,270)),g.uniform(.95,1.15))
    for x,y,s in((-40,-14,1.1),(-31,-24,.8),(9,-41,1.2),(-1,-50,1.),(45,-14,1.1),(9.5,69,1.),(-8,71,.9),(-20,66,1.1),(36,57,1.2),(24,60,.8),(-60,-40,1.5),(64,-12,1.4),(60,40,1.3),(-52,45,1.4),(-70,-12,1.2),(-9,88,1.),(13,92,1.2)): put('boulder',x,y,g.uniform(0,360),s,-.05)
    big=[(p,.0) for _,p,_,_ in BIG]
    for (x,y),_ in big:
        for i in range(7): a=g.uniform(0,6.3); r=g.uniform(2.8,5.4); X,Y=x+r*math.cos(a),y+r*math.sin(a); path_d(*np.array(L_(X,Y))[:,None])[0]>.4 and not any(math.hypot(L_(X,Y)[0]-a_,L_(X,Y)[1]-b_)<c_ for a_,b_,c_ in spots()) and vil_near(*np.array(L_(X,Y))[:,None])[0]>4 and put(g.choice(('fern','fern','mushrooms','fern','flowers')),X,Y,g.uniform(0,360),g.uniform(.8,1.3))
    for x,y in((-15.5,-18.5),(-20.8,-8),(-31.5,-7),(24.2,24),(34.4,16),(-3.6,-17.8),(3.2,-18.4),(19.2,38.6),(-14.8,35),(-14.6,45),(6.2,59),(-5.2,60),(-22.6,20.4),(7.8,-24.5),(-9,-17.2),(28,25),(31,25.6),(-37,-35),(-41,-24),(13,33),(-6.6,43),(6.2,43)): put('flowers',x,y,g.uniform(0,360),g.uniform(.9,1.4))
    for i in range(5): put('stepping',*(np.array((-21.6,-11.0))+np.array((.9,.33))*(-.6+2.1*i)),20-90,1,.05) if i<2 else 0
    put('cat',-1.05,-22.45,30,1,.40); tav=HOMES_[0]; q=rot(-.95,-4.3,tav[2]); o[-1]=('cat',*L_(tav[1][0]+q[0],tav[1][1]+q[1]),VZ0+.37,tav[2]+30,1)
    for (a,b,z) in(((-15.2,9.7),(-8.0,6.5),4.0),): pass
    # гирлянды над площадью: между столбами и домами
    for (x0,y0),(x1,y1),z in(((-4.6,35),(5.0,24),4.2),((-20.6,-5.6),(-13.2,1.5),3.9)):
        m=((x0+x1)/2,(y0+y1)/2); put('garland',*m,math.degrees(math.atan2(y1-y0,x1-x0)),math.dist((x0,y0),(x1,y1))/8,z) if False else None
    return o
r3=lambda v:round(float(v),3)
P3=lambda x,y,z:f'({r3(x)}, {r3(z)}, {r3(-y)})'
def lights():
    o=[]; 
    def at(n,x,y,z,a,s=1):
        for p,c,w,rg,sh in MODELS[n]['lamps']: q=rot(p[0]*s,p[1]*s,a); o.append((x+q[0],y+q[1],z+p[2]*s,c,w,rg,sh))
    W=(1,.66,.32)
    for n,x,y,z,a,s in scene():
        at(n,x,y,z,a,s)
        if n=='lantern_post': q=rot(.66,0,a); o.append((x+q[0],y+q[1],z+2.2,W,34000,10.5,False))
        if n=='signpost': q=rot(-.6,-1.5,a); o.append((x+q[0],y+q[1],z+3.0,W,42000,11,False))
        if n=='gate_arch': o+=[(x+t*3.6,y-.3,z+2.7,W,26000,9,False) for t in(-1,1)]
        if n=='bridge': q=rot(0,-5.2,a); o.append((x+q[0],y+q[1],z+2.4,W,30000,10,False))
        if n in('izba','izba_b','cabin','tower','mill','workshop'): q=rot({'cabin':.3,'mill':.95,'workshop':.45,'tower':.35}.get(n,.25),-4.0 if n!='tower' else -3.0,a); o.append((x+q[0],y+q[1],z+2.3,W,15000,6.5,False))
    for n,(x,y),a in HOMES_: q=rot({'village_tavern':-1.6}.get(n,1.),-4.6 if n=='village_tavern' else -3.7,a); o.append((*L_(x+q[0],y+q[1]),VZ0+2.5,W,24000,8,False))
    return o
def village_ron():
    b=lambda v:'['+', '.join(f'(({c[0]}, {c[2]}, {r3(-c[1])}), ({s[0]}, {s[2]}, {s[1]}), {a})' for c,s,a in v)+']'
    S_=scene(); used=sorted({s[0] for s in S_}); (sx,sy),sa=STEAM
    seats=[f'(key: "log{i+1}", label: "Сесть у костра", kind: Sit, at: {P3(x,y,z)}, eye: {P3(x,y,z+1.22)}, yaw: {r3((math.degrees(math.atan2(c[1]-y,c[0]-x))-90+180)%360-180)}, pitch: -10, exit: {P3(x+(x-c[0])*.42,y+(y-c[1])*.42,z)}, reach: 1.3)' for i,(n,x,y,z,a,s) in enumerate(q for q in S_ if q[0]=='log_seat') for c in[min((L_(0,0),L_(44,37)),key=lambda c:math.hypot(c[0]-x,c[1]-y))]]
    return ('// Собрано tools/world/build.py (расстановка в tools/world/village.py, модели в tools/village). Оси Bevy, метры.\nVillage(\n    model: "homes/village/village.glb",\n    // модель: насколько близко видна подробная, есть ли вид издали, коробки (середина, размер, поворот)\n    kinds: {\n'
        +''.join(f'        "{n}": (near: {r3(NEAR.get(n,46))}, boxes: {b(MODELS[n]["boxes"])}),\n' for n in used)+'    },\n    // модель, где, поворот (градусы), размер\n    place: [\n'+''.join(f'        ("{n}", {P3(x,y,z)}, {r3(a%360)}, {r3(s)}),\n' for n,x,y,z,a,s in S_)
        +'    ],\n    homes: [\n'+''.join(f'        (home: "{n}", at: {P3(*L_(x,y),VZ0)}, yaw: {a}),\n' for n,(x,y),a in HOMES_)+f'        (home: "steam", at: {P3(*L_(sx,sy),VZ0+.05)}, yaw: {sa}),   // паровая повозка\n    ],\n    items: [(model: "pad_steam", at: {P3(*L_(sx,sy),VZ0+.05)}, yaw: {sa})],\n    seats: [\n'+''.join(f'        {s},\n' for s in seats)
        +'    ],\n    lights: [\n'+''.join(f'        (at: {P3(x,y,z)}, color: ({c[0]}, {c[1]}, {c[2]}), power: {w}, range: {rg}, shadow: {str(bool(sh)).lower()}),\n' for x,y,z,c,w,rg,sh in lights())+'    ],\n)\n')
NEAR=dict(great_wheel=120,fern=38,mushrooms=22,flowers=34,wheat=26,stepping=30,cat=20,fence=34,log_seat=34,palisade=38,dummy=34,boulder=40,woodpile=34,goods=30,garden=30,cart=36,wagon=42,lantern_post=42,garland=40,tree_a=58,tree_b=58,tree_c=62,mill_wheel=44,bridge=48,gate_arch=52,signpost=60,haystack=60,market=36,well=36,tent=40)
def home_ron(n):
    """дом, куда можно зайти: assets/homes/<имя>.ron"""
    M=MODELS[n]; v=lambda p:f'({p[0]}, {p[2]}, {r3(-p[1])})'; h=M['hinge']; w,_,dh=M['door']; box=[b for b in M['boxes'] if abs(b[2])<.1]; t={'village_tavern':('Таверна',(10.1,7.1)),'village_cottage':('Домик под соломой',(6.7,5.5))}[n]; z=h[2]
    return (f'// Собрано tools/world/build.py из tools/village. Оси Bevy: +X вправо, +Y вверх, фасад смотрит на +Z.\n(\n    name: "{n}",\n    title: "{t[0]}",\n    shell: "{n}",\n    drives: false,\n    room: [((0, {r3(z+1.4)}, 0), ({t[1][0]}, 2.8, {t[1][1]}))],\n    doors: [\n        (node: "door", label: "дверь", hinge: {v(h)}, leaf: ({r3(-w/2)}, {r3(dh/2)}, 0), size: ({r3(w-.04)}, {r3(dh-.04)}, 0.06), angle: 1.9),\n    ],\n    seats: [\n'
        +''.join(f'        (key: "{k}", label: "{l}", kind: {q}, at: {v(a)}, eye: {v(e)}, yaw: {y}, pitch: {p}, exit: {v(x)}, reach: {rg}),\n' for k,l,q,a,e,y,p,x,rg in M['seats'])+'    ],\n    lights: [\n'+''.join(f'        (at: {v(p)}, color: ({c[0]}, {c[1]}, {c[2]}), power: {pw}, range: {rg}, shadow: {str(bool(sh)).lower()}),\n' for p,c,pw,rg,sh in M['lamps'])+'    ],\n    colliders: [\n'+''.join(f'        ({v(c)}, ({s[0]}, {s[2]}, {s[1]})),\n' for c,s,_ in box)+'    ],\n)\n')
