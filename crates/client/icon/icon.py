"""Draws the icon: python icon.py OUT_DIR. Needs Pillow. The one for macOS is only made
there, as it takes Apple's `iconutil`."""
import math, os, shutil, subprocess, sys, tempfile
from PIL import Image, ImageDraw, ImageFilter
INK=(0x24,0x1D,0x3A); PINK=(0xFF,0x1E,0x8C); HOT=(0xFF,0x6F,0xB4); DEEP=(0xC4,0x0F,0x6E)
CREAM=(0xFB,0xEB,0xCF); GOLD=(0xF5,0xB8,0x2E); ROAD=(0x3B,0x33,0x58)
SKY=[(0xFF,0xD9,0x9A),(0xFF,0xA8,0x7E),(0xF0,0x7C,0x8E),(0x9A,0x5C,0x9E)]
def draw(size, small, mac=False):
    S=1024; im=Image.new('RGBA',(S,S)); d=ImageDraw.Draw(im)
    # Bands of sky, like the posters.
    n=len(SKY)
    for i,c in enumerate(reversed(SKY)):
        d.rectangle((0,i*S*0.62/n,S,S),fill=c)
    if not small:
        d.ellipse((560,150,900,490),fill=CREAM)
    # The road is a Z that comes at you.
    Z=[(170,250),(830,250),(850,372),(470,690),(935,690),(968,900),(56,900),(70,716),(520,382),(150,382)]
    mask=Image.new('L',(S,S)); ImageDraw.Draw(mask).polygon(Z,fill=255)
    edge=mask.filter(ImageFilter.MaxFilter(41 if not small else 61))
    im.paste(INK,(0,0),edge); im.paste(CREAM if small else ROAD,(0,0),mask)
    if not small:
        inner=mask.filter(ImageFilter.MinFilter(25)); im.paste(CREAM,(0,0),mask); im.paste(ROAD,(0,0),inner)
        d=ImageDraw.Draw(im)
        def dash(a,b,w0,w1,k):
            for i in range(k):
                t0,t1=(i+0.15)/k,(i+0.7)/k
                p=lambda t:(a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t)
                (x0,y0),(x1,y1)=p(t0),p(t1); L=math.hypot(x1-x0,y1-y0); nx,ny=-(y1-y0)/L,(x1-x0)/L
                w=lambda t:(w0+(w1-w0)*t)/2
                d.polygon([(x0+nx*w(t0),y0+ny*w(t0)),(x1+nx*w(t1),y1+ny*w(t1)),(x1-nx*w(t1),y1-ny*w(t1)),(x0-nx*w(t0),y0-ny*w(t0))],fill=GOLD)
        dash((190,316),(640,316),18,20,4); dash((660,345),(300,672),20,32,4)
    # The ball, just hit, with streaks behind it.
    bx,by,r=(716,690,250) if small else (712,700,214)
    d=ImageDraw.Draw(im)
    if not small:
        for dy,l in ((-120,300),(0,420),(118,330)):
            x=bx-r*0.6; d.polygon([(x,by+dy-20),(x,by+dy+20),(x-l,by+dy+4),(x-l,by+dy-4)],fill=CREAM)
    o=26 if not small else 44
    d.ellipse((bx-r-o,by-r-o,bx+r+o,by+r+o),fill=INK)
    ball=Image.new('RGBA',(S,S)); b=ImageDraw.Draw(ball)
    b.ellipse((bx-r,by-r,bx+r,by+r),fill=DEEP)
    b.ellipse((bx-r-34,by-r-40,bx+r-34,by+r-40),fill=PINK)
    b.ellipse((bx-r*0.72,by-r*0.8,bx-r*0.02,by-r*0.16),fill=HOT)
    if not small:
        for row in range(-3,4):
            for col in range(-3,4):
                u=(col+(row%2)*0.5)*0.34; v=row*0.295
                q=u*u+v*v
                if q>0.72: continue
                z=math.sqrt(1-q); w=r*0.088
                x,y=bx+u*r,by+v*r
                b.ellipse((x-w*max(z,.5),y-w*max(z,.5),x+w*max(z,.5),y+w*max(z,.5)),fill=DEEP)
    m=Image.new('L',(S,S)); ImageDraw.Draw(m).ellipse((bx-r,by-r,bx+r,by+r),fill=255)
    im.paste(ball,(0,0),m)
    if mac:
        return for_mac(im,size)
    # Rounded corners.
    m=Image.new('L',(S,S)); ImageDraw.Draw(m).rounded_rectangle((8,8,S-8,S-8),200,fill=255)
    out=Image.new('RGBA',(S,S)); out.paste(im,(0,0),m)
    return out.resize((size,size),Image.LANCZOS)
def for_mac(im, size):
    """The shape of every icon there: a square of 824 with soft corners in the middle of
    1024, and a shadow under it."""
    S,W,K=1024,824,4
    # The corners are not parts of a circle but bend in slowly.
    far,n=225*K,2.5
    bend=[(far*(1-math.cos(i/90*math.pi/2)**(2/n)),far*(1-math.sin(i/90*math.pi/2)**(2/n))) for i in range(91)]
    e=W*K-1
    points=[*bend,*[(e-x,y) for x,y in reversed(bend)],*[(e-x,e-y) for x,y in bend],*[(x,e-y) for x,y in reversed(bend)]]
    m=Image.new('L',(W*K,W*K)); ImageDraw.Draw(m).polygon(points,fill=255)
    m=m.resize((W,W),Image.LANCZOS)
    # Room for the corners: the picture gets smaller, and its bands of sky go on beside it.
    w=int(S*0.9); im=im.resize((w,w),Image.LANCZOS)
    wide=im.crop((0,0,1,w)).resize((S,w)); wide.paste(im,((S-w)//2,0))
    im=Image.new('RGBA',(S,S)); im.paste(wide.crop((0,0,1,1)).resize((S,S//2)),(0,0)); im.paste(wide.crop((0,w-1,1,w)).resize((S,S//2)),(0,S//2)); im.paste(wide,(0,(S-w)//2))
    at=(S-W)//2
    shadow=Image.new('L',(S,S)); shadow.paste(m.point(lambda v:v*3//10),(at,at+10))
    out=Image.new('RGBA',(S,S)); out.putalpha(shadow.filter(ImageFilter.GaussianBlur(10)))
    top=Image.new('RGBA',(S,S)); top.paste(im.resize((W,W),Image.LANCZOS),(at,at),m)
    return Image.alpha_composite(out,top).resize((size,size),Image.LANCZOS)
if __name__=='__main__':
    out=sys.argv[1]
    sizes=[16,24,32,48,64,128,256]
    pics=[draw(s,s<=32) for s in sizes]
    pics[-1].save(f'{out}/icon.ico',sizes=[(s,s) for s in sizes],append_images=pics[:-1])
    draw(512,False).save(f'{out}/icon.png')
    if shutil.which('iconutil'):
        with tempfile.TemporaryDirectory() as folder:
            icons=f'{folder}/icon.iconset'; os.mkdir(icons)
            for s in (16,32,128,256,512):
                draw(s,s<=32,True).save(f'{icons}/icon_{s}x{s}.png')
                draw(s*2,s*2<=32,True).save(f'{icons}/icon_{s}x{s}@2x.png')
            subprocess.run(['iconutil','-c','icns',icons,'-o',f'{out}/icon.icns'],check=True)
