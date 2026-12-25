"""Поляна заставки: край обрыва, костёр, стол под тентом, гирлянда, путник, колея.
Путник — отдельная модель; автобус — готовый дом из assets/homes, его ставит движок."""
from layout import *
from land import fir
from mathutils.geometry import delaunay_2d_cdt
HERO=(2.42,.62,-6)
def ground(b):
    g=np.random.default_rng(3); P=EDGE+[EDGE[0]]; E=[]
    for a,c in zip(P[:-1],P[1:]):
        a=np.array(a,float);c=np.array(c,float); n=max(1,int(np.linalg.norm(c-a)/.55))
        for k in range(n): E.append(a+(c-a)*k/n+g.uniform(-.13,.13,2))
    E=np.array(E); n=len(E)
    def ins(x,y):
        c=False
        for i in range(n):
            (x0,y0),(x1,y1)=E[i],E[i-1]
            if (y0>y)!=(y1>y) and x<(x1-x0)*(y-y0)/(y1-y0)+x0: c=not c
        return c
    I=[(x+g.uniform(-.11,.11)*q,y+g.uniform(-.11,.11)*q) for q,xa,xb,ya,yb in((1,-14,4.4,-10,7),(2,-22,-14,-10,7),(2,-22,4.4,-25.5,-10)) for x in np.arange(xa,xb,.30*q) for y in np.arange(ya,yb,.30*q)]
    I=[p for p in I if ins(*p) and np.min(np.hypot(*(E-p).T))>.3]; A=[V(p) for p in list(map(tuple,E))+I]
    v,_,f,_,_,_=delaunay_2d_cdt(A,[],[list(range(n))],1,1e-4); v=np.array([tuple(p) for p in v]); z=gm(v[:,0],v[:,1]); v=np.c_[v,z]; cols=[];F=[]
    for q in f:
        q=list(q); a,c,d=v[q[0]],v[q[1]],v[q[2]]
        if (c[0]-a[0])*(d[1]-a[1])-(c[1]-a[1])*(d[0]-a[0])<0: q=q[::-1]
        x,y=v[q].mean(0)[:2]; F.append(q); k=float(fbm(np.array([x/1.7]),np.array([y/1.7]),7,3)[0]); col=hexc('#3E7F48')*(1-k)+hexc('#7FA848')*k
        dirt=1-ss(.95,1.9,math.hypot((x-FIRE[0]),(y-FIRE[1])*1.0)+.5*(k-.5)); path=1-ss(.13,.34,rut(x,y)+.22*(k-.5)); dirt=max(float(dirt),float(path)*.85); col=col*(1-dirt)+hexc('#A9764C')*dirt; cols.append(col*g.uniform(.88,1.12))
    b.raw(v,F,cols)
    # обрыв
    L=[(0,0),(.35,.10),(1.3,-.10),(3.0,.35),(6,.05),(11,1.0),(20,1.6),(34,3.4),(56,7)]; c0=E.mean(0); rings=[]; flatE=plateau(E[:,0],E[:,1])[0]>.95
    N=np.roll(E,-1,0)-np.roll(E,1,0); N=np.stack([N[:,1],-N[:,0]],1); N/=np.linalg.norm(N,axis=1)[:,None]
    area=np.sum(E[:,0]*np.roll(E[:,1],-1)-np.roll(E[:,0],-1)*E[:,1]); N*=1 if area>0 else -1
    for i,(d,o) in enumerate(L):
        off=o+(g.uniform(-.22,.22,n)*(1+d*.10) if i else 0); q=E+N*np.reshape(off,(-1,1)) if i else E; zz=(gm(E[:,0],E[:,1])-d+(g.uniform(-.25,.25,n)*min(1,d*.4) if i else 0)); rings.append(np.c_[q,zz])
    vv=np.concatenate(rings); F=[];C=[]
    for i in range(len(L)-1):
        for k in range(n):
            if flatE[k] and flatE[(k+1)%n]: continue   # здесь поляна переходит в плато
            a,b_,c,d=i*n+k,i*n+(k+1)%n,(i+1)*n+(k+1)%n,(i+1)*n+k; t=[(a,d,c),(a,c,b_)] if g.random()<.5 else [(a,d,b_),(b_,d,c)]
            for q in t: F.append(q); C.append((hexc('#5B8A48') if i==0 else hexc(('#8E6F6A','#A07F70','#7C6470')[int(i+g.integers(0,2))%3]))*g.uniform(.85,1.15))
    b.raw(vv,F,C); return ins
