"""Земля и всё далёкое: квадраты карты, горы, столовые горы, колесо, облака, лес."""
from layout import *
from kit import _h
c_=lambda h:hexc(h)[None]
TINT=[]                       # кто ещё красит землю (деревня)
def surface(P,F,g):
    """раскраска граней земли: луга, скалы, снег, берег (формулы заставки) + площадки карты"""
    C=P[F].mean(1); N=np.cross(P[F[:,1]]-P[F[:,0]],P[F[:,2]]-P[F[:,0]]); N/=np.linalg.norm(N,axis=1)[:,None]+1e-12
    dn=N[:,2]<0; F=F.copy(); F[dn]=F[dn][:,::-1]; up=abs(N[:,2]); cx,cy,cz=C.T; cr=np.hypot(cx,cy); az=np.degrees(np.arctan2(cx,cy)); back=ss(105,140,abs(az))
    k=fbm(cx/130,cy/130,71,3)[:,None]; col=c_('#4E9A2C')*(1-ss(.35,.6,k))+c_('#86C02E')*ss(.35,.6,k); p=vn(cx/70,cy/55,81)[:,None]; col=np.where(p>.74,c_('#E3B24C'),col); col=np.where((p<.13)&(cr[:,None]>150),c_('#BE7488'),col)
    e=ss(17,24,az)[:,None]*ss(700,1100,cr)[:,None]*(1-back)[:,None]; col=col*(1-e)+c_('#C08A34')*e*.7+col*e*.3
    col=(col/col.max(1,keepdims=True))**1.25*col.max(1,keepdims=True)
    pl,_=plateau(cx,cy); near=(pl>.02)&(pl<.98)&(cr<330); cliff=np.stack([c_('#8E6F6A')[0],c_('#A07F70')[0],c_('#7C6470')[0]])[(g.integers(0,3,len(cz)))]
    rock=np.where(near[:,None],cliff,np.where((az[:,None]>12)&(back[:,None]<.5),c_('#C4683F'),c_('#6E7090'))); s=ss(.80,.66,up)*np.where(near,1,ss(160,300,cr)); s=s[:,None]; band=(.82+.36*((cz/22)%1>.5))[:,None]; col=col*(1-s)+rock*np.where(near[:,None],1,band)*s
    mt=(ss(1700,2300,cr)*(az<4)*(1-back))[:,None]; col=col*(1-mt)+c_('#59648A')*mt; sn=mt[:,0]*ss(110,190,cz+60*(vn(cx/60,cy/60,91)-.5))*ss(.45,.62,up); col=col*(1-sn[:,None])+c_('#F3EEF5')*sn[:,None]
    d,t=dist(RIV,cx,cy); sd=(ss(FL+2.4,FL+.6,cz)*ss(85,45,d-t*.12))[:,None]; col=col*(1-sd)+c_('#D8BC8A')*sd
    # утоптанная земля у дороги и на площадках
    dl,_=dist(LOOP,cx,cy,True); q=(ss(6.8,4.2,dl+1.6*(fbm(cx/5,cy/5,33,2)-.5)*2)*.55)
    for o,a in((STATION,.85),(CAMP,.45),(TOWN,.5)): q=np.maximum(q,flat(o,cx,cy,1.12)*a*ss(.25,.6,fbm(cx/14,cy/14,37,2)+(.3 if o is STATION else 0)))
    q=q[:,None]*(cr<460)[:,None]; col=col*(1-q)+c_('#C39A6B')*q
    for f in TINT: col=f(cx,cy,col)
    # у поляны трава того же тона, что на самой поляне
    m=(ss(60,16,np.hypot(cx+8,cy+3))*(pl>.9))[:,None]; kk=fbm(cx/1.7,cy/1.7,7,3)[:,None]; col=col*(1-m)+(c_('#3E7F48')*(1-kk)+c_('#7FA848')*kk)*m
    return F,col*(1+g.uniform(-.09,.09,(len(col),1)))
def grid(x,y,z,g,skip=None):
    n,m=x.shape; P=np.stack([x,y,z],-1).reshape(-1,3); i=np.arange(n*m).reshape(n,m); q=(g.random((n-1,m-1))<.5).ravel(); a,b,c,d=[k.ravel() for k in(i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1])]
    if skip is not None: k=~skip(P,np.stack([a,b,c,d],1)); a,b,c,d,q=a[k],b[k],c[k],d[k],q[k]
    q=q[:,None]; return P,np.concatenate([np.where(q,np.stack([a,b,c],1),np.stack([a,b,d],1)),np.where(q,np.stack([a,c,d],1),np.stack([b,c,d],1))])
