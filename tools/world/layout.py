"""План карты: рельеф, река, дороги, места. Всё в метрах, оси Blender:
X вправо, Y вперёд (к колесу), Z вверх. Поляна у костра — начало координат,
долина на 45 м ниже. Высоту в любой точке даёт H(x, y)."""
from kit import *
from scipy.spatial import cKDTree
FL=-50.                       # уровень воды
CH=64                         # сторона квадрата карты
X0,X1,Y0,Y1=-320,256,-256,448 # карта, поделённая на квадраты
# --- линии
RIV=crom([(-230,40),(-120,95),(-70,165),(-62,260),(-6,370),(30,480),(6,610),(-60,760),(-62,940),(20,1120),(110,1320),(90,1650),(60,2100)],24)
LOOP_PTS=[(-14,-30),(-5,-62),(-3,-112),(26,-162),(84,-160),(112,-92),(84,-30),(70,32),(74,100),(88,160),(80,225),(69,282),(38,304),(8,284),(-3,240),(-8,196),(-30,150),(-70,78),(-148,26),(-222,-34),(-234,-108),(-168,-148),(-100,-116),(-54,-66)]
SPUR_PTS=[(69,282),(66,318),(98,390),(160,470),(188,580),(128,720),(72,860),(150,1010),(265,1150),(330,1330),(345,1500)]
def crom_loop(P,n):
    Q=[P[-1]]+P+[P[0],P[1]]; o=[]
    for i in range(1,len(Q)-2):
        a,b,c,d=[np.array(p,float) for p in Q[i-1:i+3]]
        for t in np.linspace(0,1,n,endpoint=False): o.append(.5*((2*b)+(-a+c)*t+(2*a-5*b+4*c-d)*t*t+(-a+3*b-3*c+d)*t**3))
    return np.array(o)
LN=16
LOOP=crom_loop(LOOP_PTS,LN); SPUR=crom(SPUR_PTS,24)
# --- места: центр, полуоси ровной площадки, поворот (град)
STATION=dict(c=(112,140),r=(21,27)); TOWN=dict(c=(66,292),r=(62,50)); CAMP=dict(c=(25,196),r=(30,25))
# --- поляна заставки
EDGE=[(3.0,-13),(2.7,-9),(2.5,-6.6),(3.1,-4.6),(2.9,-2.9),(3.7,-1.3),(4.0,.3),(3.75,1.7),(2.9,2.0),(1.9,1.4),(1.0,1.3),(.1,1.7),(-.7,3.2),(-1.6,4.9),(-5.5,6.6),(-9,7.0),(-13,7),(-19,7),(-22,-2),(-21,-13),(-19,-21),(-15,-25.4),(-11,-25.4),(-7,-24.5),(-2.5,-21.5),(1.2,-17)]
FIRE=(-1.35,-3.0); HOUSE=(-2.95,2.3,-26)   # костёр; автобус: место и поворот
# колея от кольцевой дороги через поляну к автобусу
TRACK=crom([(-13,5.6),(-7.0,4.25),(-2.95,2.3),(-.2,.95),(.95,-.1),(1.35,-1.5),(1.2,-3.6),(1.05,-5.5),(.6,-9.5),(-.4,-13.5),(-3.4,-18.2),(-8.0,-22.6),(-13.2,-28.6)],14)
def rut(x,y): return abs(float(np.min(np.hypot(TRACK[:,0]-x,TRACK[:,1]-y)))-.80)
def loc(x,y):
    """место относительно автобуса: вперёд, влево"""
    a=math.radians(HOUSE[2]); u,v=x-HOUSE[0],y-HOUSE[1]; return u*math.cos(a)+v*math.sin(a),-u*math.sin(a)+v*math.cos(a)
def gz(x,y):
    x=np.asarray(x,float);y=np.asarray(y,float); z=.16*(fbm(x/2.2,y/2.2,3,3)-.5)*2; f=ss(1.2,2.6,np.hypot(x-FIRE[0],y-FIRE[1])); z=z*(.25+.75*f)
    lx,ly=loc(x,y); q=np.maximum(np.maximum(abs(lx)-4.0,0),np.maximum(abs(ly+1.0)-2.5,0)); z=z*ss(0,1.0,q)   # под автобусом ровно
    z=z+.55*ss(1.7,3.1,x)*ss(-3.6,-.6,y)*ss(14,5,x); z=z+.35*ss(-7.6,-10.5,x); return z