def tufts(b,inside,n=3300):
    g=np.random.default_rng(8); k=0; hx,hy=HOUSE[:2]
    while k<n:
        x,y=(g.uniform(-10,4.2),g.uniform(-9.5,5)) if k<2600 else (g.uniform(-20,3),g.uniform(-24,7)); 
        if not inside(x,y): continue
        d=math.hypot(x-FIRE[0],y-FIRE[1]); m=float(fbm(np.array([x/1.3]),np.array([y/1.3]),17,2)[0])
        if d<1.55 or (abs(loc(x,y)[0])<4.2 and abs(loc(x,y)[1])<1.2) or (-3.3<loc(x,y)[0]<1.2 and -3.3<loc(x,y)[1]<0 and g.random()<.85) or rut(x,y)<.24 or math.hypot(x-2.35,y-.55)<.4 or m<.36: k+=.15; continue
        z=g1(x,y); h=g.uniform(.09,.24)*(1+1.0*(m>.62)); c=hexc(('#4C9150','#7DB04A','#A8BE52','#3A7A4C')[g.integers(0,4)])
        for _ in range(g.integers(4,8)):
            a=g.uniform(0,6.3); r=g.uniform(0,.09); w=g.uniform(.012,.024); l=g.uniform(.03,.13); X,Y=x+r*math.cos(a),y+r*math.sin(a); q=g.uniform(0,6.3); hh=h*g.uniform(.6,1.15); b.raw([(X-w*math.cos(q),Y-w*math.sin(q),z-.02),(X+w*math.cos(q),Y+w*math.sin(q),z-.02),(X+l*math.cos(a),Y+l*math.sin(a),z+hh)],[(0,1,2)],[c*g.uniform(.8,1.2)],w=(0,0,1))
        if g.random()<.09:
            hh=h*1.5; fc=('#F6E7C8','#F2A65A','#E0708A','#B79AE0')[g.integers(0,4)]; b.raw([(x-.007,y,z),(x+.007,y,z),(x+.01,y,z+hh)],[(0,1,2)],[c]); b.ico((x+.01,y,z+hh),.032,fc,1,.1,(1,1,.7))
        k+=1
def rocks(b,inside):
    for x,y,r in ((3.15,-3.3,.34),(2.75,-4.4,.22),(3.35,-2.6,.16),(-.75,1.7,.40),(-.3,1.55,.22),(-9.3,-2.6,.7),(-8.4,-3.1,.33),(1.9,.9,.2),(-1.9,-5.0,.20),(1.9,-6.4,.30),(2.2,-5.9,.17),(-6.3,-4.4,.27)): b.ico((x,y,g1(x,y)+r*.2),r,'#8C7F8A',1,.35,(1.15,1,.8),rz=x*7)
    # камень, на котором стоит путник
    b.ico((2.42,.62,g1(2.4,.6)+.02),.78,'#8C7886',2,.22,(1.15,1,.42),flat=-.2,rz=.6)
def garland(b,pts,n,sag):
    for (a,c) in zip(pts[:-1],pts[1:]):
        a=V(a);c=V(c); P=[a.lerp(c,t)-V((0,0,sag*4*t*(1-t))) for t in np.linspace(0,1,17)]; b.path(P,.011,'#2B2833',4); k=max(3,int((c-a).length/.42))
        for i in range(1,k): t=i/k; p=a.lerp(c,t)-V((0,0,sag*4*t*(1-t))); b.cyl(p,p-V((0,0,.06)),.02,.02,'#2B2833',5); b.ico(p-V((0,0,.105)),.05,('#FFCE7A','#FFB45A','#FFE0A8')[i%3],1,0,(1,1,1.2),mt=1)
def firepit(b):
    x,y=FIRE; z=g1(x,y); g=random.Random(3)
    for k in range(11): a=2*math.pi*k/11; b.ico((x+.52*math.cos(a),y+.52*math.sin(a),z+.06),g.uniform(.11,.16),'#83757E',1,.3,(1,1,.8),rz=a)
    b.cyl((x,y,z-.01),(x,y,z+.03),.46,.40,'#2A1E22',12); 
    for k in range(6): a=2*math.pi*k/6+.3; b.cyl((x+.36*math.cos(a),y+.36*math.sin(a),z+.03),(x+.03*math.cos(a+2),y+.03*math.sin(a+2),z+.46),.055,.04,'#6A4228',7)
    for k in range(12): b.ico((x+g.uniform(-.25,.25),y+g.uniform(-.25,.25),z+.05),.05,'#FF5A1A',1,.3,mt=2)
    return z
