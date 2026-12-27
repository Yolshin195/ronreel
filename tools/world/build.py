"""Собрать мир «сумерки» для ronreel: assets/worlds/dusk/.

    python3 -m pip install bpy scipy        # один раз
    python3 tools/world/build.py [всё | части через запятую: pieces,far,chunks,world]

Что получается:
- pieces.glb  — повторяемые предметы (деревья в 3 подробностях, фургоны, пламя...);
- far.glb     — всё за границей карты: горы, вода, колесо, облака;
- chunks/<i>_<j>.glb + .ron — квадрат карты 64x64 м: земля с дорогой и список предметов;
- world.ron   — вид (небо, дымка), список квадратов, дорога, именованные места.
"""
import sys, os, time, re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from land import *; import camp, glb, vehicles
try: import town
except ImportError: town=None
import village; TINT.append(village.ground_tint)
HOMES=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','assets','homes')
OUT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','assets','worlds','dusk')
K=[KIND[k] for k in('matte','glow','fire','leaf')]
def one(f,*a,kinds=K):
    """сетка из функции: она или возвращает MB, или наполняет данную"""
    if f.__code__.co_varnames[:f.__code__.co_argcount][:1]==('b',): b=MB(); f(b,*a)
    else: b=f(*a)
    return b.tris(kinds)
def lo_tree(kind):
    b=MB()
    if kind=='fir':
        for z,r,h,c in((.10,.25,.55,'#235F51'),(.48,.16,.52,'#35825A')): b.add([(r*math.cos(2*math.pi*i/5+z),r*math.sin(2*math.pi*i/5+z),z) for i in range(5)]+[(0,0,z+h)],[(i,(i+1)%5,5) for i in range(5)],c)
    else: b.ico((.05,.02,.58),.33,{'oak':'#558F48','aut':'#CC6229','pink':'#CC6A84'}[kind],1,.2,(1,1,1.05)); b.cyl((0,0,0),(0,0,.35),.06,.04,'#5A3B2C',3)
    return b
def pieces():
    m={}; leaf=[KIND['leaf']]+K[1:]
    for k in('fir','oak','aut','pink'):
        for s,f in(('hi',near_tree),('mid',cone_tree),('lo',lo_tree)): m[f'{k}_{s}']=one(f,k,kinds=leaf)
    m.update(vehicles.pieces(HOMES+'/shells'))
    m['bird']=one(bird); m['traveller']=one(camp.hero); m['flames']=one(camp.flames); m.update({k:b.tris(K) for k,b in camp.hero_parts().items()})
    if town: m.update(town.pieces(one,K))
    return m