# плато, на краю которого стоит поляна: впереди обрыв, сзади и сбоку склоны
PLATEAU=np.array([(-5,-24),(-5,-6),(-9,-1.5),(-19,-.5),(-42,2),(-75,-7),(-110,-14),(-128,-60),(-150,-130),(-130,-215),(-60,-240),(0,-205),(6,-120),(-1,-62)],float)
def dist(P,x,y,closed=False):
    """расстояние до ломаной и номер места на ней"""
    x=np.asarray(x,float);y=np.asarray(y,float); q=np.stack([x.ravel(),y.ravel()],1); b=np.full(len(q),1e9); t=np.zeros(len(q)); n=len(P)
    if n>60:   # частая ломаная: хватает двух отрезков у ближайшей вершины
        k=cKDTree(P).query(q)[1]
        for o in(-1,0):
            i=k+o; i=i%n if closed else np.clip(i,0,n-2); a=P[i]; d=P[(i+1)%n]-a; u=np.clip(((q-a)*d).sum(1)/((d*d).sum(1)+1e-12),0,1); e=np.hypot(*(q-a-u[:,None]*d).T); m=e<b; b[m]=e[m]; t[m]=(i+u)[m]
        return b.reshape(x.shape),t.reshape(x.shape)
    for i in range(n if closed else n-1):
        a=P[i];d=P[(i+1)%n]-a; u=np.clip(((q-a)@d)/(d@d+1e-12),0,1); e=np.hypot(*(q-a-u[:,None]*d).T); k=e<b; b[k]=e[k]; t[k]=i+u[k]
    return b.reshape(x.shape),t.reshape(x.shape)
def inside(P,x,y):
    x=np.asarray(x,float);y=np.asarray(y,float); c=np.zeros(x.shape,bool); P=np.asarray(P,float)
    for i in range(len(P)):
        (x0,y0),(x1,y1)=P[i],P[i-1]
        if y0==y1: continue
        c^=((y0>y)!=(y1>y))&(x<(x1-x0)*(y-y0)/(y1-y0)+x0)
    return c
def sdist(P,x,y): d,_=dist(np.asarray(P,float),x,y,True); return np.where(inside(P,x,y),d,-d)
def raw_h(x,y):
    """большой рельеф долины из заставки; сзади (за спиной камеры) — просто холмы"""
    r=np.hypot(x,y); az=np.degrees(np.arctan2(x,y))
    h=FL+7+16*(fbm(x/170,y/170,3)-.45)*(1+r/1400)+6*(fbm(x/45,y/45,8,3)-.5)
    back=ss(105,140,abs(az)); h=h+back*ss(330,900,r)*(20+150*fbm(x/500,y/500,15,4))
    m=ss(1500,2900,r)*ss(1,-14,az)*(1-back); h=h+m*(120+640*ridged(x/900+3,y/900,24,5)**1.4)
    m=ss(3300,5600,r); h=h+m*(70+330*ridged(x/1500,y/1500+7,31,4)**1.6)*(1-.72*np.exp(-((az-9)/8)**2))
    q=fbm(x/420+1.7,y/420+4.1,41,3)+.10*ss(21,34,az); m=ss(430,800,r)*ss(17.5,25,az)*(1-ss(3000,3800,r))*(1-back); c=ss(.50,.545,q)*.62+ss(.60,.635,q)*.38
    h=h+m*c*(120+60*fbm(x/300,y/300,51,2)+r*.035)
    return h+22*ss(-12,-24,az)*ss(200,420,r)*fbm(x/140,y/140,61,3)*(1-back)
def plateau(x,y):
    d=sdist(PLATEAU,x,y); w=6+125*ss(-16,-75,y); p=ss(-w,2,d); far=ss(18,90,np.hypot(np.asarray(x)+8,np.asarray(y)+4))
    top=gz(x,y)+far*(5*(fbm(np.asarray(x)/60,np.asarray(y)/60,19,3)-.42)+9*ss(-90,-200,y)); return p,top
def flat(o,x,y,k=1.45):
    e=np.hypot((np.asarray(x)-o['c'][0])/o['r'][0],(np.asarray(y)-o['c'][1])/o['r'][1]); return ss(k,1.0,e)
def base_h(x,y):
    p,top=plateau(x,y); h=raw_h(x,y)*(1-p)+top*p
    # озеро под солнцем и русло
    e=((np.asarray(x)-150)/520)**2+((np.asarray(y)-2250)/520)**2; h=h+(FL-4-h)*ss(1.25,.8,e+.25*(fbm(np.asarray(x)/200,np.asarray(y)/200,77,3)-.5))
    d,t=dist(RIV,x,y); W=15+t*.075+30*ss(230,288,t)+9*fbm(np.asarray(x)/30,np.asarray(y)/30,5,2); return h+(FL-4-h)*ss(W*1.7,W*.75,d)*(1-p)
# --- профиль дорог
def smooth(z,n,closed):
    z=z.copy()
    for _ in range(n):
        if closed: z=.25*np.roll(z,1)+.5*z+.25*np.roll(z,-1)
        else: z[1:-1]=.25*z[:-2]+.5*z[1:-1]+.25*z[2:]
    return z
