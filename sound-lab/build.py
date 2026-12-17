"""Builds 5 candidate sound sets from real recordings into OUT/<set>/<role>.ogg."""
import subprocess, sys, pathlib, json
import numpy as np
SR = 48000
RAW = pathlib.Path(sys.argv[1]); OUT = pathlib.Path(sys.argv[2])
rng = np.random.default_rng(7)

def load(name):
    b = subprocess.run(["ffmpeg","-v","error","-i",str(RAW/name),"-f","f32le","-ac","2","-ar",str(SR),"-"],capture_output=True,check=True).stdout
    return np.frombuffer(b,dtype=np.float32).reshape(-1,2).astype(np.float64)

def onsets(x, thr_db=-38, min_gap=0.4):
    env = np.abs(x).max(1)
    win = int(0.01*SR); e = np.convolve(env, np.ones(win)/win, "same")
    thr = e.max()*10**(thr_db/20); res=[]; last=-1e9
    above = e > thr
    for i in np.flatnonzero(above[1:] & ~above[:-1]):
        if i-last > min_gap*SR: res.append(i); last=i
    return res

def trim(x, thr_db=-45):
    env = np.abs(x).max(1); thr = env.max()*10**(thr_db/20)
    i = np.argmax(env > thr); return x[max(0,i-int(0.003*SR)):]

def cut(x, dur, fade):
    x = x[:int(dur*SR)].copy(); n=int(fade*SR); n=min(n,len(x))
    x[-n:] *= np.cos(np.linspace(0,np.pi/2,n))[:,None]**2; return x

def pitch(x, semis):
    if not semis: return x
    r = 2**(semis/12); idx = np.arange(0, len(x)-1, r)
    return np.stack([np.interp(idx, np.arange(len(x)), x[:,c]) for c in (0,1)],1)

def lowpass(x, fc):
    a = np.exp(-2*np.pi*fc/SR); y = np.zeros_like(x); s = np.zeros(2)
    for i in range(len(x)): s = (1-a)*x[i] + a*s; y[i]=s
    return y

def lp_fast(x, fc):
    X = np.fft.rfft(x, axis=0); f = np.fft.rfftfreq(len(x), 1/SR)
    X *= (1/np.sqrt(1+(f/fc)**4))[:,None]; return np.fft.irfft(X, len(x), axis=0)

def ir(t60, bright=6000, dark=1500, pre=0.02, width=1.0):
    n = int((t60*1.1+pre)*SR); t = np.arange(n)/SR
    out = np.zeros((n,2))
    for c in range(2):
        noise = rng.standard_normal(n)
        env = np.exp(-6.9*np.maximum(t-pre,0)/t60) * (t>=pre)
        # brightness falls over time: crossfade bright→dark filtered noise
        nb = lp_fast(noise[:,None], bright)[:,0]; nd = lp_fast(noise[:,None], dark)[:,0]
        mix = np.clip((t-pre)/(t60*0.5),0,1)
        out[:,c] = env*((1-mix)*nb + mix*nd)
    # early reflections
    for d,g in [(0.011,0.5),(0.017,0.35),(0.023,0.3),(0.031,0.22)]:
        k=int(d*SR); out[k,0]+=g; out[int(k*1.13),1]+=g
    m = out.mean(1,keepdims=True); out = m + width*(out-m)
    return out/np.sqrt((out**2).sum()/2)

def reverb(x, t60, wet, **kw):
    if wet<=0: return x
    h = ir(t60, **kw); n = len(x)+len(h)
    N = 1<<(n-1).bit_length()
    y = np.fft.irfft(np.fft.rfft(x,N,axis=0)*np.fft.rfft(h,N,axis=0),N,axis=0)[:n]
    dry = np.vstack([x, np.zeros((len(h),2))])
    y = y/ (np.abs(y).max()+1e-9) * np.abs(x).max()
    return (1-wet)*dry + wet*y

def tail_trim(x, thr_db=-60, fade=0.3):
    env = np.abs(x).max(1); thr = env.max()*10**(thr_db/20)
    last = len(env)-np.argmax(env[::-1] > thr)
    return cut(x, last/SR+0.05, min(fade, last/SR/2))

def mix(*parts):
    n = max(int(off*SR)+len(s) for off,s,g in parts); y=np.zeros((n,2))
    for off,s,g in parts: k=int(off*SR); y[k:k+len(s)] += g*s
    return y

def norm(x, peak_db):
    return x/ (np.abs(x).max()+1e-9) * 10**(peak_db/20)

