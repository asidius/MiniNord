#!/usr/bin/env python3
"""Full-body Mini for the Vinyl wallpapers: assets/vinyl/full/mini.{svg,png}.

The top is her own art, put back on its true pixel grid (the sheet draws one art
pixel as about 3.6). The sheet stops at the chest, so everything below is drawn
here on the same grid with the same colours. Run before tools/vinyl_theme.py.
"""
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "assets/vinyl"
S = np.array(Image.open(OUT / "parts_source.webp").convert("RGBA"))
K = S.shape[1] / 2576
# cell 6, the wink
c = S[round(44 * K):round(44 * K) + round(381 * K), round(2153 * K):round(2153 * K) + round(380 * K)].copy()

# --- back onto the art's own pixel grid -------------------------------------
P=3.645
def edges(n,ph):
    e=np.arange((ph+1)%P-P, n+P, P); return e
ex,ey=edges(c.shape[1],2.85),edges(c.shape[0],2.82)
out=np.zeros((len(ey)-1,len(ex)-1,4),np.uint8)
for j in range(len(ey)-1):
    for i in range(len(ex)-1):
        a=c[max(0,int(round(ey[j]+.8))):max(0,int(round(ey[j+1]-.8)))+1, max(0,int(round(ex[i]+.8))):max(0,int(round(ex[i+1]-.8)))+1].reshape(-1,4)
        if len(a)==0: continue
        if (a[:,3]>128).mean()<0.5: continue
        out[j,i,:3]=np.median(a[a[:,3]>128,:3],axis=0); out[j,i,3]=255
# drop the sheet's blue frame
h,w=out.shape[:2]
edge=np.ones((h,w),bool); edge[3:-3,3:-3]=False
out[edge & (out[...,2].astype(int)-out[...,0]>6)]=0
# few flat colours, so it traces into clean shapes
m=out[...,3]>0
lab=cv2.cvtColor(out[...,:3],cv2.COLOR_RGB2LAB)[m].astype(np.float32)
cv2.setRNGSeed(1)
_,l,cen=cv2.kmeans(lab,48,None,(cv2.TERM_CRITERIA_EPS+cv2.TERM_CRITERIA_MAX_ITER,60,.2),5,cv2.KMEANS_PP_CENTERS)
rgb=cv2.cvtColor(cen.reshape(1,-1,3).astype(np.uint8),cv2.COLOR_LAB2RGB)[0]
out[m,:3]=rgb[l.ravel()]
ys,xs=np.nonzero(m); out=out[ys.min():ys.max()+1, xs.min():xs.max()+1]

# --- the rest of her --------------------------------------------------------
INK='#1e1617'; DARK='#3f2e2a'; DARK2='#312222'; HI='#563d34'; RIB='#613027'; RIB2='#814935'
RUST='#ab5d3f'; RUSTD='#753d2e'; RUSTL='#bb6c49'; CREAM='#f4e5ca'; CREAML='#f2ead9'; SHADE='#c4ad9d'; SHADE2='#a88173'
SKIN='#e6af88'; SKINL='#e6b591'; SKIND='#c38360'; AMBER='#e09a75'
up=Image.fromarray(out)
W,H,OX,OY=132,186,11,2
im=Image.new('RGBA',(W,H)); d=ImageDraw.Draw(im)
P=lambda pts:[(x+OX,y+OY) for x,y in pts]
def poly(pts,fill,line=INK): d.polygon(P(pts),fill=fill,outline=line)
def flat(pts,fill): d.polygon(P(pts),fill=fill)
def line(pts,fill,w=1): d.line(P(pts),fill=fill,width=w,joint='curve')
mir=lambda pts:[(110-x,y) for x,y in pts]

# tail, behind everything
tail=[(68,130),(78,138),(90,142),(101,139),(108,131),(110,121),(108,113)]
line(tail,INK,10)
for x,y in (tail[-1],): d.ellipse([x+OX-5,y+OY-5,x+OX+4,y+OY+4],fill=INK)
line(tail,DARK,8); d.ellipse([108+OX-4,113+OY-4,108+OX+3,113+OY+3],fill=DARK)
line([(79,136),(90,139),(99,137),(105,131),(108,123),(107,115)],HI,2)
line([(76,140),(88,145),(100,143)],DARK2,1)

