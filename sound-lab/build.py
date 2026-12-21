"""Builds 5 candidate sound sets from real recordings into OUT/<set>/<role>.ogg."""
import sys, pathlib, json
import numpy as np
import dsp
from dsp import *
RAW = pathlib.Path(sys.argv[1]); OUT = pathlib.Path(sys.argv[2])

def load(name):
    return dsp.load(RAW/name)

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
meta = {}
for s, roles in sets.items():
    meta[s] = {}
    for r, x in roles.items():
        if x is None: meta[s][r] = None; continue
        x = level(tail_trim(x), r); save(x, OUT/s/f"{r}.ogg"); meta[s][r] = round(len(x)/SR,2)
(OUT/"meta.json").write_text(json.dumps(meta, indent=1))
print(json.dumps(meta))
