# Makes the horns that are played from files: python make.py, with numpy and ffmpeg.
import os, wave, subprocess
import numpy as np
R=48000; rng=np.random.default_rng(4)
def T(d): return np.arange(int(d*R))/R
def ph(f): return 2*np.pi*np.cumsum(f)/R
def put(o,x,at,g=1):
    i=int(at*R); n=min(len(x),len(o)-i); o[i:i+n]+=g*x[:n]
def lp(x,fc):
    X=np.fft.rfft(x); f=np.fft.rfftfreq(len(x),1/R); return np.fft.irfft(X/(1+(f/fc)**4)**.5,len(x))
def bp(x,fc,q):
    X=np.fft.rfft(x); f=np.fft.rfftfreq(len(x),1/R)+1e-9; return np.fft.irfft(X/(1+1j*q*(f/fc-fc/f)),len(x))
def room(x,wet=.10,d=.35):
    k=int(.12*R); x=x.copy(); x[-k:]*=np.cos(np.linspace(0,np.pi/2,k))**2
    n=int(d*R); h=rng.standard_normal(n)*np.exp(-np.arange(n)/R*18); h=lp(h,5000); h/=np.sqrt((h**2).sum())
    L=len(x)+n; return np.pad(x,(0,n))+wet*np.fft.irfft(np.fft.rfft(x,L)*np.fft.rfft(h,L),L)
