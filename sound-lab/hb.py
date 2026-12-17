import sys, re, subprocess, pathlib, numpy as np
SR=48000; RAW=pathlib.Path("raw"); OUT=pathlib.Path("out/heartbeats"); OUT.mkdir(parents=True, exist_ok=True)
rng=np.random.default_rng(3)
def load(n):
    b=subprocess.run(["ffmpeg","-v","error","-i",str(RAW/n),"-f","f32le","-ac","2","-ar",str(SR),"-"],capture_output=True,check=True).stdout
    return np.frombuffer(b,dtype=np.float32).reshape(-1,2).astype(np.float64)
def lp(x,fc):
    X=np.fft.rfft(x,axis=0); f=np.fft.rfftfreq(len(x),1/SR); X*=(1/np.sqrt(1+(f/fc)**4))[:,None]; return np.fft.irfft(X,len(x),axis=0)
def hp(x,fc):
    X=np.fft.rfft(x,axis=0); f=np.fft.rfftfreq(len(x),1/SR); X*=(1/np.sqrt(1+(fc/np.maximum(f,1e-3))**4))[:,None]; return np.fft.irfft(X,len(x),axis=0)
def pitch(x,s):
    r=2**(s/12); i=np.arange(0,len(x)-1,r); return np.stack([np.interp(i,np.arange(len(x)),x[:,c]) for c in (0,1)],1)
def fade(x,d):
    n=int(d*SR); x=x.copy(); x[-n:]*=np.cos(np.linspace(0,np.pi/2,n))[:,None]**2; x[:64]*=np.linspace(0,1,64)[:,None]; return x
def ir(t60,dark):
    n=int(t60*1.1*SR); t=np.arange(n)/SR; h=np.stack([rng.standard_normal(n) for _ in (0,1)],1)*np.exp(-6.9*t/t60)[:,None]
    h=lp(h,dark); return h/np.sqrt((h**2).sum()/2)
def reverb(x,t60,wet,dark=1500):
    h=ir(t60,dark); n=len(x)+len(h); N=1<<(n-1).bit_length()
    y=np.fft.irfft(np.fft.rfft(x,N,axis=0)*np.fft.rfft(h,N,axis=0),N,axis=0)[:n]; y*=np.abs(x).max()/np.abs(y).max()
    return (1-wet)*np.vstack([x,np.zeros((len(h),2))])+wet*y
def loud(x):
    y=x
    while len(y)<int(1.5*SR): y=np.vstack([y,x])
    r=subprocess.run(["ffmpeg","-hide_banner","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-af","ebur128","-f","null","-"],input=y.astype(np.float32).tobytes(),capture_output=True)
    return float(re.findall(r"I:\s+(-?[0-9.]+) LUFS",r.stderr.decode())[-1])
def limit(x,c_db=-3):
    c=10**(c_db/20); a=np.abs(x).max(1); g=np.minimum(1,c/np.maximum(a,1e-9))
    w=int(0.005*SR); from numpy.lib.stride_tricks import sliding_window_view as swv
    g=swv(np.concatenate([g,np.ones(w)]),w+1).min(1)[:len(x)]; r=np.exp(-1/(0.08*SR)); o=np.empty_like(g); s=1.0
    for i in range(len(g)): s=g[i] if g[i]<s else r*s+(1-r)*g[i]; o[i]=s
    return x*o[:,None]
def level(x,t=-25):
    for _ in range(3): x=limit(x*10**((t-loud(x))/20))
    return x
def save(x,name):
    subprocess.run(["ffmpeg","-v","error","-y","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-c:a","libvorbis","-q:a","5",str(OUT/f"{name}.ogg")],input=np.clip(x,-1,1).astype(np.float32).tobytes(),check=True)

slow=load("hb_heartbeat_slow_0.wav")
beat=slow[:int(0.62*SR)]                       # one lub-dub
env=np.abs(beat).max(1); beat=beat[max(0,np.argmax(env>env.max()*0.01)-96):]
beat=fade(beat[:int(0.58*SR)],0.12)
mono=lambda x: np.repeat(x.mean(1,keepdims=True),2,1)

# A Echt: the recording, cleaned (rumble and hiss off), a little room
a=hp(lp(mono(beat),1200),30); save(level(reverb(a,0.5,0.12)),"a-echt")
# B Tief: same beat a minor third lower, darker, more chest
b=hp(lp(pitch(mono(beat),-3),500),25); save(level(reverb(b,0.6,0.12,900)),"b-tief")
# C Körper: designed sub thumps under the real beat (felt as much as heard)
def thump(f0,f1,dur,amp):
    t=np.arange(int(dur*SR))/SR; f=f1+(f0-f1)*np.exp(-t/0.03); ph=2*np.pi*np.cumsum(f)/SR
    e=(1-np.exp(-t/0.004))*np.exp(-t/(dur/4)); return amp*np.sin(ph)*e
on=np.abs(mono(beat)).max(1); k=int(0.2*SR); s2=k+np.argmax(on[k:]>on.max()*0.25)
sub=np.zeros(len(beat)); t1=thump(75,42,0.22,1.0); t2=thump(85,50,0.16,0.7)
sub[:len(t1)]+=t1; sub[s2:s2+len(t2)]+=t2[:len(sub)-s2]
c=0.55*lp(mono(beat),700)+0.9*np.repeat(sub[:,None],2,1); save(level(reverb(c,0.5,0.1,800)),"c-koerper")
# D Fern: heard through water and stone, in a long hall; mystic, quiet
d=lp(pitch(mono(beat),-5),220); save(level(reverb(d,2.8,0.35,600),-28),"d-fern")
print("ok", round(s2/SR,3))