def _loop_z():
    n=len(LOOP); s=np.r_[0,np.cumsum(np.hypot(*(np.roll(LOOP,-1,0)-LOOP).T))]; a,b=7*LN,18*LN+4   # между ними дорога идёт по дну долины
    v=np.maximum(smooth(base_h(LOOP[:,0],LOOP[:,1]),90,True),FL+4.5); z=v.copy()
    # площадки городка и заправки лежат на уровне дороги, сама дорога там почти ровная
    c=9*LN; e=13*LN; m=np.arange(n); k=ss(a,c-LN,m)*ss(b,e+3*LN,m); z=z*(1-k)+np.interp(m,[a,c,11*LN,e,b],[v[a],-43.2,-42.6,-43.4,v[b]])*k
    for i in range(n):
        if i<a: z[i]=(z[a])*s[i]/s[a]
        elif i>b: z[i]=z[b]*(1-(s[i]-s[b])/(s[n]-s[b]))
    return smooth(z,50,True)+.0
LZ=_loop_z(); SZ=np.maximum(smooth(base_h(SPUR[:,0],SPUR[:,1]),60,False),FL+2.5); _k=ss(60,0,np.arange(len(SZ))); SZ=SZ*(1-_k)+LZ[11*LN]*_k
LOOP_LEN=float(np.sum(np.hypot(*(np.roll(LOOP,-1,0)-LOOP).T)))
def zat(Z,t,closed): return np.interp(t,np.arange(len(Z)+(1 if closed else 0)),np.r_[Z,Z[0]] if closed else Z)
for o,i in((STATION,9*LN-4),(TOWN,11*LN),(CAMP,15*LN)): o['z']=float(LZ[i])-.02
def road_w(x,y,spur): r=np.hypot(x,y); return 2.9+(np.maximum(r-340,0)*.0062 if spur else r*0)
BED=.16                      # насколько полотно выше земли рядом
def H0(x,y,meadow=True):
    """земля долины без дальней деревни"""
    x=np.asarray(x,float);y=np.asarray(y,float); h=base_h(x,y)
    for o in(STATION,TOWN,CAMP): w=flat(o,x,y); h=h*(1-w)+o['z']*w
    d,t=dist(LOOP,x,y,True); p,_=plateau(x,y); steep=ss(.02,.2,p)*ss(.99,.9,p); q=26+10*steep; q=14+(q-14)*ss(28,45,np.hypot(x+8,y+4)); w=ss(q,8,d); h=h*(1-w)+(zat(LZ,t,True)-BED)*w
    d,t=dist(SPUR,x,y); w=ss(26,8,d); h=h*(1-w)+(zat(SZ,t,False)-BED-np.maximum(np.hypot(x,y)-340,0)*.0004)*w
    # под самой поляной земля чуть ниже: там своя подробная сетка
    if meadow: s=sdist(EDGE,x,y); h=np.where(s>0,np.minimum(h,gz(x,y)-1.4*ss(.4,3.,s)-.03),h)
    return h
# --- дальняя деревня: дорога от кольца через лес, ручей с мостом, ровная терраса
VC=(-1010.,-640.)                                                     # середина деревни
JUNC=20*LN+11                                                        # где просёлок уходит с кольца
VIL=crom([tuple(LOOP[JUNC]),(-222,-141),(-262,-163),(-330,-206),(-405,-200),(-462,-138),(-545,-100),(-640,-122),(-705,-192),(-790,-232),(-882,-206),(-970,-224),(-1052,-206),(-1128,-262),(-1146,-346),(-1098,-410),(-1030,-420),(-962,-424),(-908,-448),(-890,-494),(-924,-526),(-974,-524),(-1005,-548),(-1009,-592),(-1010,-624)],16)
VILLAGE=dict(c=VC,r=(78,84))
CREEK=crom([(-1130,-588),(-1106,-566),(-1066,-574),(-1034,-561),(-1006,-557),(-968,-565),(-930,-551),(-906,-556),(-884,-546)],12)
VD=np.r_[0,np.cumsum(np.hypot(*np.diff(VIL,axis=0).T))]              # метры от кольца
BRIDGE=float(VD[np.argmin(np.hypot(VIL[:,0]+1006,VIL[:,1]+557))])
def _vil_z():
    z0=H0(VIL[:,0],VIL[:,1]); d,t=dist(LOOP,VIL[:,0],VIL[:,1],True); lz=np.interp(t,np.arange(len(LZ)+1),np.r_[LZ,LZ[0]]); zv=VZ0
    fix=ss(34,9,d)*(VD<60); k1=ss(BRIDGE-40,BRIDGE-12,VD); s=np.arange(0,VD[-1],2.); z=np.interp(s,VD,z0); f=np.interp(s,VD,fix); l=np.interp(s,VD,lz); k=np.interp(s,VD,k1)
    for i in range(1500):
        z=smooth(z,1,False)
        if i%5==0: z=z*(1-f)+l*f; z=z*(1-k)+zv*k; z=np.maximum(z,l[0]-.085*s)
    z=z*(1-f)+l*f; z=smooth(z*(1-k)+zv*k,40,False); return np.interp(VD,s,z)