# legs: skin, thigh-high socks, sneakers
for m in (False,True):
    f=mir if m else (lambda p:p)
    poly(f([(40,136),(53,136),(53,160),(51,172),(43,172),(41,156)]),SKIN)
    flat(f([(41,139),(52,139),(52,142),(41,142)]),SKIND)
    poly(f([(40,147),(53,147),(53,160),(51,173),(43,173),(41,158)]),DARK)
    flat(f([(41,148),(52,148),(52,149),(41,149)]),RUST)
    flat(f([(41,150),(52,150),(52,150),(41,150)]),RIB)
    line(f([(43,152),(43,160),(45,169)]),HI,1)
    line(f([(52,152),(50,170)]),DARK2,1)
    poly(f([(43,168),(52,168),(54,173),(54,181),(37,181),(36,177),(40,173),(43,172)]),CREAM)
    flat(f([(38,177),(43,175),(45,178),(38,179)]),CREAML)
    flat(f([(49,170),(52,170),(53,174),(53,178),(49,178)]),RUST)
    line(f([(44,171),(49,171)]),RUST); line(f([(44,173),(48,173)]),SHADE2); line(f([(43,175),(47,175)]),SHADE2)
    flat(f([(37,179),(53,179),(53,180),(37,180)]),SHADE)
    line(f([(37,178),(53,178)]),RIB)

# pleated skirt
poly([(39,121),(71,121),(76,129),(81,142),(29,142),(34,129)],RUST)
for x0,x1 in ((42,35),(48,45),(55,55),(62,65),(68,75)):
    line([(x0,126),(x1,141)],RUSTD,2); line([(x0+2,126),(x1+3,141)],RUSTL,1)
flat([(40,122),(70,122),(72,125),(38,125)],RUSTD)
line([(31,139),(79,139)],CREAM,1)

# waist: dark top carries on down, with a belt
flat([(40,104),(70,104),(70,121),(40,121)],DARK)
line([(48,106),(49,118)],DARK2,1); line([(62,106),(61,118)],DARK2,1)
poly([(40,119),(70,119),(71,123),(39,123)],RIB)
poly([(52,119),(58,119),(58,123),(52,123)],AMBER)
flat([(54,120),(56,120),(56,122),(54,122)],RIB)

# jacket fronts and their ribbed hem
for m in (False,True):
    f=mir if m else (lambda p:p)
    poly(f([(29,103),(45,103),(45,117),(43,120),(31,120),(29,112)]),CREAM)
    line(f([(44,104),(44,117)]),SHADE,1)
    flat(f([(31,104),(33,104),(33,113),(31,113)]),SHADE)
    line(f([(39,104),(39,108)]),RUST,2); flat(f([(38,109),(40,109),(40,111),(38,111)]),RIB)
    line(f([(34,113),(40,115)]),SHADE,1)
    poly(f([(30,118),(44,118),(43,124),(31,124)]),RIB)
    for x in (33,36,39,42): line(f([(x,119),(x,123)]),RIB2,1)

# sleeves round off at the elbows
for m in (False,True):
    f=mir if m else (lambda p:p)
    poly(f([(8,103),(28,103),(28,109),(26,114),(22,118),(16,119),(11,116),(8,110)]),CREAM)
    flat(f([(9,104),(13,104),(12,108),(13,111),(17,117),(12,115),(9,110)]),RUST)
    line(f([(13,104),(12,108),(13,111)]),RUSTD,1)
    flat(f([(22,104),(27,104),(27,109),(25,113),(21,117),(17,117),(20,114),(23,110)]),SHADE)
    line(f([(16,108),(20,112)]),SHADE,1)

im.alpha_composite(up,(OX,OY))
def svg(img,path):
    """One path per colour, built from horizontal runs: exact at any size."""
    w,h=img.size; px=img.load(); runs={}
    for y in range(h):
        x=0
        while x<w:
            c=px[x,y]; n=1
            while x+n<w and px[x+n,y]==c: n+=1
            if c[3]: runs.setdefault('#%02x%02x%02x'%c[:3],[]).append(f'M{x} {y}h{n}v1h-{n}z')
            x+=n
    open(path,'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w*8}" height="{h*8}" shape-rendering="crispEdges">'+''.join(f'<path fill="{c}" d="{"".join(r)}"/>' for c,r in runs.items())+'</svg>')
svg(im.crop(im.getbbox()),OUT/'full/mini.svg')
im.crop(im.getbbox()).save(OUT/'full/mini.png')