r3=lambda v:round(float(v),3)
def item(name,x,y,z,yaw=0,s=1,tint=1): return f'("{name}", {r3(x)}, {r3(z)}, {r3(-y)}, {r3(math.degrees(yaw)%360)}, {r3(s)}, {r3(tint)})'
key=lambda x,y:(int(np.floor(x/CH)),int(np.floor(y/CH)))
def contents():
    """предметы, огни и дымы по квадратам (None — за границей карты)"""
    I={};F={};L={};S_={}
    put=lambda D,x,y,s:D.setdefault(key(x,y) if in_map(key(x,y)) else None,[]).append(s)
    def old(k,x,y,z,a=0,s=1,t=1):
        """то, что стояло до деревни: с просёлка убрать, остальное — на новую высоту"""
        if key(x,y) in VKEYS: return
        if x<-150 and y<-60:
            if vil_near([x],[y])[0]<(8 if k in('fir','oak','aut','pink') else 3.4): return
            z+=h1(x,y)-float(H0(np.array([x]),np.array([y]))[0])
        put(I,x,y,item(k,x,y,z,a,s,t))
    for t_ in scatter(keep=town.CLEAR if town else ()): old(*t_)
    for x,y,h,a in camp.FIRS: put(I,x,y,item('fir',x,y,g1(x,y),a,h))
    hx,hy,hr=camp.HERO; put(I,hx,hy,item('traveller',hx,hy,camp.hero_z(),math.radians(hr)))
    for n_,x,y,z,h,a in camp.grove(): put(I,x,y,item(n_,x,y,z-(.25 if n_=='fir' else 0),a,h))
    fx,fy=FIRE; fire=lambda x,y,z,s,p:put(F,x,y,f'(at: ({r3(x)}, {r3(z)}, {r3(-y)}), size: {r3(s)}, power: {r3(p)})'); fire(fx,fy,g1(fx,fy),1,275)
    lamp=lambda x,y,z,p,c,rg:put(L,x,y,f'(at: ({r3(x)}, {r3(z)}, {r3(-y)}), power: {r3(p)}, color: ({c[0]}, {c[1]}, {c[2]}), range: {r3(rg)})')
    smoke=lambda x,y,z,h,w:put(S_,x,y,f'(at: ({r3(x)}, {r3(z)}, {r3(-y)}), height: {r3(h)}, width: {r3(w)})')
    W=(1,.62,.26)
    g=random.Random(4); n=0
    # лагеря других игроков за границей карты и пара рядом
    for x,y,k,s in((196,480,3,2.4),(118,564,3,2.7),(-85,360,2,2.1),(150,640,4,2.9),(20,760,3,3.2),(-112,250,2,1.6)):
        z=h1(x,y)+.2; fire(x,y,z,2.0*s,4500*s*s); smoke(x,y,z+1,22*s,2.2*s)
        for i in range(k): a=.7+2*math.pi*i/k+g.uniform(-.2,.2); q=6.2*s; X,Y=x+q*math.cos(a),y+q*math.sin(a)*.9; put(I,X,Y,item(f'van_{n%4}',X,Y,h1(X,Y),a+math.pi/2+g.uniform(-.3,.3),s)); n+=1
    for i,s in((58,2.2),(84,2.6),(110,3.0),(134,3.4),(158,3.8),(182,4.1)):
        p=SPUR[i];d=SPUR[i+1]-SPUR[i-1]; a=math.atan2(d[1],d[0]); put(I,p[0],p[1],item(f'van_{n%4}',p[0],p[1],SZ[i]+.5,a,s)); n+=1; q=p+np.array((math.cos(a),math.sin(a)))*9*s; lamp(q[0],q[1],SZ[i]+2.5*s,1000*s*s,(1,.74,.42),30*s)
    for i in range(44):
        a=g.uniform(0,6.28); r=g.uniform(20,150); x,y=300+r*math.cos(a)*1.25,1240+r*math.sin(a)*.8; put(I,x,y,item(f'van_{g.randrange(4)}',x,y,h1(x,y),g.uniform(0,6.3),g.uniform(3.4,5)))
    lamp(250,1200,h1(250,1200)+14,2e5,(1,.5,.18),260)
    for d,e,r,s in((6,8.6,900,5),(7.2,9.4,950,5),(5,9.9,920,4.4),(8.4,8.3,980,4.6),(3.8,8.9,960,4)): put(I,r*math.sin(math.radians(d)),r*math.cos(math.radians(d)),item('bird',r*math.sin(math.radians(d)),r*math.cos(math.radians(d)),r*math.tan(math.radians(e)),0,s))
    if town: town.place(old,fire,lamp,smoke)
    village.place(lambda *a:put(I,a[1],a[2],item(*a)),fire,smoke)
    return I,F,L,S_
def ron_chunk(k,D): return 'Chunk(\n'+''.join(f'    {n}: [\n'+''.join(f'        {s},\n' for s in d.get(k,[]))+'    ],\n' for n,d in zip(('items','fires','lamps','smokes'),D))+')\n'
STYLE=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'style.ron')).read()
def world_ron(keys):
    P=lambda x,y,z:f'({r3(x)}, {r3(z)}, {r3(-y)})'; pl={'fire':(FIRE[0],FIRE[1],g1(*FIRE),0),'traveller':(camp.HERO[0],camp.HERO[1],camp.hero_z(),camp.HERO[2]),'station':(*STATION['c'],STATION['z'],0),'town':(*TOWN['c'],TOWN['z'],0),'camp':(*CAMP['c'],CAMP['z'],0)}
    if town: pl.update(town.places())
    return ('// Собрано tools/world/build.py. Вид (style) правится в tools/world/style.ron.\nWorld(\n    chunk: %d.0,\n'%CH+STYLE+'    chunks: ['+', '.join(f'({i}, {j})' for i,j in keys)+'],\n'
        +'    // именованные места: где, поворот вокруг вертикали (градусы)\n    places: {\n'+''.join(f'        "{n}": (at: {P(x,y,z)}, yaw: {r3(a)}),\n' for n,(x,y,z,a) in pl.items())+'    },\n    // кольцевая дорога, середина полотна\n    road: ['+', '.join(P(x,y,z+.07) for (x,y),z in zip(LOOP,LZ))+'],\n    // просёлок к дальней деревне, начинается на кольце\n    lane: ['+', '.join(P(x,y,z+.03) for (x,y),z in list(zip(VIL,VZ))[::3])+'],\n    // кто едет по кольцу: модель, где (доля круга), скорость м/с (минус — навстречу)\n    traffic: ['+', '.join(f'("van_{k}", {a}, {v})' for k,a,v in((0,.305,7.5),(1,.44,-7),(2,.60,7.5),(3,.72,-8),(1,.93,7),(0,.13,-7.5)))+'],\n)\n')
