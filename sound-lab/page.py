import json, pathlib
OUT = pathlib.Path(__file__).parent / "out"
meta = json.loads((OUT/"meta.json").read_text())
info = {
 "1-goban": ("Goban", "Pur und nah: echter Stein auf Kaya (KaTrain), kleine Bronze-Crotales, Holzblock, Tamtam. Kaum Hall – klingt wie am echten Brett."),
 "2-tempel": ("Tempel", "Granit, Bronze und Tamtam in einer langen Steinhalle. Feierlich, mystisch, mehr Nachklang."),
 "3-kristall": ("Kristall", "Gestimmte Bronze-Crotales: gute Züge als reiner Dur-Klang, Fehler werden dissonant und tiefer. Klare Hierarchie."),
 "4-nebel": ("Nebel", "Echte Bronze und Gongs, verlangsamt, vertieft, rückwärts angeschwollen, in weitem Raum. Am meisten „mystisch“, filmisch."),
 "5-stille": ("Stille", "Weniger ist mehr: nur der Stein, ein Bronzeton für brillante Züge, ein tiefer Gong bei Blundern. Alles andere nur visuell."),
}
roles = [("stone","Stein setzen"),("excellent","Excellent"),("brilliant","Brilliant"),("inaccuracy","Inaccuracy"),("mistake","Mistake"),("blunder","Blunder"),("urgent","Dringender Zug (vorher)"),("heartbeat","Herzschlag (1 Schlag)")]
demo = [("stone",0),("stone",1.6),("excellent",1.75),("stone",3.6),("stone",5.0),("inaccuracy",5.15),("stone",7.2),("stone",8.6),("urgent",9.6),("stone",11.8),("brilliant",11.95),("stone",14.8),("stone",16.2),("mistake",16.35),("stone",19.0),("stone",20.4),("blunder",20.55)]
h = ['''<!doctype html><meta charset=utf-8><title>Kiai – 5 Klangvorschläge</title>
<style>
body{font-family:Georgia,serif;background:#16130f;color:#e9e2d4;margin:2rem auto;max-width:1250px;line-height:1.4}
h1{font-weight:normal;letter-spacing:.04em} .sub{color:#a59c90;font-family:system-ui;font-size:.9rem}
.grid{display:grid;grid-template-columns:repeat(5,1fr);gap:1rem;margin-top:1.5rem}
.set{background:#211c17;border:1px solid #3a3129;border-radius:10px;padding:1rem}
.set h2{margin:.2rem 0;font-weight:normal;color:#d9b36c} .set p{font-family:system-ui;font-size:.82rem;color:#bdb3a5;min-height:6.5em}
button{display:block;width:100%;margin:.3rem 0;padding:.45rem .6rem;background:#2c251f;color:#e9e2d4;border:1px solid #4a4037;border-radius:6px;cursor:pointer;text-align:left;font-family:system-ui;font-size:.85rem}
button:hover{border-color:#d9b36c} button.demo{background:#d9b36c;color:#16130f;font-weight:600;text-align:center}
button.off{opacity:.35;cursor:default} .hb{display:flex;gap:.3rem} .hb button{flex:1;text-align:center}
</style>
<h1>気合 Kiai · fünf Klangrichtungen</h1>
<p class=sub>Alle aus echten Aufnahmen: Go-Steine aus KaTrain (MIT, Stein-Sounds von Jordan Seaward), Sabaki (MIT), Bronze-Crotales, Gongs, Tamtams, Holz- und Granitblöcke der University of Iowa (frei, ohne Einschränkungen). Kopfhörer empfohlen. Zuerst „Probe-Partie“ – das ist, wie es sich im Spiel anfühlt.</p>
<div class=grid>''']
for s,(name,desc) in info.items():
    h.append(f'<div class=set><h2>{name}</h2><p>{desc}</p><button class=demo onclick="demo(\'{s}\')">▶ Probe-Partie</button>')
    for r,label in roles:
        if meta[s].get(r) is None: h.append(f'<button class=off>— {label}: still</button>')
        elif r=="heartbeat": h.append(f'<div class=hb><button onclick="beat(\'{s}\',60)">♥ 60</button><button onclick="beat(\'{s}\',90)">♥ 90</button><button onclick="beat(\'{s}\',120)">♥ 120</button></div>')
        else: h.append(f'<button onclick="play(\'{s}\',\'{r}\')">▶ {label}</button>')
    h.append('</div>')
hbs=[("a-echt","A · Echt","Die CC0-Aufnahme eines echten Herzschlags, gereinigt, wenig Raum."),
     ("b-tief","B · Tief","Dieselbe Aufnahme eine kleine Terz tiefer und dunkler: mehr Brustkorb."),
     ("c-koerper","C · Körper","Echter Herzschlag plus tiefe Sub-Impulse darunter: man spürt ihn mehr als man ihn hört (Kopfhörer!)."),
     ("d-fern","D · Fern","Tief, gedämpft, in weiter Halle – wie durch Stein gehört. Leise, mystisch.")]
h.append('</div><h1 style="margin-top:2.5rem">Herzschlag – vier Varianten</h1><p class=sub>Echte Aufnahme (CC0, OpenGameArt, „Heartbeat sounds“ von bart), unterschiedlich bearbeitet. Je 8 Schläge.</p><div class=grid style="grid-template-columns:repeat(4,1fr)">')
for k,name,desc in hbs:
    h.append(f'<div class=set><h2>{name}</h2><p style="min-height:4em">{desc}</p><div class=hb><button onclick="hb(\'{k}\',55)">♥ 55</button><button onclick="hb(\'{k}\',80)">♥ 80</button><button onclick="hb(\'{k}\',115)">♥ 115</button></div></div>')
h.append('</div><script>')
h.append("async function hb(k,bpm){stop();await ac.resume();const kk='heartbeats/'+k;if(!cache[kk]){const b=await (await fetch('out/'+kk+'.ogg')).arrayBuffer();cache[kk]=await ac.decodeAudioData(b)}for(let i=0;i<8;i++){const n=ac.createBufferSource();n.buffer=cache[kk];n.connect(ac.destination);n.start(ac.currentTime+0.05+i*60/bpm)}}")
h.append("const meta="+json.dumps(meta)+";const DEMO="+json.dumps(demo)+";")
h.append('''const ac=new AudioContext();const cache={};let timers=[];
async function buf(s,r){const k=s+'/'+r;if(!cache[k]){const b=await (await fetch('out/'+k+'.ogg')).arrayBuffer();cache[k]=await ac.decodeAudioData(b)}return cache[k]}
async function play(s,r,at=0){if(!meta[s][r])return;const b=await buf(s,r);const n=ac.createBufferSource();n.buffer=b;n.connect(ac.destination);n.start(ac.currentTime+at)}
function stop(){timers.forEach(clearTimeout);timers=[]}
async function demo(s){stop();await ac.resume();for(const [r,_] of DEMO)if(meta[s][r])await buf(s,r);for(const [r,t] of DEMO)play(s,r,t)}
async function beat(s,bpm){stop();await ac.resume();const b=await buf(s,'heartbeat');for(let i=0;i<8;i++){const n=ac.createBufferSource();n.buffer=b;n.connect(ac.destination);n.start(ac.currentTime+0.05+i*60/bpm)}}
</script>''')
(OUT.parent/"index.html").write_text("\n".join(h))
print("ok")
