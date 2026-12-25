"""Городок, заправка, стоянка и мелочи вдоль дороги.

Дома собраны из настоящих стен с проёмами: этаж 2,9 м, дверь 0,95 x 2,1 м,
окна 0,95 x 1,2 м на высоте 0,95 м — под героя 1,7 м. Внутри пусто, пол и
проём двери на месте, поэтому интерьер можно добавить любому. В кафе на
площади уже можно зайти: дверь открыта, внутри стойка и столы.
Начало координат дома — середина пола, фасад смотрит на -Y."""
from layout import *
from land import PAL
from camp import garland
WD,WD2,DK,ST,ST2='#B9794A','#8A5636','#2B2833','#8D7A80','#776572'
FLOOR=2.9; TH=.22
def wall(b,L,h,z,holes,col,M,lod,glow=True,shut=None,ins=None):
    """стена вдоль X, наружу -Y. holes: (x, низ, ширина, высота, 'win'|'door'|'shop'|'open')"""
    b.M=M; P=lambda x0,x1,z0,z1,c,y=0,t=TH,j=.04:b.box(((x0+x1)/2,y,(z0+z1)/2),(x1-x0,t,z1-z0),c,j=j)
    if lod: P(-L/2,L/2,z,z+h,col)
    else:
        x=-L/2
        def planks(x0,x1,z0,z1):
            n=max(1,round((z1-z0)/.42))
            for i in range(n): P(x0,x1,z0+(z1-z0)*i/n,z0+(z1-z0)*(i+1)/n-.012,col,j=.05)
            if ins: P(x0,x1,z0,z1,ins,y=TH/2+.02,t=.04)
        for hx,hz,hw,hh,k in sorted(holes):
            if hx-hw/2-x>.01: planks(x,hx-hw/2,z,z+h)
            if hz-z>.02: planks(hx-hw/2,hx+hw/2,z,hz)
            if z+h-hz-hh>.02: planks(hx-hw/2,hx+hw/2,hz+hh,z+h)
            x=hx+hw/2
        if L/2-x>.01: planks(x,L/2,z,z+h)
    for hx,hz,hw,hh,k in holes:
        o=-TH/2
        if lod:
            if k!='open': b.box((hx,o-.02,hz+hh/2),(hw,.04,hh),'#FFA94A' if k!='door' else WD2,mt=1 if k!='door' else 0,j=.03)
            continue
        fr=.09
        for s in(-1,1): b.box((hx+s*(hw/2+fr/2),o-.03,hz+hh/2),(fr,.12,hh+2*fr),WD)
        b.box((hx,o-.03,hz+hh+fr/2),(hw+2*fr,.14,fr),WD)
        if k=='door':
            b.box((hx,0,hz+hh/2),(hw,.07,hh),shut or '#E2743A'); 
            for i in(-1,1): b.box((hx+i*hw*.24,-.05,hz+hh*.3),(hw*.36,.03,hh*.42),WD2)
            b.box((hx,-.05,hz+hh*.76),(hw*.62,.03,hh*.26),'#FFB85A',mt=1,j=0); b.ico((hx+hw*.38,-.08,hz+hh*.47),.04,'#F2D48A',1,0); b.box((hx,o-.42,hz-.09),(hw+.7,.8,.16),ST)
        elif k=='open':
            b.box((hx-hw/2,o-hw*.48,hz+hh/2),(.06,hw*.95,hh),shut or '#E2743A'); b.box((hx,o-.42,hz-.09),(hw+.7,.8,.16),ST)
        else:
            b.box((hx,o-.05,hz-fr/2),(hw+.26,.20,fr),WD)
            if glow: b.box((hx,.02,hz+hh/2),(hw,.03,hh),'#FFA94A',mt=1,j=.04)
            n=3 if k=='shop' else 1
            for i in range(1,n+1): b.box((hx-hw/2+hw*i/(n+1),0,hz+hh/2),(.05,.08,hh),WD)
            b.box((hx,0,hz+hh*.62),(hw,.07,.045),WD)
            if k=='win' and shut:
                for s in(-1,1): b.box((hx+s*(hw/2+.33),o-.03,hz+hh/2),(.42,.06,hh+.08),shut,j=.06)
    b.M=Matrix.Identity(4)
def gable_roof(b,w,d,z,h,cols,lod,ov=.5,trim='#F4E3BF',g=None):
    """двускатная, конёк вдоль X"""
    sl=math.atan2(h,d/2); Ls=math.hypot(h,d/2)+ov/math.cos(sl); X=w/2+ov; g=g or random.Random(3)
    for sy in(-1,1):
        f=lambda s,o:(sy*(s*math.cos(sl)+o*math.sin(sl)),z+h+.08-s*math.sin(sl)+o*math.cos(sl))
        rows=1 if lod else max(4,round(Ls/.62)); 
        for i in range(rows):
            s0,s1=Ls*i/rows,Ls*(i+(1 if lod else 1.22))/rows; n=1 if lod else round(2*X/.95)
            for k in range(n+(0 if lod else i%2)):
                a=max(-X,-X+2*X*(k-.5*(i%2 if not lod else 0))/n); c=min(X,-X+2*X*(k+1-.5*(i%2 if not lod else 0))/n)
                if c-a<.05: continue
                y0,z0=f(s0,.02);y1,z1=f(s1,.09 if not lod else .02);y2,z2=f(s1,-.06);y3,z3=f(s0,-.06); q=0 if lod else .012
                b.add([(a+q,y0,z0),(c-q,y0,z0),(c-q,y1,z1),(a+q,y1,z1),(a+q,y3,z3),(c-q,y3,z3),(c-q,y2,z2),(a+q,y2,z2)],[(0,1,2,3),(7,6,5,4),(3,2,6,7),(0,3,7,4),(2,1,5,6)],cols[g.randrange(len(cols))],j=.10)
        if not lod:
            for x in(-X,X): b.path([(x,)+f(-.02,-.02),(x,)+f(Ls+.05,-.02)],.07,trim,5)
    if not lod: b.box((0,0,z+h+.15),(2*X+.06,.26,.11),cols[0])
