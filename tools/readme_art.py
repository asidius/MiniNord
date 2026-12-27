from PIL import Image, ImageDraw, ImageFont
import os, random, sys
# Run from anywhere. The optional argument is a folder of app screenshots
# (s_off.png, s_busy.png, s_on.png, s_nonet.png, s_servers.png, s_squad.png).
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','')
BG,PANEL,TEXT,DIM,ART,INK,RED=(16,16,16),(23,23,23),(228,224,216),(152,149,142),(120,118,112),(18,18,18),(217,69,47)
LINE=(46,45,44)
font=lambda name,s:ImageFont.truetype(R+f'assets/fonts/{name}',s)
F=lambda s:font('JetBrainsMono-Bold.ttf',s)
S=lambda s:font('PlayfairDisplay-Black.ttf',s)
K=lambda s:font('MiniKana.otf',s)

def canvas(w,h,colour=BG):
    im=Image.new('RGB',(w,h),colour)
    rnd=random.Random(w*h)
    px=im.load()
    for y in range(h):
        for x in range(w):
            k=rnd.randrange(-3,4)
            px[x,y]=tuple(max(0,c+k) for c in px[x,y])
    return im,ImageDraw.Draw(im)

def frame(d,x0,y0,x1,y1,n=14):
    d.rectangle([x0,y0,x1,y1],outline=LINE)
    for x,y,sx,sy in ((x0,y0,1,1),(x1,y1,-1,-1)):
        d.line([x,y,x+n*sx,y],fill=DIM,width=2)
        d.line([x,y,x,y+n*sy],fill=DIM,width=2)

def art(im,name,box,colour=ART):
    src=Image.open(R+f'assets/art/{name}.png').convert('RGBA')
    src.thumbnail((box[2],box[3]),Image.LANCZOS)
    im.paste(Image.new('RGB',src.size,colour),(box[0]+(box[2]-src.width)//2,box[1]+box[3]-src.height),src.getchannel('A'))

def mark(size,colour=TEXT):
    a=Image.frombytes('L',(64,64),open(R+'assets/tray.alpha','rb').read()).resize((size,size),Image.LANCZOS)
    im=Image.new('RGBA',(size,size),colour+(0,)); im.putalpha(a); return im

def barcode(d,x,y,h=18):
    for i,w in enumerate((2,1,3,1,1,2,1,3,2,1,1,3,1,2,2,1,3,1,1,2,3,1,2,1)):
        d.rectangle([x+i*6,y,x+i*6+w-1,y+h],fill=DIM)

# Banner
im,d=canvas(1200,360)
d.text((-10,-40),'NORD',font=S(300),fill=(30,30,29))
d.text((840,30),'猫',font=K(300),fill=(30,30,29))
frame(d,16,16,1183,343,24)
d.text((60,92),'守',font=K(18),fill=DIM); d.text((86,93),'STATUS DOSSIER',font=F(15),fill=DIM)
d.text((56,110),'MiniNord',font=S(104),fill=TEXT)
d.text((62,240),'// A small NordVPN app for Windows and Arch Linux',font=F(21),fill=DIM)
barcode(d,62,292)
art(im,'stand',(830,24,330,320))
im.save(R+'docs/banner.png',optimize=True)

def header(name,n,title,sub):
    im,d=canvas(1200,76)
    d.text((8,40),n,font=F(20),fill=ART,anchor='lm')
    d.text((56,40),title,font=S(34),fill=TEXT,anchor='lm')
    x=56+d.textlength(title,font=S(34))+24
    d.text((x,42),sub.upper(),font=F(15),fill=DIM,anchor='lm')
    d.line([x+d.textlength(sub.upper(),font=F(15))+24,40,1192,40],fill=LINE,width=2)
    im.save(R+f'docs/h-{name}.png',optimize=True)
for n,(name,title,sub) in enumerate((('start','Get started','three steps'),('use','Using it','three tabs and a tray icon'),
        ('squad','The squad','each one guards a setting'),('mini','Play with Mini','pet her, poke her'),
        ('omarchy','Mini for Omarchy','chat and desktop sprite'),('chat','Talk to Mini','a model on your PC or your own account'),
        ('help','Help','quick fixes')),1):
    header(name,f'{n:02}',title,sub)

def button(name,top,sub,primary):
    im,d=canvas(520,120,TEXT if primary else PANEL)
    if not primary: frame(d,0,0,519,119)
    fg=INK if primary else TEXT
    d.text((260,47),top,font=F(30),fill=fg,anchor='mm')
    d.text((260,86),sub,font=F(18),fill=INK if primary else DIM,anchor='mm')
    im.save(R+f'docs/btn-{name}.png',optimize=True)
button('windows','// WINDOWS','Download the installer',True)
button('arch','// ARCH LINUX','Download the package',False)

im,d=canvas(1200,250)
for i,(n,t,lines) in enumerate((('1','Install',('Run the download.','Open MiniNord.')),
        ('2','Sign in',('Paste your Nord','access token.')),('3','Hide us!',('Press On, or the','big cream button.')))):
    x=i*404
    frame(d,x,0,x+391,249)
    d.rectangle([x+24,28,x+76,80],fill=TEXT); d.text((x+50,54),n,font=F(30),fill=INK,anchor='mm')
    d.text((x+96,54),t,font=S(34),fill=TEXT,anchor='lm')
    for j,l in enumerate(lines): d.text((x+24,130+j*40),l,font=F(22),fill=DIM,anchor='lm')
im.save(R+'docs/steps.png',optimize=True)

im,d=canvas(1200,200)
for i,(t,words,c) in enumerate((('Cream',('Secured',),TEXT),('Grey',('Connected,','no internet'),(150,150,150)),('Red',('Not connected',),RED))):
    x=i*404
    frame(d,x,0,x+391,199)
    d.rounded_rectangle([x+24,44,x+136,156],radius=20,fill=c)
    pic=mark(112,INK); im.paste(pic,(x+24,44),pic)
    d.text((x+162,78),t,font=S(36),fill=c,anchor='lm')
    for j,w in enumerate(words): d.text((x+162,120+j*28),w,font=F(17),fill=TEXT,anchor='lm')
im.save(R+'docs/tray.png',optimize=True)

im,d=canvas(1200,330)
for i,(name,t,s) in enumerate((('guard','Bouncer','Kill switch'),('plumber','Plumber','Leak protection'),
        ('twins','Twins','Split tunnel'),('reader','Translator','Custom DNS'))):
    x=i*302
    frame(d,x,0,x+293,329)
    art(im,name,(x+20,18,254,220),DIM)
    d.line([x+24,250,x+270,250],fill=LINE,width=2)
    d.text((x+147,278),t,font=S(28),fill=TEXT,anchor='mm')
    d.text((x+147,310),s.upper(),font=F(13),fill=DIM,anchor='mm')
im.save(R+'docs/squad.png',optimize=True)

if len(sys.argv)>1:
    def sheet(names,cols,out):
        w,h,g=600,413,16
        rows=(len(names)+cols-1)//cols
        s=Image.new('RGBA',(cols*w+(cols-1)*g,rows*h+(rows-1)*g),(0,0,0,0))
        for i,n in enumerate(names):
            shot=Image.open(os.path.join(sys.argv[1],f's_{n}.png')).convert('RGBA').resize((w,h),Image.LANCZOS)
            s.paste(shot,(i%cols*(w+g),i//cols*(h+g)))
        s.save(R+'docs/'+out,optimize=True)
    sheet(('off','busy','on','nonet'),2,'screenshots.png')
    sheet(('on','servers','squad'),3,'tabs.png')