def rim():
    """край обрыва на поляне: ломаные, за которые не шагнуть"""
    E=np.array(EDGE,float); n=len(E); P=np.concatenate([E[i]+(E[(i+1)%n]-E[i])*np.linspace(0,1,5)[:-1,None] for i in range(n)]); D=np.roll(P,-1,0)-np.roll(P,1,0); N=np.stack([-D[:,1],D[:,0]],1)/np.linalg.norm(D,axis=1)[:,None]; q=P+N*.22; q=np.where((sdist(EDGE,*q.T)>0)[:,None],q,P-N*.22)
    ok=plateau(*P.T)[0]<.93; out=[];cur=[]
    k=int(np.flatnonzero(~ok)[0])                       # начинаем с места, где обрыва нет
    for i in list(range(k,len(P)))+list(range(k+1)):
        if ok[i]: cur.append((*q[i],g1(*q[i])))
        elif cur: out.append(cur); cur=[]
    return [c for c in out if len(c)>1]
def starts():
    a,b,c=[H_ for H_ in(STATION,TOWN,CAMP)]; hx,hy,hr=camp.HERO
    L=[('glade','Поляна',.55,-2.1,g1(.55,-2.1)+.05,-20),('town','Городок',44,268,None,-25),('station','Заправка',94,133,None,-60),('camp','Стоянка',2,199,None,-80),('road','Дорога у поляны',-13,-27,None,10),('forest','Сказочный лес',158,56,-41.7,-38)]
    return [(k,n,x,y,h1(x,y)+.05 if z is None else z,r) for k,n,x,y,z,r in L]
def walk_ron(keys):
    P=lambda x,y,z:f'({r3(x)}, {r3(z)}, {r3(-y)})'
    return ('// Собрано tools/world/build.py: ходьба по карте.\nWalk(\n    // откуда начать: ключ, название, где ноги, куда смотрит\n    starts: [\n'+''.join(f'        ("{k}", "{n}", {P(x,y,z)}, {r}),\n' for k,n,x,y,z,r in starts())
        +'    ],\n    // места без клавиши и без названия на экране: только --walk <ключ>\n    hidden: [\n        ("village", "", '+P(*village.L_(1,44),VZ0+.05)+', 180),\n        ("fork", "", '+P(*VIL[4],VZ[4]+.1)+', 80),\n    ],\n    // квадраты карты, по которым можно ходить\n    squares: ['+', '.join(f'({i}, {j})' for i,j in keys)+'],\n    // край обрыва\n    edges: [\n'+''.join('        ['+', '.join(P(*p) for p in c)+'],\n' for c in rim())+f'    ],\n    limits: ({X0+3}, {X1-3}, {-Y1+3}, {-Y0-3}),\n    water: {FL-.45},\n    // кадр заставки: камера, поворот, наклон, угол\n    photo: ((0, 3.8, 12), 0, -4.5, 39.76),\n)\n')
