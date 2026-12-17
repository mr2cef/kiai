# Sound credits

## Sound sets and heartbeats

The five sound sets (`goban_*`, `temple_*`, `crystal_*`, `mist_*`, `silence_*`)
and the heartbeats `heartbeat_natural`, `heartbeat_low`, `heartbeat_body`,
`heartbeat_far` are built from the recordings below by `sound-lab/build.py`
and `sound-lab/hb.py` (trimmed, pitched, filtered, given a room, loudness
normalised). Rebuild them with the steps in `sound-lab/README.md`.

| Used in                                                                                                                                    | Source                                                                                                      | License                                          |
| ------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| crotales, gongs and tamtams, granite blocks, woodblocks, claves: most sounds of every set; the stone in `temple_stone` and `crystal_stone` | University of Iowa Electronic Music Studios, Musical Instrument Samples (theremin.music.uiowa.edu/MIS.html) | Free to use for any project without restrictions |
| `goban_stone`, `silence_stone`                                                                                                             | KaTrain, `katrain/sounds/stone3.wav` (stone sounds by Jordan Seaward), github.com/sanderland/katrain        | MIT, notice below                                |
| `mist_stone`                                                                                                                               | Sabaki, `data/2.mp3`, github.com/SabakiHQ/Sabaki                                                            | MIT, notice below                                |
| `heartbeat_natural`, `heartbeat_low`, `heartbeat_body`, `heartbeat_far`                                                                    | "Heartbeat sounds" by bart, opengameart.org/content/heartbeat-sounds (`heartbeat_slow_0.wav`)               | CC0 1.0                                          |

## Other library sounds

| Files                                                                                        | Source                                                                                                                  | License |
| -------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | ------- |
| `bong_*`, `click_*`, `confirmation_*`, `error_*`, `glass_*`, `pluck_*`, `select_*`, `tick_*` | Kenney, "Interface Sounds" (kenney.nl), via github.com/Calinou/kenney-interface-sounds                                  | CC0 1.0 |
| `impact_*`                                                                                   | Kenney, "Impact Sounds" (kenney.nl), via github.com/Boyquotes/kenney-impact-sounds-for-godot                            | CC0 1.0 |
| `heartbeat_deep`                                                                             | "Heartbeat (single sound)" by Independent.nu, opengameart.org/content/heartbeat-single-sound; trimmed to one beat, mono | CC0 1.0 |
| `heartbeat_light`                                                                            | "Heartbeat sounds" by bart, opengameart.org/content/heartbeat-sounds (`heartbeat_fast`); trimmed to one beat, mono      | CC0 1.0 |

All files are Ogg Vorbis.

## License notices

### KaTrain (`goban_stone`, `silence_stone`)

```
Copyright 2020 Sander Land and/or other authors of the content in this repository.
(See 'CONTRIBUTIONS.md' file for a list of authors as well as other indirect contributors).

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

------------------------------------------------------------------------------------
```

### Sabaki (`mist_stone`)

```
Copyright (c) 2015-2020 Yichuan Shen

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```
