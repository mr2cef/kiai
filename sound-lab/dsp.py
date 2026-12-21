"""Shared DSP for the sound lab: loading, trimming, room, loudness (ADR 0005)."""
import re, subprocess
import numpy as np
from numpy.lib.stride_tricks import sliding_window_view as swv

SR = 48000
rng = np.random.default_rng(7)

def load(path):
    b = subprocess.run(["ffmpeg","-v","error","-i",str(path),"-f","f32le","-ac","2","-ar",str(SR),"-"],capture_output=True,check=True).stdout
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

TARGET = {"stone":-24,"excellent":-27,"brilliant":-24,"inaccuracy":-27,"mistake":-24,"blunder":-21,"urgent":-26,"heartbeat":-25}
def loudness(x):
    """EBU R128 integrated loudness (K-weighted) via ffmpeg; short sounds are
    looped to 1.5 s so the 400 ms gating has something to measure."""
    y = x
    while len(y) < int(1.5*SR): y = np.vstack([y, x])
    r = subprocess.run(["ffmpeg","-hide_banner","-f","f32le","-ar",str(SR),"-ac","2","-i","-","-af","ebur128","-f","null","-"],
                       input=y.astype(np.float32).tobytes(), capture_output=True)
    m = re.findall(r"I:\s+(-?[0-9.]+) LUFS", r.stderr.decode())
    return float(m[-1]) if m else -70.0
def limit(x, ceiling_db=-3, look=0.005, release=0.08):
    """Look-ahead peak limiter: only the transients are turned down."""
    c = 10**(ceiling_db/20); a = np.abs(x).max(1)
    g = np.minimum(1, c/np.maximum(a, 1e-9))
    w = int(look*SR)
    gp = np.concatenate([g, np.ones(w)]); g = swv(gp, w+1).min(1)[:len(x)]
    r = np.exp(-1/(release*SR)); out = np.empty_like(g); s = 1.0
    for i in range(len(g)):
        s = g[i] if g[i] < s else r*s + (1-r)*g[i]; out[i] = s
    return x*out[:,None]
def level(x, role):
    for _ in range(3):  # limiting lowers loudness; converge on the target
        x = limit(x * 10**((TARGET[role]-loudness(x))/20))
    return x