def map_ron():
    """что стоит на карте из набора домов: assets/homes/map.ron"""
    P=lambda x,y,z:f'({r3(x)}, {r3(z)}, {r3(-y)})'; g=random.Random(31); x,y=STATION['c']; z=STATION['z']; hx,hy,hr=HOUSE; it=[]
    for r,row in enumerate(('ccbcb','cbcc','bb')):          # штабель у стены: стоит и без физики
        for i,k in enumerate(row):
            X,Y=x+8+.62*i+.1*r,y-10+.62*r; it.append(('crate' if k=='c' else 'barrel',X,Y,z+.02+(.21 if k=='c' else .30)))
            if k=='c' and (i+r)%2==0: it.append(('crate',X+.03,Y,z+.65))
    fx,fy=FIRE; it+=[('ball_play',fx-2.6,fy+.9,g1(fx-2.6,fy+.9)+.15),('crate',-6.6,-1.2,g1(-6.6,-1.2)+.23)]
    lx,ly=fx-1.48,fy-.85
    seat=lambda k,l,x,y,ex,ey,ez,yaw,ox,oy:f'        (key: "{k}", label: "{l}", kind: Sit, at: {P(x,y,g1(x,y))}, eye: {P(ex,ey,ez)}, yaw: {yaw}, pitch: -8, exit: {P(ox,oy,g1(ox,oy))}, reach: 1.4),\n'
    chairs=[]                                               # два кресла у костра: в них сидят перед телефоном
    for k,l,cx,cy,q in(('chair_left','Сесть в левое кресло',-1.59,-1.69,37),('chair_right','Сесть в правое кресло',-.65,-1.23,18)):
        z0=g1(cx,cy); a=math.radians(q); fx_,fy_=math.sin(a),-math.cos(a)
        it.append(('camp_chair',cx,cy,z0,q)); chairs.append(f'        (key: "{k}", label: "{l}", kind: Sit, at: {P(cx,cy,z0)}, eye: {P(cx+.02*fx_,cy+.02*fy_,z0+1.16)}, yaw: {q-180}, pitch: -2, exit: {P(cx+.75*fx_,cy+.75*fy_,g1(cx+.75*fx_,cy+.75*fy_))}, reach: 1.3),\n')
    return ('// Собрано tools/world/build.py: дома, вещи и места на большой карте.\n(\n    spawn: '+P(.55,-2.1,g1(.55,-2.1)+.05)+f',\n    spawn_yaw: -20,\n    homes: [\n        (home: "bus_glade", at: {P(hx,hy,0)}, yaw: {hr}),\n        (home: "claude", at: {P(22.,173.7,CAMP["z"]+.107)}, yaw: 180),   // дощатый дом рядом со стоянкой\n    ],\n    items: [\n'
        +''.join(f'        (model: "{n}", at: {P(x,y,z)}, yaw: {yaw[0] if yaw else g.randrange(-5,6)}),\n' for n,x,y,z,*yaw in it)+'    ],\n    seats: [\n'+seat('log','Сесть у костра',lx,ly,lx,ly,g1(lx,ly)+1.22,-35,lx-.5,ly-.6)+''.join(chairs)+'    ],\n    colliders: [],\n    lights: [],\n)\n')
def bus_glade():
    """автобус на поляне: тот же bus.ron, но стол и кресла заставки вместо вещей снаружи и свет заставки"""
    s=open(HOMES+'/bus.ron').read(); a=s.index('    items: ['); b=s.index('    ],',a)
    keep=[l for l in s[a:b].split('\n')[1:] if l.strip() and float(re.search(r'at: \([^,]+, ([^,]+),',l)[1])>.6]; s=s[:a]+'    items: [\n'+'\n'.join(keep)+'\n'+s[b:]
    seat=lambda k,x,y,yaw,ox:f'        (key: "{k}", label: "Сесть под тентом", kind: Sit, at: ({x}, 0, {-y}), eye: ({x}, 1.12, {-y}), yaw: {yaw}, pitch: -5, exit: ({ox}, 0, {round(-y+.9,2)}), reach: 1.4),'
    s=re.sub(r'.*key: "awning",.*',seat('awning',-3.3,-2.1,-75,-3.3),s); s=re.sub(r'.*key: "awning2",.*',seat('awning2',-1.57,-2.2,68,-1.3),s)
    a=s.index('    lights: ['); b=s.index('    ],',a); s=s[:a]+'    lights: [\n'+''.join(f'        (at: ({x}, {z}, {-y}), color: (1, 0.66, 0.32), power: {e}000, range: {rg}, shadow: false),\n' for x,y,z,e,rg in((-2.45,-2.0,1.95,22,7),(-2.17,-2.03,1.1,4,3),(-3.2,-.15,2.25,24,4),(-1.25,-.15,2.25,28,4),(.65,-.15,2.25,28,4),(1.95,-.2,2.2,22,3.4)))+s[b:]
    return '// Собрано tools/world/build.py из bus.ron. Править там.\n'+s.replace('name: "bus"','name: "bus_glade"')