def flames(b):
    x,y=0,0; z=0; g=random.Random(3)
    def fl(dx,dy,h,r,c,tw):
        n=7; v=[];K=((0,.55),(.14,.95),(.32,1),(.55,.68),(.78,.32),(1,.0))
        for u,q in K: v+=[(x+dx+r*q*math.cos(2*math.pi*i/n+tw+u*1.6)+.10*h*math.sin(u*3+tw)*u,y+dy+r*q*math.sin(2*math.pi*i/n+tw+u*1.6),z+.06+h*u) for i in range(n)]
        b.add(v,[(k*n+i,k*n+(i+1)%n,(k+1)*n+(i+1)%n,(k+1)*n+i) for k in range(5) for i in range(n)],np.array(c),mt=2,j=.10,w=[u for u,_ in K for i in range(n)])
    # спереди горячее, сзади холоднее
    fl(0,.10,1.12,.25,(.50,.075,.0),0); fl(-.17,.02,.74,.17,(.56,.10,.0),1); fl(.19,.0,.80,.17,(.53,.088,.0),2.2); fl(.02,-.12,.80,.19,(.85,.27,.008),.6); fl(-.08,-.20,.50,.13,(1.2,.68,.10),1.4); fl(.09,-.21,.42,.11,(1.3,.80,.16),2.6)
def log_seat(b):
    x,y=FIRE; z=g1(x,y)
    b.cyl((x-1.95,y-.55,z+.19),(x-1.0,y-1.15,z+.19),.19,.18,'#8A5636',9); b.cyl((x-1.0,y-1.15,z+.19),(x-.985,y-1.16,z+.19),.165,.165,'#E0AE74',9); b.cyl((x-1.965,y-.54,z+.19),(x-1.95,y-.55,z+.19),.165,.165,'#E0AE74',9)
    b.cyl((x-1.35,y-.92,z+.375),(x-1.35,y-.92,z+.48),.05,.055,'#F4E3BF',9); b.path([(x-1.30,y-.95,z+.46),(x-1.255,y-.97,z+.44),(x-1.26,y-.97,z+.40),(x-1.30,y-.95,z+.39)],.009,'#F4E3BF',5)
    # гитара прислонена к бревну нет; одеяло
    b.box((x-1.72,y-.69,z+.36),(.40,.42,.05),'#C9485B',rot=(0,0,-.56)); b.box((x-1.62,y-.86,z+.22),(.40,.03,.28),'#C9485B',rot=(.12,0,-.56)); b.box((x-1.625,y-.88,z+.16),(.41,.03,.05),'#F4E3BF',rot=(.12,0,-.56))