def whistle(fs,ts,d,vib=0):
    t=T(d); f=np.interp(t,ts,fs); f=lp(np.pad(f,R//10,mode='edge'),25)[R//10:R//10+len(t)]
    f=f*(1+vib*np.sin(2*np.pi*6.2*t)*np.clip((t-.35)*4,0,1)); p=ph(f)
    e=np.minimum(1,t/.03)*np.minimum(1,(d-t)/.05)
    breath=bp(rng.standard_normal(len(t)),1.0*np.mean(f),2.5)
    return e*(np.sin(p)+.16*np.sin(2*p+.4)+.07*np.sin(3*p)+.35*breath)
def slide():
    o=np.zeros(int(1.75*R)); put(o,whistle([620,700,1900],[0,.08,.62],.66),0); put(o,whistle([1900,1750,520],[0,.10,.85],.95,.012),.72); return room(o,.12)
def pulse(f,d,duty=.25):
    t=T(d); p=(np.cumsum(np.full(len(t),f))/R)%1; n=np.arange(1,int(16000/f)+1)
    x=sum(np.sin(np.pi*k*duty)/k*np.cos(2*np.pi*k*f*t) for k in n)
    return x
def level():
    ns=[523.25,659.26,783.99,1046.5,1318.5,1568.0]; o=np.zeros(int(1.3*R))
    for i,f in enumerate(ns):
        last=i==len(ns)-1; d=.55 if last else .085; x=pulse(f,d,.25 if not last else .5); t=T(d); x*=np.exp(-t*(5 if last else 4))*np.minimum(1,(d-t)/.004)
        put(o,x,i*.085,.9); put(o,x*.35,i*.085+.13)
        put(o,.7*pulse(f/2,d,.5)*np.exp(-t*5)*np.minimum(1,(d-t)/.004),i*.085)
    return room(lp(o,9000),.05)
def bell(f,d,parts,decay):
    t=T(d); return sum(a*np.sin(2*np.pi*f*r*t+i)*np.exp(-t*decay*k) for i,(r,a,k) in enumerate(parts))*np.minimum(1,t/.0015)
CH=[(1,1,1),(2,.55,1.4),(3,.18,2.2),(4.2,.28,3.5),(5.4,.14,5),(8.9,.08,9)]
def doorbell():
    o=np.zeros(int(2.6*R)); put(o,bell(659.26,2.2,CH,2.2),0); put(o,bell(523.25,2.1,CH,1.9),.48,1.05); return room(o,.2)
def chimes():
    # Pop goes the weasel, first lines, public domain
    c={'C':523.25,'D':587.33,'E':659.26,'F':698.46,'G':783.99,'A':880.0,'c':1046.5}
    s=[('C',2),('C',1),('D',2),('D',1),('E',1),('G',1),('E',1),('C',3),('C',2),('C',1),('D',2),('D',1),('E',3),('C',3)]
    s=[('C',2),('C',1),('D',2),('D',1),('E',1),('G',1),('E',1),('C',3),('A',3),('D',2),('F',1),('E',3),('C',3)]
    u=.115; o=np.zeros(int((sum(n for _,n in s)*u+1.2)*R)); at=0
    P=[(1,1,1),(2.0,.25,1.5),(2.76,.35,3),(5.4,.22,6),(8.9,.1,10)]
    for k,n in s:
        put(o,bell(c[k]*2,1.0,P,5),at); put(o,bell(c[k]*2*1.004,1.0,P,6),at+.004,.5); at+=n*u
    return room(o,.12)
def drum():
    ns=[(392,0),(493.88,.13),(587.33,.26),(783.99,.39),(659.26,.585),(783.99,.78)]; o=np.zeros(int(2.0*R))
    for f,a in ns:
        d=.9; t=T(d); w=1+.006*np.exp(-t*30); p=ph(f*w)
        x=np.sin(p)*np.exp(-t*4.5)+.75*np.sin(2*p+.3)*np.exp(-t*5)*(1-.6*np.exp(-t*28))+.38*np.sin(3.01*p)*np.exp(-t*8)+.22*np.sin(4.02*p)*np.exp(-t*10)+.10*np.sin(6.1*p)*np.exp(-t*18)
        x+=.12*bp(rng.standard_normal(len(t)),2600,1.2)*np.exp(-t*120)
        put(o,x*np.minimum(1,t/.002),a)
    return room(o,.18)
def fog():
    d=2.0; t=T(d); e=np.clip(t/.16,0,1)**1.5*np.clip((d-t)/.35,0,1); o=0
    for f,g in [(55,1),(82.6,.8),(110.4,.6)]:
        ff=f*(1-.05*np.exp(-t*9)); p=ph(ff); o=o+g*sum(np.sin(k*p+k*k*.7)/k**.75*np.exp(-(k*f/900)**1.3) for k in range(1,40))
    o=o*(1+.10*np.sin(2*np.pi*13*t)); o=np.tanh(o*.8)*e+.05*lp(rng.standard_normal(len(t)),700)*e
    o=np.concatenate([o,np.zeros(int(.7*R))]); return room(o,.28,.9)
def ufo():
    d=2.0; t=T(d); f=np.interp(t,[0,.18,.8,1.0,1.55,2],[330,523,523,784,659,392]); f=lp(np.pad(f,R//5,mode='edge'),9)[R//5:R//5+len(t)]
    p=ph(f*(1+.022*np.sin(2*np.pi*6.5*t))); x=np.sin(p)+.32*np.sin(2*p)+.14*np.sin(3*p)+.06*np.sin(4*p)
    return room(x*np.minimum(1,t/.06)*np.minimum(1,(d-t)/.15),.25,.7)
for n,f in dict(slide=slide,level_up=level,doorbell=doorbell,chimes=chimes,steel_drum=drum,foghorn=fog,ufo=ufo).items():
    x=f(); x=np.tanh(1.15*x/np.abs(x).max()); x=x/np.abs(x).max()*.8
    w=wave.open(n+'.wav','wb'); w.setparams((1,2,R,0,'NONE','')); w.writeframes((x*32767).astype('<i2').tobytes()); w.close()
    subprocess.run(['ffmpeg','-y','-loglevel','error','-i',n+'.wav','-c:a','libvorbis','-q:a','4','-map_metadata','-1','-fflags','+bitexact','-flags:a','+bitexact',n+'.ogg'],check=True)
    os.remove(n+'.wav')
