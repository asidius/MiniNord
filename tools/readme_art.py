import json, re
from PIL import Image, ImageDraw, ImageFont
import os, sys
# Run from anywhere. The optional argument is a folder of app screenshots
# (s_on.png, s_servers.png, s_squad.png) for docs/tabs.png.
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','')
BG,PANEL,LINE,BLUE,TEXT,DIM,DOT,NAVY=(5,7,11),(9,12,19),(36,52,92),(70,135,255),(200,211,238),(130,143,175),(15,27,53),(5,7,11)
F=lambda s:ImageFont.truetype(R+'assets/fonts/JetBrainsMono-Bold.ttf',s)

def corners(d,x0,y0,x1,y1,n=14,t=3,c=BLUE):
    for cx,sx in ((x0,1),(x1,-1)):
        for cy,sy in ((y0,1),(y1,-1)):
            d.rectangle([min(cx,cx+n*sx),min(cy,cy+(t-1)*sy),max(cx,cx+n*sx),max(cy,cy+(t-1)*sy)],fill=c)
            d.rectangle([min(cx,cx+(t-1)*sx),min(cy,cy+n*sy),max(cx,cx+(t-1)*sx),max(cy,cy+n*sy)],fill=c)

def mascot(name,colour=None,size=80):
    im=Image.frombytes('RGBA',(80,80),open(R+f'assets/{name}.rgba','rb').read())
    if colour:
        im.putdata([colour+(p[3],) if p[:3]==(70,135,255) else p for p in im.getdata()])
    return im.resize((size,size),Image.NEAREST)

def tray(c):
    src=open(R+'src/icon.rs').read()
    rows=re.findall(r'b"([.a-zA-Z]{16})",',src)
    pal={'n':(30,42,74),'s':(235,242,254),'p':(247,184,190),'e':(14,24,56),'b':(255,170,180),'m':(194,94,110),'w':(255,255,255),'o':c,'B':c,'i':c}
    im=Image.new('RGBA',(16,16))
    for y,r in enumerate(rows[:16]):
        for x,ch in enumerate(r):
            if ch in pal: im.putpixel((x,y),pal[ch]+(255,))
    return im.resize((128,128),Image.NEAREST)

def header(name,title,sub):
    im=Image.new('RGB',(1200,76),BG); d=ImageDraw.Draw(im)
    d.rectangle([0,0,1199,75],fill=PANEL,outline=LINE)
    corners(d,0,0,1199,75)
    im.paste(mascot('mascot',size=48),(22,14),mascot('mascot',size=48))
    d.text((90,38),title,font=F(30),fill=BLUE,anchor='lm')
    d.text((110+d.textlength(title,font=F(30)),40),sub,font=F(17),fill=DIM,anchor='lm')
    for i,(x,y) in enumerate(((1090,18),(1114,30),(1138,18),(1162,42),(1114,54),(1066,42),(1150,56))):
        d.rectangle([x,y,x+5,y+5],fill=LINE)
    im.save(R+f'docs/h-{name}.png',optimize=True)

header('start','GET STARTED','three steps')
header('use','USING IT','three tabs and a tray icon')
header('squad','THE SQUAD','each one guards a setting')
header('mini','PLAY WITH MINI','pet her, poke her')
header('omarchy','MINI FOR OMARCHY','chat and desktop sprite')
header('chat','TALK TO MINI','local AI, nothing sent online')
header('help','HELP','quick fixes')

def button(name,top,sub,primary):
    im=Image.new('RGB',(520,120),BLUE if primary else PANEL); d=ImageDraw.Draw(im)
    if not primary: d.rectangle([0,0,519,119],outline=BLUE,width=3)
    fg=NAVY if primary else TEXT
    d.text((260,47),top,font=F(30),fill=fg,anchor='mm')
    d.text((260,86),sub,font=F(18),fill=NAVY if primary else DIM,anchor='mm')
    im.save(R+f'docs/btn-{name}.png',optimize=True)
button('windows','> WINDOWS','Download the installer',True)
button('arch','> ARCH LINUX','Download the package',False)

im=Image.new('RGB',(1200,250),BG); d=ImageDraw.Draw(im)
steps=(('1','INSTALL',('Run the download.','Open MiniNord.')),
       ('2','SIGN IN',('Paste your Nord','access token.')),
       ('3','HIDE US!',('Press the big','blue button.')))
for i,(n,t,lines) in enumerate(steps):
    x=i*404
    d.rectangle([x,0,x+391,249],fill=PANEL,outline=LINE); corners(d,x,0,x+391,249)
    d.rectangle([x+24,24,x+84,84],fill=BLUE); d.text((x+54,54),n,font=F(34),fill=NAVY,anchor='mm')
    d.text((x+104,54),t,font=F(30),fill=TEXT,anchor='lm')
    for j,l in enumerate(lines): d.text((x+24,130+j*40),l,font=F(24),fill=DIM,anchor='lm')
im.save(R+'docs/steps.png',optimize=True)

im=Image.new('RGB',(1200,200),BG); d=ImageDraw.Draw(im)
for i,(t,s,tc) in enumerate((('BLUE','Secured',BLUE),('GREY','Connected, no internet',(139,145,157)),('RED','Not connected',(255,78,96)))):
    x=i*404
    d.rectangle([x,0,x+391,199],fill=PANEL,outline=LINE); corners(d,x,0,x+391,199,c=tc)
    pic=tray(tc); im.paste(pic,(x+24,36),pic)
    d.text((x+170,80),t,font=F(32),fill=tc,anchor='lm')
    words=s.split(', ')
    for j,w in enumerate(words): d.text((x+170,122+j*30),w,font=F(17),fill=TEXT,anchor='lm')
im.save(R+'docs/tray.png',optimize=True)

if len(sys.argv)>1:
    tabs=Image.new('RGBA',(3*420+2*24,640),(0,0,0,0))
    for i,n in enumerate(('on','servers','squad')):
        tabs.paste(Image.open(os.path.join(sys.argv[1],f's_{n}.png')).convert('RGBA'),(i*444,0))
    tabs.save(R+'docs/tabs.png',optimize=True)