STEP=CH/24
def node_xyz(gx,gy):
    """вершина земли по номеру узла сетки (квадрат — 24 клетки)"""
    jit=.36*STEP; x=gx*STEP+(_h(gx,gy,501)-.5)*2*jit; y=gy*STEP+(_h(gx,gy,502)-.5)*2*jit; return np.stack([x,y,H(x,y)],-1)
def ground(i,j):
    """квадрат карты: вершины сдвинуты случайно, но одинаково у соседей — без щелей"""
    n=24; u=np.arange(n+1); gx,gy=np.meshgrid(i*n+u,j*n+u); jit=.36*STEP; x=gx*STEP+(_h(gx,gy,501)-.5)*2*jit; y=gy*STEP+(_h(gx,gy,502)-.5)*2*jit
    z=H(x,y); g=np.random.default_rng(abs(i*1000+j)+7); P,F=grid(x,y,z,g); F,col=surface(P,F,g)
    # под поляной заставки землю не рисуем
    C=P[F].mean(1); k=sdist(EDGE,C[:,0],C[:,1])<2.2; b=MB(); b.raw(P,F[k],col[k]); return b
def resample(P,Z,closed,step):
    """та же линия с точками через равные step метров (дальше от поляны — реже)"""
    Q=np.c_[P,Z]; Q=np.r_[Q,Q[:1]] if closed else Q; L=np.r_[0,np.cumsum(np.hypot(*np.diff(Q[:,:2],axis=0).T))]; s=[0.]
    while s[-1]<L[-1]: r=np.hypot(np.interp(s[-1],L,Q[:,0]),np.interp(s[-1],L,Q[:,1])); s.append(s[-1]+step*(1 if closed else max(1,r/330)))
    s=np.array(s); s*=L[-1]/s[-1]; o=np.stack([np.interp(s,L,Q[:,i]) for i in range(3)],1); return (o[:-1],s[:-1]) if closed else (o,s)