def hero(b,limbs=True):
    b.M=Matrix.Identity(4)   # лицом к +Y, стоит в начале координат
    JK,JK2,PT,BT,BP,BP2,SC,SK,HR='#E3A33C','#C98A2E','#3B4668','#6A4330','#8A5538','#6B3F2C','#D8433A','#E9AE86','#4A2A1E'
    for sx,dy in((-1,.02),(1,-.03)) if limbs else ():
        px=sx*.13; b.box((px,dy+.05,.06),(.15,.30,.12),BT,cham=.03); b.cyl((px,dy,.10),(px,dy,.30),.085,.10,BT,8); b.cyl((px,dy,.27),(px,dy,.33),.115,.115,'#8C5C40',8); b.cyl((px,dy,.30),(sx*.10,0,.86),.095,.125,PT,8)
    b.cyl((0,0,.80),(0,0,1.06),.255,.225,JK2,10); b.cyl((0,0,1.02),(0,0,1.44),.215,.235,JK,10); b.cyl((0,0,1.42),(0,0,1.53),.235,.10,JK,10); b.cyl((0,0,1.0),(0,0,1.06),.232,.232,BT,10)
    # руки на лямках: левая внизу, правая подносит ладонь ко лбу
    if limbs: b.cyl((-.235,0,1.44),(-.36,.02,1.17),.082,.075,JK,8); b.cyl((-.36,.02,1.17),(-.30,.10,.92),.075,.062,JK,8); b.ico((-.29,.12,.87),.062,SK,1,.05)
    if limbs: b.cyl((.235,0,1.44),(.47,.06,1.36),.082,.072,JK,8); b.cyl((.47,.06,1.36),(.27,.17,1.66),.070,.055,JK,8); b.ico((.24,.19,1.70),.06,SK,1,.05)
    # рюкзак
    b.box((0,-.31,1.22),(.42,.26,.52),BP,cham=.06); b.box((0,-.335,1.44),(.45,.31,.12),BP2,cham=.04); b.box((0,-.47,1.10),(.28,.09,.22),BP2,cham=.03); b.cyl((-.30,-.33,1.57),(.30,-.33,1.57),.095,.095,'#3F8F88',9)
    for sx in(-.17,.17): b.cyl((sx,-.33,1.57),(sx+.035,-.33,1.57),.105,.105,BP2,9); b.box((sx,-.45,1.30),(.045,.03,.34),BP2)
    b.box((.265,-.30,1.06),(.07,.09,.11),'#FFC060',mt=1); b.box((.27,-.30,1.135),(.13,.15,.03),'#2B2833')
    # голова и шапка
    b.cyl((0,0,1.48),(0,0,1.60),.085,.085,SK,8); b.ico((0,.01,1.73),.165,SK,2,.03,(1,1,1.05)); b.ico((0,-.03,1.72),.178,HR,2,.10,(1,1,1.0)); b.cyl((0,-.01,1.755),(0,-.01,1.83),.198,.190,'#B8362F',10); b.cyl((0,-.01,1.83),(0,-.01,1.96),.180,.095,'#D8433A',10); b.ico((0,-.01,2.0),.062,'#F4E3BF',1,.15)
    # шарф на ветру
    b.cyl((0,0,1.49),(0,0,1.60),.155,.14,SC,9)
    for k,(dz,ph,L) in enumerate(((0,0,1.05),(-.07,1.1,.78))):
        n=11; P=[(-.10-L*u*1.0,-.12-.10*math.sin(u*5+ph)-.1*u,1.54+dz+.10*math.sin(u*6.2+ph)*(.3+u)+.20*u) for u in np.linspace(0,1,n)]; w=.075
        for i in range(n-1):
            a,c=P[i],P[i+1]; col='#F4E3BF' if i>=n-3 and i%2 else SC; tw=lambda i:(0,.03*math.sin(i*.9+ph),w); q0,q1=tw(i),tw(i+1); b.add([(a[0],a[1]-q0[1],a[2]-w),(c[0],c[1]-q1[1],c[2]-w),(c[0],c[1]+q1[1],c[2]+w),(a[0],a[1]+q0[1],a[2]+w)],[(0,1,2,3)],col,mt=3,w=[i/(n-1),(i+1)/(n-1),(i+1)/(n-1),i/(n-1)])
    b.M=Matrix.Identity(4)
def hero_parts():
    """путник для ходьбы: тело, нога и рука со своим началом в суставе"""
    m={}; full=MB(); hero(full)
    def cut(name,parts):
        b=MB(); parts(b); m[name]=b
    BT,PT,JK,SK='#6A4330','#3B4668','#E3A33C','#E9AE86'
    def leg(b): b.box((0,.06,-.80),(.15,.30,.12),BT,cham=.03); b.cyl((0,0,-.76),(0,0,-.56),.085,.10,BT,8); b.cyl((0,0,-.59),(0,0,-.53),.115,.115,'#8C5C40',8); b.cyl((0,0,-.56),(0,0,0),.095,.125,PT,8)
    def arm(b): b.cyl((0,0,0),(.0,.03,-.28),.082,.075,JK,8); b.cyl((0,.03,-.28),(0,.12,-.54),.075,.062,JK,8); b.ico((0,.14,-.60),.062,SK,1,.05)
    cut('hero_leg',leg); cut('hero_arm',arm); b=MB(); hero(b,limbs=False); m['hero_body']=b; return m