ROOFS={'red':('#C9523A','#D9643C','#B8452F'),'teal':('#2F7F86','#38929A','#27696F'),'plum':('#7A5A9A','#8A6AAC','#694C88'),'gold':('#D9983A','#E5AA4C','#C7842E'),'brown':('#8E5B42','#A06A4C','#7C4C38')}
def house(b,w,d,floors,wallc,roof,lod=False,shut='#2C9290',gh=2.4,shop=False,door=0.,seed=1,enter=False,porch=False,chim=True):
    g=random.Random(seed); base=.35; q=lambda x,y,a:T((x,y,0))@R(a,'Z')
    b.box((0,0,base/2-.4),(w+.16,d+.16,base+.8),ST,j=.05)                                     # цоколь, уходит в землю
    b.box((0,0,base+.02),(w-.1,d-.1,.05),'#B98A5C')
    for f in range(floors):
        z=base+f*FLOOR; H_=FLOOR if f or not enter else FLOOR; n=max(1,int((w-1)/2.3)); xs=[(i-(n-1)/2)*(w-1.0)/n for i in range(n)]; di=min(range(n),key=lambda i:abs(xs[i]-door*w)); fr=[]
        for i,x in enumerate(xs):
            if f==0 and i==di: fr.append((x,z,.95,2.1,'open' if enter else 'door'))
            elif f==0 and shop: fr.append((x,z+.6,min(1.9,(w-1.0)/n-.3),1.75,'shop'))
            else: fr.append((x,z+.95,.95,1.2,'win'))
        m=max(1,int((d-1)/2.6)); ys=[(i-(m-1)/2)*(d-1.0)/m for i in range(m)]; side=[(x,z+.95,.95,1.2,'win') for x in ys]; bk=[(x,z+.95,.95,1.2,'win') for x in xs]; ins='#E9D3A6' if enter else None; gl=not enter
        wall(b,w,H_,z,fr,wallc,q(0,-d/2+TH/2,0),lod,gl,shut,ins); wall(b,w,H_,z,bk,wallc,q(0,d/2-TH/2,math.pi),lod,gl,shut,ins); wall(b,d-2*TH,H_,z,side,wallc,q(w/2-TH/2,0,math.pi/2),lod,gl,shut,ins); wall(b,d-2*TH,H_,z,side,wallc,q(-w/2+TH/2,0,-math.pi/2),lod,gl,shut,ins)
        b.box((0,0,z+H_-.06),(w-.3,d-.3,.10),'#A8794E')                                          # перекрытие
        if not lod:
            if f: b.box((0,0,z),(w+.14,d+.14,.16),WD)
            for x in(-1,1):
                for y in(-1,1): b.box((x*w/2,y*d/2,z+H_/2),(.2,.2,H_),WD)
    zt=base+floors*FLOOR
    for sx in(-1,1):                                                                           # фронтоны
        x=sx*(w/2-TH/2); k=1 if lod else 5
        for i in range(k):
            u0,u1=i/k,(i+1)/k-(0 if lod else .012); w0,w1=d/2*(1-u0),d/2*(1-u1); z0,z1=zt+gh*u0,zt+gh*u1; t=TH/2; b.add([(x-t,-w0,z0),(x+t,-w0,z0),(x+t,w0,z0),(x-t,w0,z0),(x-t,-w1,z1),(x+t,-w1,z1),(x+t,w1,z1),(x-t,w1,z1)],[(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],wallc if i%2 else shut,j=.05)
        if gh>1.8: b.box((x+sx*(t+.02),0,zt+gh*.36),(.05,.75,.75),'#FFB85A',mt=1,j=0); lod or (b.box((x+sx*(t+.05),0,zt+gh*.36),(.05,.05,.8),WD),b.box((x+sx*(t+.05),0,zt+gh*.36),(.05,.8,.05),WD))
    gable_roof(b,w,d,zt,gh,ROOFS[roof],lod,g=g)
    if chim: x=(w*.28 if seed%2 else -w*.28); b.box((x,d*.18,zt+gh*.9),(.62,.62,gh*1.1+.3),ST); lod or b.box((x,d*.18,zt+gh*1.45+.15),(.78,.78,.16),ST2)
    if lod: return
    if shop:                                                                                   # полосатый навес
        for i in range(int(w/.55)):
            x=-w/2+.55*(i+.5)+.1; b.add([(x-.275,-d/2-.05,base+2.95),(x+.275,-d/2-.05,base+2.95),(x+.275,-d/2-1.35,base+2.4),(x-.275,-d/2-1.35,base+2.4)],[(0,1,2,3)],(shut,'#F4E3BF')[i%2],j=.03)
    if porch:
        for x in(-w*.42,w*.42): b.box((x,-d/2-1.7,1.5),(.14,.14,2.5),WD)
        b.box((0,-d/2-.95,2.78),(w*.95,1.95,.10),ROOFS[roof][0]); b.box((0,-d/2-.95,.14),(w*.95,1.9,.18),'#A8794E')
    for i in range(2 if not enter else 0): b.ico((g.uniform(-w/2,w/2),-d/2-.45,.25),g.uniform(.3,.5),('#4C9A50','#6BA84C','#D9708A')[g.randrange(3)],1,.2,mt=3)
def cafe(b,lod=False):
    """сюда можно зайти: зал 8,2 x 6 м, стойка, полки, столы, лампы"""
    w,d=9,7; house(b,w,d,1,'#F2D7A8','red',lod,'#2C9290',2.6,shop=True,door=0.,seed=4,enter=True)
    if lod: return
    z=.40; b.box((2.9,.9,z+.52),(.65,3.4,1.04),WD2); b.box((2.9,.9,z+1.07),(.8,3.6,.07),'#D9A05C'); b.box((4.1,.9,z+1.1),(.35,3.6,2.2),WD)      # стойка, шкаф
    g=random.Random(6)
    for i in range(3):
        for k in range(9): b.cyl((3.86,-.7+k*.4,z+.62+i*.6),(3.86,-.7+k*.4,z+.62+i*.6+g.uniform(.16,.32)),.07,.06,('#C9485B','#2F8F8B','#F2A65A','#F4E3BF','#7A5BA0')[g.randrange(5)],6)
    b.box((2.9,2.2,z+1.27),(.5,.45,.36),'#C9485B'); b.cyl((2.85,1.6,z+1.1),(2.85,1.6,z+1.34),.11,.09,'#D8D4CC',8)
    for x,y in((-2.9,-1.7),(-2.9,1.6),(-.1,1.9)):
        b.cyl((x,y,z),(x,y,z+.72),.06,.06,DK,6); b.cyl((x,y,z+.72),(x,y,z+.78),.48,.48,'#D9A05C',10); b.cyl((x+.12,y,z+.78),(x+.12,y,z+.88),.05,.055,'#F4E3BF',8)
        for a in(0,2.1,4.2): X,Y=x+.85*math.cos(a+.4),y+.85*math.sin(a+.4); b.cyl((X,Y,z),(X,Y,z+.44),.05,.05,DK,5); b.cyl((X,Y,z+.44),(X,Y,z+.50),.22,.22,'#C9485B',8)
    for x,y in((-2.9,0),(1.0,.6)): b.path([(x,y,z+2.7),(x,y,z+2.2)],.015,DK,4); b.cyl((x,y,z+2.05),(x,y,z+2.25),.24,.06,'#2C9290',8); b.ico((x,y,z+2.02),.09,'#FFD28A',1,0,mt=1)
def tower(b,lod=False):
    """часовая башня на площади, 15 м"""
    b.box((0,0,.1),(5.4,5.4,1.0),ST2); b.box((0,0,4.6),(4.2,4.2,8.4),'#C9B9A8',taper=.92)
    if not lod:
        for i in range(9):
            for sx,sy in((1,1),(1,-1),(-1,1),(-1,-1)): b.box((sx*(2.06-.018*i),sy*(2.06-.018*i),.95+i*.9),(.5 if i%2 else .34,.34 if i%2 else .5,.8),ST)
    b.box((0,-2.02,1.75),(1.15,.2,2.3),WD2); b.box((0,0,8.95),(4.5,4.5,.35),WD); b.box((0,0,10.4),(3.7,3.7,2.7),'#F2E0BC')
    for k in range(4):
        M=R(k*math.pi/2,'Z'); b.M=M; b.cyl((0,-1.86,10.5),(0,-1.95,10.5),1.12,1.12,WD,14); b.cyl((0,-1.95,10.5),(0,-1.98,10.5),.96,.96,'#FFD690',14,mt=1)
        if not lod: b.box((.0,-2.0,10.78),(.09,.03,.62),DK); b.box((.24,-2.0,10.42),(.5,.03,.08),DK); [b.box((0,-1.99-.0,4.2+1.9*i),(.6,.12,1.1),'#FFA94A',mt=1) for i in(0,1)]
    b.M=Matrix.Identity(4); b.cyl((0,0,11.7),(0,0,15.6),3.25,0,'#2F7F86',4,ph=math.pi/4); b.cyl((0,0,15.4),(0,0,16.7),.05,.03,DK,5); b.add([(0,0,16.6),(.85,0,16.35),(0,0,16.1)],[(0,1,2)],'#D8433A',mt=3,w=(0,1,0))
def lamp_post(b,lod=False):
    b.cyl((0,0,-.2),(0,0,3.3),.07,.05,DK,6); b.cyl((0,0,-.1),(0,0,.35),.14,.10,DK,6); b.path([(0,0,3.25),(.55,0,3.45)],.035,DK,5); b.box((.62,0,3.2),(.26,.26,.34),'#FFD28A',mt=1,j=0); b.box((.62,0,3.41),(.36,.36,.08),DK,taper=.4)
def bench(b): b.box((0,0,.45),(1.7,.42,.06),WD); b.box((0,.24,.78),(1.7,.06,.34),WD); [b.box((x,.05,.22),(.08,.42,.44),DK) for x in(-.7,.7)]
def fountain(b):
    b.cyl((0,0,-.2),(0,0,.55),2.3,2.2,ST,14); b.cyl((0,0,.5),(0,0,.56),2.0,2.0,'#4FA3B8',14); b.cyl((0,0,.4),(0,0,1.7),.28,.2,ST2,8); b.cyl((0,0,1.55),(0,0,1.75),.5,.85,ST,12); b.cyl((0,0,1.72),(0,0,1.77),.75,.75,'#7FC4D2',12)
def stall(b):
    for x in(-1.2,1.2): [b.box((x,y,1.1),(.09,.09,2.2 if y<0 else 2.6),WD) for y in(-.7,.7)]
    b.box((0,-.55,.5),(2.4,.7,.9),WD2)
    for i in range(6): x=-1.25+.5*i; b.add([(x-.25,-1.05,2.05),(x+.25,-1.05,2.05),(x+.25,.85,2.7),(x-.25,.85,2.7)],[(0,1,2,3)],('#C9485B','#F4E3BF')[i%2],j=.03)
    g=random.Random(2)
    for i in range(14): b.ico((-1.05+.16*i,-.55+g.uniform(-.2,.2),1.02),.10,('#E0607A','#F2A65A','#6BA84C','#E8C24A')[i//4%4],1,.1)
    b.box((0,.1,2.2),(.2,.2,.24),'#FFD28A',mt=1,j=0)
def sign(b):
    b.cyl((0,0,-.2),(0,0,2.5),.06,.05,WD2,6)
    for z,a,c in((2.2,.3,'#F4E3BF'),(1.8,2.9,'#D9A05C'),(1.4,1.2,'#F4E3BF')): M=T((0,0,z))@R(a,'Z'); b.prism([(0,-.14),(1.0,-.14),(1.2,0),(1.0,.14),(0,.14)],-.03,.03,c,M=M)
def fence(b):
    for x in(-1.5,0,1.5): b.box((x,0,.45),(.12,.12,1.15),WD2)
    for z in(.45,.85): b.box((0,.0,z),(3.1,.06,.14),WD)
def hay(b): b.cyl((-.6,0,.62),(.6,0,.62),.66,.66,'#E0B04C',11); b.cyl((-.62,0,.62),(-.6,0,.62),.4,.42,'#C7923A',9); b.cyl((.6,0,.62),(.62,0,.62),.42,.4,'#C7923A',9)
def crate(b): b.box((0,0,.35),(.7,.7,.7),WD); [b.box((sx*.31,sy*.31,.35),(.12,.12,.74),WD2) for sx in(-1,1) for sy in(-1,1)]; [b.box((0,0,z),(.74,.74,.09),WD2) for z in(.06,.64)]
def barrel(b,c='#1F6F74'): b.cyl((0,0,0),(0,0,.45),.27,.31,c,11); b.cyl((0,0,.45),(0,0,.9),.31,.27,c,11); [b.cyl((0,0,z),(0,0,z+.05),.325,.325,'#F4E3BF',11) for z in(.18,.67)]
def barrel_red(b): barrel(b,'#B8402F')
def cone(b): b.box((0,0,.03),(.42,.42,.06),'#D8543A'); b.cyl((0,0,.05),(0,0,.68),.15,.03,'#E8703A',9); b.cyl((0,0,.3),(0,0,.42),.107,.08,'#F4E3BF',9)
def tyres(b):
    for i,(x,y) in enumerate(((0,0),(.05,.03),(-.03,.02),(.75,.1))): z=.0 if i==3 else i*.26; b.cyl((x,y,z),(x,y,z+.25),.45,.45,'#2A2730',12); b.cyl((x,y,z+.25),(x,y,z+.255),.24,.24,'#15131A',10)
def canopy(b,lod=False):
    """навес заправки: остров с двумя колонками, машина проходит под ним (4,4 м)"""
    b.box((0,0,.06),(6.4,1.3,.24),'#B8ACA6')
    for x in(-2.7,2.7): b.box((x,0,2.4),(.32,.32,4.6),'#F4E3BF')
    b.box((0,0,4.85),(9.0,8.2,.5),'#F4E3BF'); b.box((0,0,4.85),(9.12,8.32,.2),'#D8433A'); b.box((0,0,5.14),(8.4,7.6,.1),'#C98A6A')
    for x in(-3,0,3):
        for y in(-2.6,2.6): b.box((x,y,4.58),(1.3,.5,.06),'#FFE0A8',mt=1,j=0)
    if lod: return
    for x in(-1.1,1.1):
        b.box((x,0,1.0),(.75,.55,1.7),'#D8433A',cham=.05); b.box((x,0,1.95),(.8,.6,.24),'#F4E3BF')
        for s in(-1,1): b.box((x,s*.29,1.45),(.5,.03,.32),'#FFE0A8',mt=1,j=0); b.path([(x+.40,s*.12,1.3),(x+.52,s*.3,.8),(x+.44,s*.34,.45),(x+.40,s*.2,1.0)],.025,DK,5)
def price_sign(b): 
    b.box((0,0,2.9),(.35,.28,6.0),'#F4E3BF'); b.box((0,0,5.2),(2.6,.36,2.3),'#D8433A',cham=.08)
    for z in(5.75,5.2,4.65):
        for s in(-1,1): b.box((.25,s*.2,z),(1.5,.03,.36),'#FFE0A8',mt=1,j=0); b.ico((-.85,s*.2,z),.15,('#6BA84C','#F2A65A','#2F8F8B')[int((5.75-z)/.5)%3],1,0,(1,.4,1))
def station_shop(b,lod=False):
    w,d,h,z=11,6.5,3.4,.2; b.box((0,0,-.1),(w+.5,d+.5,.6),'#B8ACA6'); q=lambda x,y,a:T((x,y,0))@R(a,'Z')
    wall(b,w,h,z,[(-3.4,z+.5,3.0,2.1,'shop'),(0,z,1.0,2.1,'door'),(3.4,z+.5,3.0,2.1,'shop')],'#F2E0BC',q(0,-d/2,0),lod,True,'#D8433A'); wall(b,w,h,z,[(-3,z+1.2,.95,1.0,'win'),(3,z+1.2,.95,1.0,'win')],'#F2E0BC',q(0,d/2,math.pi),lod,True,None)
    for s in(-1,1): wall(b,d,h,z,[(0,z+1.0,1.4,1.2,'win')],'#F2E0BC',q(s*w/2,0,s*math.pi/2),lod,True,None)
    b.box((0,0,z+h+.12),(w+.9,d+.9,.3),'#D8433A'); b.box((0,-.2,z+h+.42),(w*.9,d*.8,.35),'#B8ACA6'); b.box((0,-d/2-.35,z+h+.75),(4.6,.16,.9),'#2C9290'); b.box((0,-d/2-.45,z+h+.75),(4.2,.04,.6),'#FFD28A',mt=1,j=0)
def water_tower(b):
    for a in range(4): t=math.pi/4+a*math.pi/2; b.cyl((2.0*math.cos(t),2.0*math.sin(t),-.3),(1.5*math.cos(t),1.5*math.sin(t),7),.12,.1,WD2,5)
    for z in(2.4,4.8):
        for a in range(4): t=math.pi/4+a*math.pi/2; r=2.0-.5*z/7; b.cyl((r*math.cos(t),r*math.sin(t),z),(r*math.cos(t+math.pi/2),r*math.sin(t+math.pi/2),z),.06,.06,WD2,4)
    b.cyl((0,0,7),(0,0,10.2),2.1,2.1,'#A8694A',12); [b.cyl((0,0,z),(0,0,z+.12),2.15,2.15,DK,12) for z in(7.3,8.6,9.8)]; b.cyl((0,0,10.2),(0,0,11.5),2.35,.1,'#2F7F86',12)
def mill(b,lod=False): b.cyl((0,0,-.5),(0,0,1.6),3.3,3.0,ST,10); b.cyl((0,0,1.6),(0,0,9.6),2.9,1.9,'#F2E0BC',10); b.cyl((0,0,9.6),(0,0,12.2),2.3,.2,'#C9523A',10); b.box((0,-3.0,1.35),(1.0,.4,2.1),WD2); [b.box((0,-2.62+.13*i,4+2.2*i),(.8,.25,1.0),'#FFA94A',mt=1) for i in(0,1)]; b.cyl((0,-1.2,10.2),(0,-2.75,10.2),.22,.18,WD2,7)
def mill_blades(b):
    """крылья: начало координат в ступице, крутятся вокруг Y"""
    b.cyl((0,-.25,0),(0,.1,0),.35,.35,WD2,8)
    for k in range(4):
        b.M=R(k*math.pi/2+.3,'Y'); b.box((0,0,3.0),(.14,.12,6.0),WD2); b.box((.55,.02,3.5),(.95,.03,4.7),'#F4E3BF',mt=3); [b.box((.5,-.02,1.4+.85*i),(1.05,.05,.07),WD) for i in range(6)]
    b.M=Matrix.Identity(4)
def dock(b):
    for i in range(16): b.box((0,.6*i,.55),(2.0,.52,.08),WD,rot=(0,0,.01*(i%3-1)))
    for i in(0,4,8,12,15): [b.cyl((s*.95,.6*i,-3.0),(s*.95,.6*i,1.15 if i in(12,15) else .62),.09,.08,WD2,6) for s in(-1,1)]
    b.box((1.9,7.2,.12),(1.2,3.4,.5),'#C9523A',taper=(1.2,1.1)); b.box((1.9,7.2,.36),(1.15,3.3,.06),WD2); b.box((1.9,6.6,.45),(1.2,.3,.06),WD)
def pad(b):
    """место под дом на колёсах: 4,2 x 9 м, брёвна по краям, столбик с огоньком"""
    b.box((0,0,-.04),(9.0,4.2,.14),'#C9A77C',j=.03)
    for y in(-2.2,2.2): b.cyl((-4.4,y,.1),(4.4,y,.1),.13,.13,WD2,7)
    b.box((-4.7,1.7,.55),(.22,.22,1.3),WD); b.box((-4.7,1.7,1.28),(.26,.26,.2),'#FFD28A',mt=1,j=0); b.box((-4.7,-1.7,.5),(.34,.26,1.1),'#2C9290')
def picnic(b): b.box((0,0,.74),(1.8,.8,.06),WD); [b.box((0,s*.75,.44),(1.8,.28,.05),WD) for s in(-1,1)]; [b.box((x,0,.38),(.08,1.5,.08),WD2) for x in(-.65,.65)]; [b.box((x,0,.55),(.08,.5,.4),WD2) for x in(-.65,.65)]
def camp_gate(b):
    for s in(-1,1): b.cyl((0,s*3.6,-.3),(0,s*3.6,4.6),.16,.13,WD2,7)
    b.box((0,0,4.5),(.2,7.8,.3),WD); b.cyl((-.12,0,4.5),(.12,0,4.5),.95,.95,WD2,12); b.cyl((-.16,0,4.5),(.16,0,4.5),.72,.72,'#F4E3BF',12); [b.box((0,0,4.5),(.36,.12,1.5),WD2,rot=(a,0,0)) for a in(0,math.pi/3,2*math.pi/3)]; garland(b,[(0,-3.6,4.2),(0,3.6,4.2)],6,.45)
def hut(b,lod=False): house(b,3.2,2.8,1,'#D9A884','teal',lod,'#7A5BA0',1.3,seed=5,chim=False)
def rock(b): b.ico((0,0,.25),.8,'#8C7F8A',2,.3,(1.15,1,.75),flat=-.3)
def bush(b): [b.ico(p,r,c,1,.22,mt=3) for p,r,c in(((0,0,.35),.55,'#4C8A3C'),((.5,.1,.28),.4,'#6BA84C'),((-.35,.3,.25),.38,'#3F7A40'))]
def tuft(seed):
    b=MB(); g=np.random.default_rng(seed)
    for k in range(24):
        x,y=g.normal(0,1.1,2); h=g.uniform(.16,.42); c=hexc(('#4C9150','#7DB04A','#A8BE52','#3A7A4C')[g.integers(0,4)])
        for _ in range(4):
            a=g.uniform(0,6.3); r=g.uniform(0,.12); w=g.uniform(.018,.034); l=g.uniform(.05,.18); X,Y=x+r*math.cos(a),y+r*math.sin(a); q=g.uniform(0,6.3); b.raw([(X-w*math.cos(q),Y-w*math.sin(q),-.12),(X+w*math.cos(q),Y+w*math.sin(q),-.12),(X+l*math.cos(a),Y+l*math.sin(a),h*g.uniform(.6,1.15))],[(0,1,2)],[c*g.uniform(.8,1.2)],mt=3,w=(0,0,1))
        if g.random()<.16: b.ico((x,y,h*1.1),.05,('#F6E7C8','#F2A65A','#E0708A','#B79AE0')[g.integers(0,4)],1,.1,(1,1,.7),mt=3)
    return b
HOUSES={'cot_a':(8,6.4,1,'#F2E0BC','red',dict(seed=1,porch=True)),'cot_b':(7.4,6.2,1,'#D9C2A0','plum',dict(seed=2,shut='#C9485B')),'cot_c':(8.6,6.4,1,'#BFD0C0','gold',dict(seed=3,shut='#4A6FA5',porch=True)),
 'two_a':(8.4,7,2,'#F2D7A8','teal',dict(seed=6,shut='#E2743A')),'two_b':(9.2,7.2,2,'#E9C0A0','brown',dict(seed=7)),'two_c':(7.6,7,2,'#C9D6D0','red',dict(seed=8,shut='#7A5BA0')),
 'row_a':(7,8,2,'#F0CFA0','plum',dict(seed=9,shop=True,shut='#C9485B',door=.3)),'row_b':(7.4,8,2,'#D8B8A8','teal',dict(seed=10,shop=True,shut='#D99A3A',door=-.3)),'inn':(14,8.6,2,'#F4E3BF','red',dict(seed=11,gh=3.4,shut='#2F6F78',porch=True))}
def pieces(one,K):
    m={}
    for n,(w,d,f,c,r,k) in HOUSES.items():
        for lod in(False,True): b=MB(); house(b,w,d,f,c,r,lod,**k); m[n+('_lo' if lod else '')]=b.tris(K)
    for f in(cafe,tower,canopy,station_shop,mill,hut):
        for lod in(False,True): b=MB(); f(b,lod); m[f.__name__+('_lo' if lod else '')]=b.tris(K)
    for f in(lamp_post,bench,fountain,stall,sign,fence,hay,crate,barrel,barrel_red,cone,tyres,price_sign,water_tower,mill_blades,dock,pad,picnic,camp_gate,rock,bush): b=MB(); f(b); m[f.__name__]=b.tris(K)
    for i in range(3): m[f'tuft_{i}']=tuft(i).tris(K)
    return m
# --- расстановка
SQ=(37,277)                                   # площадь внутри дуги дороги
MILL=(136,226); DOCK=(-34,252)
CLEAR=[(SQ[0],SQ[1],16),(*MILL,11),(*DOCK,9),(-20,247,8)]
def ring(P,Z,closed,t): i=int(t)%len(P); d=P[(i+1)%len(P)]-P[i-1]; return P[i],d/np.linalg.norm(d),float(Z[i])
def plan():
    """где стоят дома городка: вдоль дуги и выезда к колесу, фасадом к дороге"""
    out=[]; names=['two_a','row_a','cot_a','two_b','inn','row_b','cot_c','two_c','cot_b']; k=0; done=[(SQ[0],SQ[1],15)]
    spots=[(LOOP,LZ,True,t,s) for t in range(10*LN+2,14*LN+6) for s in(1,-1)]+[(SPUR,SZ,False,t,s) for t in range(12,58) for s in(1,-1)]
    for P,Z,cl,t,s in spots:
        p,d,z=ring(P,Z,cl,t); n=names[k%len(names)]; w,dp=HOUSES[n][:2]; nr=np.array((d[1],-d[0]))*s; c=p+nr*(3.3+3.4+dp/2+(1.9 if HOUSES[n][5].get('porch') else 0)); r=math.hypot(w,dp)/2
        if any(math.hypot(c[0]-x,c[1]-y)<r+q+1.6 for x,y,q in done): continue
        if min(dist(LOOP,c[:1],c[1:],True)[0][0],dist(SPUR,c[:1],c[1:])[0][0])<dp/2+5.6: continue
        if flat(TOWN,c[:1],c[1:],1.25)[0]<.6 or math.hypot(c[0]-CAMP['c'][0],c[1]-CAMP['c'][1])<38: continue
        a=math.atan2(nr[1],nr[0])+math.pi/2+math.pi      # фасад (-Y) смотрит на дорогу
        out.append((n,c[0],c[1],h1(*c),a+math.pi)); done.append((c[0],c[1],r)); k+=1
    return out
PADS=[(25+17.5*math.cos(a),196+13.5*math.sin(a),a) for a in [math.radians(q) for q in(-62,-22,18,58,98,138,222,262)]]
def places():
    z=CAMP['z']; m={f'camp_{i+1}':(x,y,h1(x,y)+.03,math.degrees(a)) for i,(x,y,a) in enumerate(PADS)}
    m['square']=(*SQ,TOWN['z'],0); m['cafe']=(SQ[0]-1,SQ[1]-13.5,TOWN['z'],180); m['pump_1']=(101.5,136.6,STATION['z'],90); m['pump_2']=(101.5,143.4,STATION['z'],90); m['dock']=(*DOCK,FL+1,0); return m
def place(put,fire,lamp,smoke):
    g=random.Random(17); W=(1,.70,.36); P=lambda n,x,y,a=0,s=1,dz=0,t=1:put(n,x,y,h1(x,y)+dz,a,s,t); post=lambda x,y,a:(P('lamp_post',x,y,a),lamp(x+.62*math.cos(a),y+.62*math.sin(a),h1(x,y)+3.0,75,W,13))
    # городок
    H_=plan(); print('домов в городке',len(H_)+2)
    for i,(n,x,y,z,a) in enumerate(H_):
        put(n,x,y,z,a); 
        if i%3==0: w,d,f=HOUSES[n][:3]; sx=(w*.28 if HOUSES[n][5]['seed']%2 else -w*.28); q=(x+sx*math.cos(a)-d*.18*math.sin(a),y+sx*math.sin(a)+d*.18*math.cos(a)); smoke(q[0],q[1],z+f*2.9+HOUSES[n][5].get('gh',2.4)*1.45+.6,9,.7)
    x,y=SQ; z=TOWN['z']; P('fountain',x,y); P('tower',x+10.5,y-4,0); P('cafe',x-1,y-13.5,math.pi); lamp(x-1,y-13.5,z+2.3,150,W,9)
    for i,(dx,dy,a) in enumerate(((-9,3,1.2),(-10,-3,1.6),(7,6.5,-.6))): P('stall',x+dx,y+dy,a)
    for a in(.6,2.4,4.0,5.4): P('bench',x+4.4*math.cos(a),y+4.4*math.sin(a),a-math.pi/2)
    for a in(0,1.57,3.14,4.71): post(x+7.2*math.cos(a+.4),y+7.2*math.sin(a+.4),a+.4+math.pi)
    for t in range(10*LN,14*LN+8,6):
        p,d,_=ring(LOOP,LZ,True,t); s=1 if (t//6)%2 else -1; nr=np.array((d[1],-d[0]))*s; q=p+nr*4.6; post(q[0],q[1],math.atan2(-nr[1],-nr[0]))
    for t in range(14,56,9):
        p,d,_=ring(SPUR,SZ,False,t); s=1 if (t//9)%2 else -1; nr=np.array((d[1],-d[0]))*s; q=p+nr*4.8; post(q[0],q[1],math.atan2(-nr[1],-nr[0]))
    # заправка: навес вдоль дороги, магазин за ним
    x,y=STATION['c']; z=STATION['z']; P('canopy',101.5,140,math.pi/2); P('station_shop',119,141,-math.pi/2); P('price_sign',93.5,121,math.pi/2); P('water_tower',126,122); P('tyres',113,131.5); P('van_1',113.5,153,2.2,1.15); post(95,152,math.pi); post(96,126,math.pi); post(110,129,2.4)
    for yy in(136,144): lamp(101.5,yy,z+4.2,170,(1,.82,.55),15)
    lamp(114.3,141,z+2.4,120,W,12)
    for i,(dx,dy) in enumerate(((0,0),(.85,.1),(.4,.85),(.42,.4))): put('crate',109+dx,150+dy,z+(.71 if i==3 else 0),g.uniform(-.2,.2))
    for i,(dx,dy) in enumerate(((0,0),(.75,0),(.35,.66),(1.1,.66),(1.5,.05))): put(('barrel','barrel_red')[i%2],107.3+dx,127+dy,z,g.uniform(0,6))
    for i in range(5): put('cone',94.5,129+i*1.9,h1(94.5,129+i*1.9),0)
    # стоянка
    x,y=CAMP['c']; z=CAMP['z']; fire(x,y,z+.1,1.3,420); [P('rock',x+1.5*math.cos(a),y+1.5*math.sin(a),a,.28) for a in np.linspace(0,6.28,10)[:-1]]
    for i,(X,Y,a) in enumerate(PADS):
        P('pad',X,Y,a+math.pi); q=(X+4.7*math.cos(a)+1.7*math.sin(a),Y+4.7*math.sin(a)-1.7*math.cos(a)); lamp(q[0],q[1],h1(*q)+1.4,16,W,6)
        if i in(1,4,6): P(f'van_{(i*2)%5}',X,Y,a+math.pi,1.15,.05)
    for a in(.0,.8,1.9,2.7,3.9,5.0): P('picnic' if a in(.8,3.9) else 'bench',x+5*math.cos(a),y+4.6*math.sin(a),a-math.pi/2)
    P('camp_gate',-3.2,199,.1); P('hut',x+3,y-21,math.pi); P('sign',-3.5,190); 
    # мельница, поле, причал, указатели, изгороди
    x,y=MILL; z=h1(x,y); P('mill',x,y,.35); a=.35; put('mill_blades',x+2.75*math.sin(a),y-2.75*math.cos(a),z+10.2,a)
    for i in range(13): X,Y=x+g.uniform(-26,18),y+g.uniform(8,34); P('hay',X,Y,g.uniform(0,3))
    for i in range(12): P('fence',x-30+3.1*i,y+4+.6*math.sin(i),0)
    X,Y=DOCK; put('dock',X,Y,FL+.5,math.pi/2+.15); post(X+2.5,Y+2.2,3.4)
    for t,s in((9*LN-14,1),(10*LN+8,-1),(15*LN+6,1),(18*LN,-1),(1,1)): p,d,_=ring(LOOP,LZ,True,t); q=p+np.array((d[1],-d[0]))*s*5.2; P('sign',q[0],q[1],g.uniform(0,6))
    rn=np.random.default_rng(23); n=0
    for t in np.arange(0,len(LOOP),.42):                                                          # трава, кусты и камни вдоль дороги
        p,d,_=ring(LOOP,LZ,True,t)
        for s in(1,-1):
            o=5.0+abs(rn.normal(0,6)); q=p+np.array((d[1],-d[0]))*s*o+rn.normal(0,1,2); 
            if dist(LOOP,q[:1],q[1:],True)[0][0]<4.6 or math.hypot(q[0]+7,q[1]+2)<17: continue
            if flat(STATION,q[:1],q[1:],1.02)[0]>0 or math.hypot(q[0]-SQ[0],q[1]-SQ[1])<13 or any(math.hypot(q[0]-c[1],q[1]-c[2])<7 for c in H_): continue
            zz=h1(*q); 
            if zz<FL+1.5: continue
            u=rn.random(); k='rock' if u<.03 else 'bush' if u<.09 else f'tuft_{rn.integers(0,3)}'; put(k,q[0],q[1],zz,rn.uniform(0,6.3),rn.uniform(.4,1.3) if k in('rock','bush') else rn.uniform(.8,1.2),rn.uniform(.85,1.15)); n+=1
    print('трава и кусты',n)
def plaza():
    """мостовая площади"""
    b=MB(); g=random.Random(5); x0,y0=SQ; z=TOWN['z']+.05
    for r0,r1,n in((2.4,4.2,14),(4.2,6.2,20),(6.2,8.4,26),(8.4,10.8,32),(10.8,13.0,38)):
        for i in range(n): a0,a1=2*math.pi*(i+.03)/n,2*math.pi*(i+.97)/n; rr0,rr1=r0+.05,r1-.05; b.add([(x0+r*math.cos(a),y0+r*math.sin(a),z) for r,a in((rr0,a0),(rr1,a0),(rr1,a1),(rr0,a1))],[(0,1,2,3)],('#C9B09A','#B89C8C','#D6BFA6')[g.randrange(3)],j=.08)
    return b
GROUND={(int(SQ[0]//CH),int(SQ[1]//CH)):plaza}