if __name__=='__main__':
    t=time.time(); what=(sys.argv[1] if len(sys.argv)>1 else 'pieces,far,chunks,world').split(','); os.makedirs(OUT+'/chunks',exist_ok=True); say=lambda *a:print('%5.1f с'%(time.time()-t),*a,flush=True)
    old=[(i,j) for i in range(X0//CH,X1//CH) for j in range(Y0//CH,Y1//CH)]; keys=old+sorted(VKEYS)
    if 'pieces' in what: s=glb.write(OUT+'/pieces.glb',pieces()); say('pieces',s)
    rd=roads() if 'far' in what or 'chunks' in what else {}; say('дороги')
    st_=rng.getstate(); vr,vp,vc=(village.dirt_road(),village.plaza_parts(),village.creek_parts()) if 'chunks' in what else ({},{},{}); rng.setstate(st_)   # старые квадраты не меняются
    if 'far' in what:
        fr=MB()
        for k,b in rd.items():
            if not in_map(k): [fr.raw(v,[],[]) for v in b.v]; fr.f+=[tuple(i+fr.n-b.n for i in q) for q in b.f]; fr.c+=b.c; fr.m+=b.m
        stone=[KIND['stone'],KIND['glow'],KIND['fire'],KIND['leaf']]
        say('far',glb.write(OUT+'/far.glb',{'land':far_land(lambda P,F:village.patch_far(P,F,set(keys))).tris([0]),'water':water().tris([KIND['water']]),'wheel':one(wheel,kinds=stone),'road':fr.tris(ROAD_KINDS),'clouds':clouds().tris([KIND['cloud']])}))
    if 'chunks' in what:
        mb,st,gr=camp.meadow(); tot=0
        for k in keys:
            b=ground(*k); k in VKEYS and village.skirt(*k,b,set(keys)); m={'ground':b.tris([0])}
            if k in rd: m['road']=rd[k].tris(ROAD_KINDS)
            if k in vr:
                p,c=vr[k].tris([0]); m['road']=(np.concatenate([m['road'][0],p]),np.concatenate([m['road'][1],c])) if 'road' in m else (p,c)
            if k in vp: m['plaza']=vp[k].tris([0])
            if k in vc:
                if vc[k][0].f: m['creek']=vc[k][0].tris([KIND['water']])
                if vc[k][1].f: m['stones']=vc[k][1].tris([0])
            if town and k in town.GROUND: m['plaza']=town.GROUND[k]().tris(K)
            if k==(-1,-1): m['meadow']=mb.tris(K); m['wires']=st.tris(K); m['grass']=gr.tris([KIND['leaf']])
            tot+=sum(glb.write(f'{OUT}/chunks/{k[0]}_{k[1]}.glb',m).values())
        say('квадраты',len(keys),'треугольников',tot)
    if 'world' in what:
        D=contents(); say('предметы',sum(map(len,D[0].values())))
        for k in keys: open(f'{OUT}/chunks/{k[0]}_{k[1]}.chunk.ron','w').write(ron_chunk(k,D))
        open(f'{OUT}/chunks/far.chunk.ron','w').write(ron_chunk(None,D)); open(OUT+'/dusk.world.ron','w').write(world_ron(keys)); open(OUT+'/dusk.walk.ron','w').write(walk_ron(keys)); open(HOMES+'/map.ron','w').write(map_ron()); open(HOMES+'/bus_glade.ron','w').write(bus_glade()); open(OUT+'/dusk.village.ron','w').write(village.village_ron()); [open(HOMES+f'/{n}.ron','w').write(village.home_ron(n)) for n,_,_ in village.HOMES_]; say('world.ron')