# сечение полотна: (доля от половины ширины, прибавка в метрах, высота над кромкой)
CROSS=[(1,2.3,-.36),(1,.95,-.10),(1,0,-.015),(.86,0,.0),(.56,0,.005),(.30,0,.025),(0,.075,.04)]; CROSS=CROSS+[(-u,-o,z) for u,o,z in CROSS[::-1]]
def roads():
    """старая асфальтовая дорога: {квадрат: полотно}. Асфальт выцвел и в заплатах, кромка
    неровная, осевая прерывистая и полустёртая, гравийная обочина уходит в траву"""
    out={}; g=np.random.default_rng(21); AS,AS2,GR,GR2,LINE=[hexc(c) for c in('#45424B','#5D5859','#A48D74','#7F7464','#D8CFB4')]; DIRT=hexc('#7E8049')
    for P0,Z0,cl,sp in((LOOP,LZ,True,False),(SPUR,SZ,False,True)):
        Q,s=resample(P0,Z0,cl,1.5); P=Q[:,:2]; n=len(P); D=(np.roll(P,-1,0)-np.roll(P,1,0)) if cl else np.gradient(P,axis=0); D/=np.linalg.norm(D,axis=1)[:,None]; N=np.stack([-D[:,1],D[:,0]],1)
        w=road_w(P[:,0],P[:,1],sp); wide=w/2.9; lift=np.hypot(*P.T)*.0010 if sp else np.zeros(n); R_=[]
        for a,(u,o,z) in enumerate(CROSS):
            rag=g.uniform(-1,1,n)*({0:.5,1:.22,2:.13}.get(min(a,len(CROSS)-1-a),0)); R_.append(np.c_[P+N*((u*w+(o+np.sign(o)*rag)*wide))[:,None],Q[:,2]+lift+z*wide+.02])
        patch={}                                   # заплаты: (точка, полоса) -> яркость
        for _ in range(n//16):
            i0,a0,l=int(g.integers(0,n)),int(g.integers(2,10)),int(g.integers(1,5)); t=g.choice((.62,.72,1.28))
            for i in range(i0,i0+l):
                for a in(a0,a0+1): patch[(i%n,a)]=t
        big=fbm(P[:,0]/19,P[:,1]/19,63,3); r=np.hypot(*P.T)
        for i in range(n if cl else n-1):
            k=(i+1)%n; b=out.setdefault((int(np.floor(P[i][0]/CH)),int(np.floor(P[i][1]/CH))),MB()); m=len(CROSS)-1
            dash=(s[i]%(7.5 if r[i]<340 else 7.5*wide[i]))<3.0*(1 if r[i]<340 else wide[i]); fade=.25+.6*g.random() if g.random()<.86 else .06
            for a in range(m):
                e=min(a,m-1-a)
                if e==0: c=DIRT*(.6)+GR2*.4; kind=0
                elif e==1: c=GR*.55+GR2*.45; kind=0
                else:
                    kind=1; q=np.clip(big[i]*1.5-.25+g.uniform(-.12,.12),0,1); c=AS*(1-q)+AS2*q; c=c*({2:1.12,3:.95,4:.84,5:1.0}.get(e,1.0))*patch.get((i,a),1)
                    if e==2 and g.random()<.16: c=GR2*.7            # выкрошенная кромка
                    if a==m//2 and dash: c=c*(1-fade)+LINE*fade     # осевая
                c=c*g.uniform(.95,1.05); b.raw([R_[a][i],R_[a+1][i],R_[a+1][k],R_[a][k]],[(0,1,2,3)],[c],mt=kind)
    return out
ROAD_KINDS=[KIND['matte'],KIND['asphalt']]
def in_map(k): return k in VKEYS or X0/CH<=k[0]<X1/CH and Y0/CH<=k[1]<Y1/CH
def far_land(patch=None):
    """горы и долина за границей карты: круговая сетка, подробная там, куда смотрит заставка"""
    g=np.random.default_rng(5); A=np.radians(np.r_[np.linspace(-48,48,230),np.linspace(48,312,130)[1:]]); Rr=np.r_[np.geomspace(190,1200,64),np.geomspace(1200,4200,86)[1:],np.geomspace(4200,9000,18)[1:]]
    a,r=np.meshgrid(A,Rr); j=g.uniform(-.38,.38,a.shape); j[:,[0,-1]]=0; a=a+j*np.gradient(A)[None]; dr=np.gradient(Rr)[:,None]; j=g.uniform(-.38,.38,r.shape); j[:,-1]=j[:,0]; r=r+j*dr; x=r*np.sin(a); y=r*np.cos(a); m=4.
    out=np.maximum(np.maximum(X0-x,x-X1),np.maximum(Y0-y,y-Y1)); z=H(x,y)-1.2*ss(30,0,out)
    def skip(P,q): X,Y=P[q][...,0],P[q][...,1]; return ((X>X0+m)&(X<X1-m)&(Y>Y0+m)&(Y<Y1-m)).all(1)
    P,F=grid(x,y,z,g,skip)
    if patch: P,F=patch(P,F)
    F,col=surface(P,F,g); b=MB(); b.raw(P,F,col); return b
def water():
    b=MB(); b.quad([(-9000,-9000,FL),(9000,-9000,FL),(9000,9000,FL),(-9000,9000,FL)],'#2D6E8C',j=0); return b
def wheel(b):
    """каменное колесо исполинской повозки, наполовину ушедшее в землю"""
    Ro,Ri,W=235.,186.,62.; c1,c2,c3='#6B6078','#7C6E80','#574E6C'
    b.M=T((330,1560,FL+48))@R(math.radians(24),'Z')@R(math.radians(-5),'Y')@R(math.radians(4),'X'); n=30
    miss={5,6}
    for i in range(n):
        if i in miss: continue
        a0=2*math.pi*(i-.004)/n; a1=2*math.pi*(i+1.004)/n; k=rng.uniform(-3,4); ro=Ro+k
        if i in(4,7): ro-=22
        P=[(ro*math.cos(a),ro*math.sin(a)) for a in(a0,(a0+a1)/2,a1)]+[(Ri*math.cos(a),Ri*math.sin(a)) for a in(a1,(a0+a1)/2,a0)]; b.prism(P[::-1],-W/2,W/2,c1 if i%2 else c2)
        # внутренний и внешний обод
        for r0,r1,yy in((Ro+2,Ro-13,1),(Ri+12,Ri-3,1)):
            P=[(r0*math.cos(a),r0*math.sin(a)) for a in(a0,(a0+a1)/2,a1)]+[(r1*math.cos(a),r1*math.sin(a)) for a in(a1,(a0+a1)/2,a0)]; b.prism(P[::-1],-W/2-7,W/2+7,c3)
        am=(a0+a1)/2; b.prism([(Ro*math.cos(am)+dx*math.cos(am)-dz*math.sin(am),Ro*math.sin(am)+dx*math.sin(am)+dz*math.cos(am)) for dx,dz in((-4,-9),(12,-7),(12,7),(-4,9))][::-1],-W/2+4,W/2-4,c3)
    ns=10
    for i in range(ns):
        a=2*math.pi*(i+.32)/ns; L=Ri+4
        if i==1: L=112
        if i==3: L=150
        d=V((math.cos(a),0,math.sin(a))); u=V((-math.sin(a),0,math.cos(a)))
        P=[d*30+u*15,d*L+u*9,d*(L+(9 if L<Ri else 0))-u*3,d*L-u*9,d*30-u*15]; b.prism([(p.x,p.z) for p in P],-13,13,c2)
        if L>Ri: b.prism([(p.x,p.z) for p in(d*(Ri-22)+u*17,d*Ri+u*22,d*Ri-u*22,d*(Ri-22)-u*17)],-18,18,c3)
    b.cyl((0,-42,0),(0,42,0),50,50,c1,14); b.cyl((0,-56,0),(0,-42,0),30,38,c3,14); b.cyl((0,-66,0),(0,-56,0),14,24,c2,10)
    # огоньки жителей в ступице и на ободе
    for i in range(11): a=2*math.pi*i/11; b.box((40*math.cos(a),-43,40*math.sin(a)),(5,2,7),'#FFB35A',mt=1)
    for i,t in((9,.3),(9,.7),(10,.5),(11,.4),(2,.5),(1,.3),(0,.6),(13,.5),(14,.4)): a=2*math.pi*(i+t)/n; r=(Ro+Ri)/2; b.box((r*math.cos(a),-W/2-1.5,r*math.sin(a)),(5,2,8),'#FFB35A',mt=1)
    b.M=Matrix.Identity(4)
    for k in range(26):
        a=rng.uniform(-3.1,.3); r=rng.uniform(120,330); x,y=330+r*math.cos(a),1560+r*math.sin(a)*.8; b.ico((x,y,h1(x,y)+2),rng.uniform(8,26),c1,1,.35,(1,1,.8))
def far_home(b,p,rz,s,pal,lit=True):
    """простой чужой дом на колёсах: перед +x"""
    roof,wall,cab=pal; b.M=T(p)@R(rz,'Z')@S(s)
    for x in(-1.6,1.8):
        for y in(-1,1): b.cyl((x,y*.8,.5),(x,y*1.15,.5),.52,.52,'#2A2730',9)
    b.box((0,0,.8),(5.6,1.9,.3),'#3A3440'); b.box((-.8,0,1.85),(3.9,2.3,1.8),wall); b.box((1.75,0,1.45),(1.2,2.0,1.35),cab,taper=(.85,.95)); b.box((2.6,0,1.1),(.9,1.7,.7),cab)
    b.prism([(-3.0,2.6),(1.5,2.6),(1.35,3.7),(-2.85,3.7)],-.02,.02,roof); q=[(-3.05,-1.45,2.6),(1.5,-1.45,2.6),(1.35,0,3.75),(-2.9,0,3.75),(-3.05,1.45,2.6),(1.5,1.45,2.6)]; b.add(q,[(0,1,2,3),(3,2,5,4),(0,3,4),(1,5,2),(0,4,5,1)],roof)
    if lit:
        for y in(-1.17,1.17):
            for x in(-1.9,.2): b.box((x,y,1.95),(.95,.05,.85),'#FFB454',mt=1)
        b.box((-2.78,0,1.95),(.05,.9,.85),'#FFB454',mt=1)
        for y in(-.6,.6): b.box((3.08,y,1.15),(.08,.36,.36),'#FFE2A8',mt=1)
        b.box((2.33,0,1.7),(.06,1.5,.45),'#E89A50',mt=1)
    b.M=Matrix.Identity(4)
PAL=[('#C8553D','#F2D7A8','#2F8F8B'),('#3B7F8F','#F0C48A','#D9803A'),('#7A5BA0','#F3E2C0','#C9485B'),('#D99A3A','#C9E0C4','#4A6FA5'),('#4E8A54','#F5D3B0','#B8503C')]
def van(k): b=MB(); far_home(b,(0,0,0),0,1,PAL[k]); return b
def cone_tree(kind):
    """дерево заставки, единичный размер"""
    b=MB()
    if kind=='fir':
        b.cyl((0,0,0),(0,0,.2),.05,.05,'#5A3B2C',5)
        for z,r,h,c in((.12,.26,.40,'#1F5D50'),(.36,.20,.36,'#2A7257'),(.60,.13,.40,'#3A8A5C')): b.cyl((0,0,z),(0,0,z+h),r,.0,c,7,ph=z*9)
    else:
        b.cyl((0,0,0),(0,0,.35),.06,.04,'#5A3B2C',5); b.ico((0,0,.62),.30,{'oak':'#5C9A48','aut':'#D9702C','pink':'#D9708A'}[kind],1,.2,(1,1,1.1)); b.ico((.16,.05,.48),.20,{'oak':'#4C8A48','aut':'#BE4E26','pink':'#B8587E'}[kind],1,.2)
    return b
def near_tree(kind):
    """подробное дерево для близких планов, тот же силуэт"""
    b=MB()
    if kind=='fir':
        fir(b,0,0,0,1.0,.3,('#1F5D50','#236652','#2A7257','#328059','#3A8A5C'),7); return b
    c1,c2,c3={'oak':('#5C9A48','#4C8A48','#6BA84C'),'aut':('#D9702C','#BE4E26','#E88A38'),'pink':('#D9708A','#B8587E','#E58A9C')}[kind]
    b.cyl((0,0,-.02),(.01,0,.22),.055,.042,'#5A3B2C',7); b.cyl((.01,0,.22),(0,0,.5),.042,.02,'#5A3B2C',6)
    for a,z,l in((.3,.24,.2),(2.5,.28,.17),(4.4,.3,.18)): b.cyl((.005,0,z-.03),(l*.8*math.cos(a),l*.8*math.sin(a),z+.13),.02,.009,'#5A3B2C',5)
    for p,r,c in(((0,0,.66),.26,c1),((.16,.05,.48),.19,c2),((-.13,.10,.52),.17,c2),((-.05,-.15,.50),.17,c1),((.06,.05,.84),.16,c3)): b.ico(p,r,c,2,.30,(1,1,.95))
    return b
def fir(b,x,y,z,h,rz=0,c=('#1D5A50','#236652','#2E7A56','#3C8A5A','#4B9A5E'),n=8):
    b.cyl((x,y,z-.1*h/8),(x,y,z+h*.9),h*.032,h*.01,'#5E4030',7)
    for i in range(n):
        u=i/(n-1); r=h*(.25*(1-u)+.035); z0=z+h*(.14+.72*u); hh=h*.19; m=11; g=random.Random(i*7+int(x*10)); v=[]
        for k in range(m*2): a=math.pi*k/m+i*.7+rz; q=r*(1 if k%2 else .66)*g.uniform(.88,1.1); v.append((x+q*math.cos(a),y+q*math.sin(a),z0-(.30 if k%2 else .10)*r+g.uniform(-.03,.03)*h/8))
        v+=[(x,y,z0+hh),(x,y,z0+.05*h)]; b.add(v,[(k,(k+1)%(2*m),2*m) for k in range(2*m)]+[((k+1)%(2*m),k,2*m+1) for k in range(2*m)],c[min(4,int(u*5))],mt=3,j=.12)
def clouds():
    b=MB(); g=random.Random(12); az=lambda d,r,z:(r*math.sin(math.radians(d)),r*math.cos(math.radians(d)),z)
    L_=[(-21,6000,1500,1.0),(-7,7000,1250,.8),(3,8000,1950,1.1),(27,6500,1350,1.05),(-30,6500,900,.7),(20,9000,900,.6),(-3,9000,760,.6),(33,8000,2300,1.0),(-14,8000,2350,.9)]
    L_+=[(d,g.uniform(6500,8500),g.uniform(900,2300),g.uniform(.6,1.1)) for d in(52,70,88,107,125,150,176,200,223,246,268,290,312)]
    for d,r,z,s in L_:
        c=az(d,r,z); n=g.randint(7,10)
        for i in range(n): u=(i/(n-1)-.5)*2; q=g.uniform(130,230)*s*(1.25-abs(u)); a=math.radians(-d); L=u*640*s; b.ico((c[0]+L*math.cos(a),c[1]+L*math.sin(a),c[2]+g.uniform(-15,45)*s),q,'#ffffff',2,.22,(1.5,1,.80),flat=-.18,rz=a)
    return b
def bird():
    b=MB(); f=.35
    for sx in(-1,1): b.add([(0,0,0),(sx*1.1,.2,f),(sx*2.3,-.1,f*.35),(sx*1.0,-.5,f*.7)],[(0,1,2,3)],'#2A2440')
    return b
def scatter(n_far=5200,keep=()):
    """лес: [(порода, x, y, z, поворот, размер, оттенок)]. keep — круги без деревьев"""
    g=np.random.default_rng(9); out=[]
    def pick(x,y,limit,mapped):
        r=np.hypot(x,y); az=np.degrees(np.arctan2(x,y)); m=fbm(x/110,y/110,101,3); z=H0(x,y); sl=np.hypot(H0(x+3,y)-z,H0(x,y+3)-z)/3
        dr=np.minimum(dist(LOOP,x,y,True)[0],dist(SPUR,x,y)[0]); dense=np.where((az>19)&(az<120),.63,.53); ok=(m>dense)|(g.random(len(x))<.035); ok&=(dr>9.5+np.maximum(r-300,0)*.012)&(z>FL+2.6)&(sl<.55)&(z<FL+230)
        pl,_=plateau(x,y); ok&=(np.hypot(x+7,y+2)>30)
        for o,k in((TOWN,1.12),(STATION,1.15),(CAMP,1.08)): ok&=np.hypot((x-o['c'][0])/o['r'][0],(y-o['c'][1])/o['r'][1])>k
        for cx,cy,cr in keep: ok&=np.hypot(x-cx,y-cy)>cr
        k=np.flatnonzero(ok)[:limit]; q=fbm(x[k]/260,y[k]/260,111,2); u=g.random((len(k),3))
        for i,qq,(a,b,c) in zip(k,q,u):
            A=az[i]; kind='fir' if (qq<.56 and (A<16 or A>120)) or a<.25 else ('aut' if 16<A<120 or b<.45 else('pink' if c<.16 else 'oak'))
            s=(7.5+r[i]*.0075)*g.uniform(.7,1.35)*(1 if kind=='fir' else .85); out.append((kind,x[i],y[i],z[i]-.3,g.uniform(0,6.3),s,g.uniform(.8,1.2)))
    # на карте: равномерно, как в лесу
    n=26000; pick(g.uniform(X0,X1,n),g.uniform(Y0,Y1,n),6000,True); near=len(out)
    # рощи, которые видно с поляны: осенняя справа внизу, ельник под обрывом
    for (cx,cy),(rx,ry),kind,n in(((62,72),(17,24),'aut',46),((100,95),(18,20),'aut',40),((30,120),(26,24),'fir',60),((-22,215),(9,40),'fir',26),((45,240),(22,8),'fir',22),((130,215),(34,26),'aut',44)):
        q=g.normal(0,.55,(n*3,2)); x=cx+q[:,0]*rx; y=cy+q[:,1]*ry; ok=np.minimum(dist(LOOP,x,y,True)[0],dist(SPUR,x,y)[0])>6.5
        for o in(TOWN,STATION,CAMP): ok&=np.hypot((x-o['c'][0])/o['r'][0],(y-o['c'][1])/o['r'][1])>1.08
        z=H(x,y); ok&=z>FL+2
        for i in np.flatnonzero(ok)[:n]: k=kind if g.random()<.85 else 'fir'; out.append((k,x[i],y[i],z[i]-.3,g.uniform(0,6.3),8*g.uniform(.7,1.3),g.uniform(.8,1.2)))
    near=len(out)
    # дальше: реже с расстоянием
    n=60000; a=np.radians(np.where(g.random(n)<.7,g.uniform(-42,42,n),g.uniform(42,318,n))); r=np.exp(g.uniform(np.log(200),np.log(2300),n)); x,y=r*np.sin(a),r*np.cos(a); k=(x<X0)|(x>X1)|(y<Y0)|(y>Y1); pick(x[k],y[k],n_far,False)
    print('деревья: на карте',near,'дальше',len(out)-near); return out