def save(x, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    x = np.clip(x, -1, 1).astype(np.float32)
    subprocess.run(["ffmpeg","-v","error","-y","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-c:a","libvorbis","-q:a","5",str(path)],input=x.tobytes(),check=True)

# ---------------------------------------------------------------- sources
S = {}
def src(key, file, dur, fade, semis=0, thr=-45):
    x = trim(load(file), thr); x = pitch(x, semis); S[key] = cut(x, dur, fade)
kt = trim(load("kt_stone3.wav"),-40); sab = trim(load("sab_2.mp3"),-40)
gran = trim(load("granite3_pp.aif")); clave = trim(load("clave3.aif"))
wb7 = trim(load("wb_7wb.aif")); wb10 = trim(load("wb_10wb.aif")); wb55 = trim(load("wb_5.5wb.aif"))
crot = {n: trim(load(f"crot_{n}_pp.aif")) for n in ["C6","D6","E6","G6","A6","C7"]}
crotf = {n: trim(load(f"crot_{n}_ff.aif")) for n in ["C6","E6","G6"]}
tam28 = trim(load("28tamtam_pp.aif"),-50); tam40 = trim(load("40tamtam_mf.aif"),-50)
tam22 = trim(load("22tamtam_pp.aif"),-50); wind = trim(load("20windgong_pp.aif"),-50)

def heartbeat(hit, semis, lp, gap=0.26):
    h = lp_fast(pitch(hit, semis), lp); h = cut(h, 0.35, 0.25)
    return mix((0,h,1.0),(gap,h,0.6))

sets = {}
# 1 GOBAN: pure, close, dry-ish. The board itself.
room = dict(t60=0.6, wet=0.12, bright=7000, dark=2500)
sets["1-goban"] = {
 "stone": norm(reverb(kt,**room),-6),
 "excellent": norm(reverb(cut(crot["E6"],1.6,1.2),**room),-14),
 "brilliant": norm(reverb(mix((0,cut(crot["G6"],2.2,1.6),1),(0.12,cut(crot["C7"],2.2,1.6),0.8)),**room),-11),
 "inaccuracy": norm(reverb(wb7,**room),-12),
 "mistake": norm(reverb(mix((0,wb10,1),(0.32,wb10,0.8)),**room),-9),
 "blunder": norm(reverb(cut(tam28,3.0,2.2),**room),-6),
 "urgent": norm(reverb(cut(wind,2.5,2.0),**room),-12),
 "heartbeat": norm(heartbeat(wb10,-14,400),-10),
}
# 2 TEMPEL: granite, bronze and tamtam in a long stone hall
hall = dict(t60=3.8, wet=0.38, bright=5000, dark=1200)
sets["2-tempel"] = {
 "stone": norm(reverb(cut(gran,0.5,0.3),t60=2.2,wet=0.25,bright=5000,dark=1500),-6),
 "excellent": norm(reverb(cut(crot["D6"],2.5,2.0),**hall),-14),
 "brilliant": norm(reverb(mix((0,cut(crot["A6"],3,2.5),1),(0.18,cut(crot["E6"],3,2.5),0.8),(0.36,cut(crot["A6"],3,2.5),0.5)),**hall),-11),
 "inaccuracy": norm(reverb(pitch(wb55,-5),**hall),-12),
 "mistake": norm(reverb(cut(lp_fast(tam28,2500),2.5,1.8),**hall),-9),
 "blunder": norm(reverb(cut(tam40,5.0,3.5),**hall),-5),
 "urgent": norm(reverb(cut(pitch(wind,-3),3.5,2.8),**hall),-11),
 "heartbeat": norm(reverb(heartbeat(cut(tam28,0.5,0.3),-12,300),t60=1.5,wet=0.2),-9),
}
# 3 KRISTALL: bronze crotales tuned to clean chords; mistakes turn dissonant and deep
glass = dict(t60=2.6, wet=0.3, bright=9000, dark=3000)
def note(n, oct_shift=0, dur=3.0):
    base = {"C":0,"D":2,"E":4,"G":7,"A":9}
    want = {"C":0,"Db":1,"D":2,"Eb":3,"E":4,"F":5,"Gb":6,"G":7,"Ab":8,"A":9,"Bb":10,"B":11}[n]
    src_n = min(base, key=lambda k: abs(base[k]-want))
    x = pitch(crot[src_n+"6"], want-base[src_n] + 12*oct_shift)
    return cut(x, dur, dur*0.7)
V = lambda n, o=0: note(n, o)
sets["3-kristall"] = {
 "stone": norm(reverb(clave,t60=1.2,wet=0.2,bright=8000,dark=3000),-8),
 "excellent": norm(reverb(V("G"),**glass),-13),
 "brilliant": norm(reverb(mix((0,V("C"),1),(0.11,V("E"),0.9),(0.22,V("G"),0.85),(0.33,cut(crot["C7"],2.5,2),0.6)),**glass),-10),
 "inaccuracy": norm(reverb(mix((0,V("D",-1),1),(0.0,V("Eb",-1),0.6)),**glass),-12),
 "mistake": norm(reverb(mix((0,V("Gb",-2),1),(0,V("C",-2),0.9)),**glass),-9),
 "blunder": norm(reverb(mix((0,V("C",-3),1),(0,V("Db",-3),0.8),(0,cut(tam28,3,2.2),0.5)),**glass),-6),
 "urgent": norm(reverb(mix((0,V("A",-1),0.6),(0.4,V("A"),0.4)),**glass),-12),
 "heartbeat": norm(heartbeat(wb10,-17,300),-10),
}
# 4 NEBEL: real sources slowed, deepened and reversed: mystic, cinematic
space = dict(t60=6.0, wet=0.5, bright=4000, dark=900, width=1.0)
def rev_swell(x, dur):
    y = reverb(cut(x,dur,dur*0.5),t60=3,wet=0.7)[::-1]; return cut(y, len(y)/SR, 0.05)
sets["4-nebel"] = {
 "stone": norm(reverb(sab,t60=2.5,wet=0.3,bright=4000,dark=1000),-7),
 "excellent": norm(reverb(cut(pitch(crot["G6"],-12),3.5,3),**space),-14),
 "brilliant": norm(reverb(mix((0,rev_swell(crot["E6"],1.5),0.6),(0.0,np.zeros((1,2)),0),( (len(rev_swell(crot["E6"],1.5))/SR), cut(pitch(crot["C6"],-12),3.5,3),1)),**space),-11),
 "inaccuracy": norm(reverb(cut(pitch(crot["D6"],-19),2.5,2),**space),-12),
 "mistake": norm(reverb(cut(lp_fast(pitch(tam28,-5),2500),3.5,2.5),**space),-8),
 "blunder": norm(reverb(cut(pitch(tam40,-12),6.0,4.5),**space),-5),
 "urgent": norm(reverb(rev_swell(wind,2.5),**space),-11),
 "heartbeat": norm(reverb(heartbeat(cut(tam40,0.6,0.4),-19,200,0.28),t60=2,wet=0.25),-8),
}
# 5 STILLE: only what matters: the stone, a single bronze for the best, a low gong for blunders
sets["5-stille"] = {
 "stone": sets["1-goban"]["stone"],
 "excellent": None,
 "brilliant": norm(reverb(cut(crot["E6"],2.8,2.2),t60=3,wet=0.3,bright=6000,dark=1500),-13),
 "inaccuracy": None,
 "mistake": None,
 "blunder": norm(reverb(cut(tam28,4.0,3.0),t60=3,wet=0.3,bright=5000,dark=1200),-7),
 "urgent": None,
 "heartbeat": sets["1-goban"]["heartbeat"],
}
TARGET = {"stone":-24,"excellent":-27,"brilliant":-24,"inaccuracy":-27,"mistake":-24,"blunder":-21,"urgent":-26,"heartbeat":-25}
def loudness(x):
    """EBU R128 integrated loudness (K-weighted) via ffmpeg; short sounds are
    looped to 1.5 s so the 400 ms gating has something to measure."""
    y = x
    while len(y) < int(1.5*SR): y = np.vstack([y, x])
    r = subprocess.run(["ffmpeg","-hide_banner","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-af","ebur128","-f","null","-"],
                       input=y.astype(np.float32).tobytes(), capture_output=True)
    import re
    m = re.findall(r"I:\s+(-?[0-9.]+) LUFS", r.stderr.decode())
    return float(m[-1]) if m else -70.0
def limit(x, ceiling_db=-3, look=0.005, release=0.08):
    """Look-ahead peak limiter: only the transients are turned down."""
    c = 10**(ceiling_db/20); a = np.abs(x).max(1)
    g = np.minimum(1, c/np.maximum(a, 1e-9))
    w = int(look*SR)
    from numpy.lib.stride_tricks import sliding_window_view as swv
    gp = np.concatenate([g, np.ones(w)]); g = swv(gp, w+1).min(1)[:len(x)]
    r = np.exp(-1/(release*SR)); out = np.empty_like(g); s = 1.0
    for i in range(len(g)):
        s = g[i] if g[i] < s else r*s + (1-r)*g[i]; out[i] = s
    return x*out[:,None]
def level(x, role):
    for _ in range(3):  # limiting lowers loudness; converge on the target
        x = limit(x * 10**((TARGET[role]-loudness(x))/20))
    return x
meta = {}
for s, roles in sets.items():
    meta[s] = {}
    for r, x in roles.items():
        if x is None: meta[s][r] = None; continue
        x = level(tail_trim(x), r); save(x, OUT/s/f"{r}.ogg"); meta[s][r] = round(len(x)/SR,2)
(OUT/"meta.json").write_text(json.dumps(meta, indent=1))
print(json.dumps(meta))