def house_point(*p): x,y,rz=HOUSE; return T((x,y,0))@R(math.radians(rz),'Z')@V(p)
def furniture(b):
    """ковёр, складной стол и два кресла под тентом (место — относительно автобуса)"""
    x0,y0,rz=HOUSE; b.M=T((x0,y0,0))@R(math.radians(rz),'Z'); WD,DK='#B9794A','#2B2833'; x,y=-2.45,-2.05
    b.box((x,y,.70),(.95,.60,.04),WD)
    for s in(-1,1): b.cyl((x+s*.40,y-.25,0),(x-s*.28,y-.25,.69),.018,.018,DK,5); b.cyl((x+s*.40,y+.25,0),(x-s*.28,y+.25,.69),.018,.018,DK,5)
    b.cyl((x-.22,y-.08,.72),(x-.22,y-.08,.81),.04,.045,'#F4E3BF',9); b.cyl((x+.05,y+.12,.72),(x+.05,y+.12,.81),.04,.045,'#C9485B',9); b.box((x+.28,y+.02,.82),(.12,.12,.18),'#FFD98A',mt=1); b.box((x+.28,y+.02,.93),(.16,.16,.05),DK,taper=.4)
    for cx,cy,a in((x-.85,y-.05,-75),(x+.88,y-.15,68)):
        M=b.M; b.M=M@T((cx,cy,0))@R(math.radians(a),'Z'); C='#2C9290'
        b.box((0,0,.42),(.52,.46,.04),C); b.box((0,.27,.70),(.52,.04,.56),C,rot=(-.22,0,0)); [b.box((s*.29,.0,.60),(.05,.48,.035),WD) for s in(-1,1)]
        for s in(-1,1): b.cyl((s*.27,-.24,0),(s*.27,.24,.60),.016,.016,DK,5); b.cyl((s*.27,.26,0),(s*.27,-.22,.60),.016,.016,DK,5)
        b.box((0,.02,.46),(.44,.40,.05),'#F2B84A'); b.M=M
    b.box((x,y-.05,.012),(2.6,1.6,.02),'#C9485B'); b.box((x,y-.05,.018),(2.35,1.36,.02),'#F4E3BF'); b.box((x,y-.05,.024),(2.1,1.14,.02),'#C9485B'); b.M=Matrix.Identity(4)
def meadow():
    """(твёрдое: земля, камни, бревно, стол; провод с лампочками; трава)"""
    b=MB(); ins=ground(b); rocks(b,ins); firepit(b); log_seat(b); furniture(b)
    s=MB(); garland(s,[tuple(house_point(-3.55,-3.05,2.42)),(-8.7,-1.0,3.1)],6,.18); t=MB(); tufts(t,ins); return b,s,t
def hero_z(): return g1(2.4,.6)+.30
FIRS=[(-10.2,4.4,7.8,0),(-9.3,-1.6,8.2,1),(-8.9,6.3,5.6,2),(-12.4,5.4,9.4,.4)]
def grove():
    """ельник вокруг поляны, сбоку и за спиной у заставки: дерево, трава, кусты, камни.
    Плотный край леса, у дороги разрыв: по нему колея выходит на асфальт."""
    g=np.random.default_rng(12); out=[]; P=[(x,y) for x,y,*_ in FIRS]
    q=np.stack([g.uniform(-50,4,40000),g.uniform(-46,16,40000)],1); X,Y=q.T; p=plateau(X,Y)[0]; S_=sdist(EDGE,X,Y); tr=cKDTree(TRACK).query(q)[0]; ro=dist(LOOP,X,Y,True)[0]
    ok=(p>.9)&~((X>-.66*(Y+12)-3.4)&(Y>-12))&(tr>2.6)&(ro>4.6)     # что видно на заставке, то не трогаем
    for n,i in enumerate(np.flatnonzero(ok)):
        x,y,s,rd=X[i],Y[i],S_[i],ro[i]
        k=n%12
        if k==0 and s<.5 and len(P)<90:
            if min(math.hypot(x-a,y-b) for a,b in P)<2.7 or rd<6.5: continue
            P.append((x,y)); out.append(('fir',x,y,g.uniform(5.5,10.5),g.uniform(0,6.3)))
        elif k==1 and s<-.5 and n<5000: out.append(('bush' if g.random()<.6 else 'rock',x,y,g.uniform(.5,1.3),g.uniform(0,6.3)))
        elif k>1 and s<0 and n<3500: out.append((f'tuft_{g.integers(0,3)}',x,y,g.uniform(.8,1.3),g.uniform(0,6.3)))
    A=np.array([o[1:3] for o in out]); Z=gm(*A.T); return [(o[0],o[1],o[2],z,*o[3:]) for o,z in zip(out,Z)]
