#!/usr/bin/env bash
# Downloads the raw recordings the candidate sets are built from into raw/
# (~310 MB, gitignored). Sources and licenses: see README.md.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p raw; cd raw
UA="audio-research-script/0.1"
B="https://theremin.music.uiowa.edu/sound%20files/MIS/Percussion"
get() { [ -s "$2" ] || curl -sfL -A "$UA" -o "$2" "$1" || echo "FAIL $1"; }
for n in C6 D6 E6 G6 A6 C7; do
  get "$B/crotales/crotale.$n.pp.aif" "crot_${n}_pp.aif"
  get "$B/crotales/crotale.$n.ff.aif" "crot_${n}_ff.aif"
done
for g in 20windgong 22tamtam 28tamtam 40tamtam; do for v in pp mf; do
  get "$B/gongs%20%26%20tamtams/$g.$v.aif" "${g}_$v.aif"; done; done
for n in 1 3 5; do get "$B/hand%20percussion/graniteblocks/graniteblock$n.pp.aif" "granite${n}_pp.aif"; done
for w in 5.5wb 7wb 10wb; do get "$B/hand%20percussion/woodblocks/$w.pp.aif" "wb_$w.aif"; done
for c in 1 3 5; do get "$B/hand%20percussion/claves/clave$c.pp.aif" "clave$c.aif"; done
for i in 1 2 3 4 5; do get "https://raw.githubusercontent.com/sanderland/katrain/master/katrain/sounds/stone$i.wav" "kt_stone$i.wav"; done
get "https://raw.githubusercontent.com/sanderland/katrain/master/katrain/sounds/capturing.wav" "kt_capturing.wav"
for i in 0 1 2 3 4; do get "https://raw.githubusercontent.com/SabakiHQ/Sabaki/master/data/$i.mp3" "sab_$i.mp3"; done
for f in heartbeat_slow_0.wav heartbeat_fast_0.wav heartbeat.mp3_.flac; do
  get "https://opengameart.org/sites/default/files/$f" "hb_$f"; done
echo done