VZ0=float(np.mean(H0(np.array([VC[0]+a for a in(-40,0,40)]),np.array([VC[1]+a for a in(-20,0,20)]))))
VZ=_vil_z(); VILLAGE['z']=VZ0
def creek(x,y):
    """расстояние до ручья, ширина воды и её уровень"""
    d,t=dist(CREEK,x,y); n=len(CREEK)-1; w=1.7+.5*vn(np.asarray(t)*.35,np.asarray(t)*0,12)+5.2*np.exp(-((t-28)/5.5)**2); return d,w,VZ0-1.15-.5*(t/n)
def vil_near(x,y): d,_=dist(VIL,x,y); return d
def H(x,y,meadow=True):
    x=np.asarray(x,float);y=np.asarray(y,float); h=H0(x,y,meadow)
    if not np.any((x<-150)&(y<-60)): return h
    w=ss(1.75,1.0,np.hypot((x-VC[0])/VILLAGE['r'][0],(y-VC[1])/VILLAGE['r'][1])); h=h*(1-w)+VZ0*w
    d,t=dist(VIL,x,y); dl,_=dist(LOOP,x,y,True); w=ss(27,6.5,d)*ss(5.,12,dl); h=h*(1-w)+(np.interp(t,np.arange(len(VZ)),VZ)-BED*.6)*w
    d,w,z=creek(x,y); k=ss(w+3.4,w*.55,d); end=ss(.0,1.,np.minimum(np.hypot(x-CREEK[0][0],y-CREEK[0][1]),np.hypot(x-CREEK[-1][0],y-CREEK[-1][1]))/14); b=ss(26,9,d)*end; hh=h*(1-b)+VZ0*b; return hh*(1-k*end)+(z-.75)*k*end
VKEYS=set()                                                          # квадраты, которых раньше не было
for _i in range(-22,0):
    for _j in range(-16,2):
        if X0<=_i*CH<X1 and Y0<=_j*CH<Y1: continue
        _q=np.array([(_i*CH+a,_j*CH+b) for a in(0,32,64) for b in(0,32,64)],float); _d=np.min(np.hypot(np.maximum(abs(VIL[:,0]-_i*CH-32)-32,0),np.maximum(abs(VIL[:,1]-_j*CH-32)-32,0)))
        if _d<40 or np.hypot(max(abs(VC[0]-_i*CH-32)-32,0),max(abs(VC[1]+0-_j*CH-32)-32,0))<112: VKEYS.add((_i,_j))
def gm(x,y):
    """земля самой поляны; у края, где дальше ровное плато, сходится с картой без ступеньки"""
    x=np.asarray(x,float);y=np.asarray(y,float); p,_=plateau(x,y); k=ss(3,0,sdist(EDGE,x,y))*ss(.85,.97,p)
    if not np.any(k): return gz(x,y)
    return gz(x,y)*(1-k)+H(x,y,False)*k
def g1(x,y): return float(gm(np.array([x]),np.array([y]))[0])
def h1(x,y): return float(H(np.array([x]),np.array([y]))[0])
if __name__=='__main__':
    print('кольцо %.0f м'%LOOP_LEN,'высоты',LZ[::LN].round(1)); d=np.hypot(*(np.roll(LOOP,-1,0)-LOOP).T); print('уклон макс %.3f'%np.max(abs(np.roll(LZ,-1)-LZ)/d)); print(STATION,TOWN,CAMP)
    import sys
    from PIL import Image
    xs=np.arange(X0,X1,1.);ys=np.arange(Y1,Y0,-1.); x,y=np.meshgrid(xs,ys); h=H(x,y); gy,gx=np.gradient(h); sh=np.clip(.6+.5*(gx-gy)/np.sqrt(1+gx**2+gy**2),0,1.2); im=np.stack([90+h+60]*3,-1)*sh[...,None]; im[...,1]+=30
    im[h<FL]=(60,110,190); d,_=dist(LOOP,x,y,True); im[d<3.3]=(255,220,160); d,_=dist(SPUR,x,y); im[d<3.3]=(255,190,120)
    for o,c in((STATION,(255,80,80)),(TOWN,(255,255,80)),(CAMP,(80,255,255))): e=np.hypot((x-o['c'][0])/o['r'][0],(y-o['c'][1])/o['r'][1]); im[abs(e-1)<.03]=c
    im[abs(sdist(EDGE,x,y))<.8]=(255,0,255); Image.fromarray(np.clip(im,0,255).astype(np.uint8)).save(sys.argv[1])
