# Script format (`.vs`)

The studio in the browser writes this text for you. You need this page only if you want
to write scripts by hand.

A script is the narration, with stage directions in `{ }` right before the word
where they happen. The voice decides the timing; you never write seconds.

```
title: The War Australia Lost to Birds
style: sticker
music: fenster-s-explanation
thumb: 2.4 "WE LOST|TO BIRDS"
source: Wikipedia, "Emu War" https://en.wikipedia.org/wiki/Emu_War
---
== outback
@ emu#e l face=smug; major#m r pose=salute
In {+year c.top text=1932} 1932, Australia went to {m pose=point face=yell} {!gun} war with birds.

== farm cut=slide
```

## Header

`title about tags style voice speed music formats thumb`, any number of `source:`
lines, and `cast: name = person wear=suit hat=bowler`. Also possible: `music_level`
and `sound_level` (percent), `watermark: @name`, `own: 1` (your own words, so no
source is needed) or `own: fiction` (an invented story, and the description says so), `series`.
`language: vi` says that it is told in Vietnamese (without it: English). `captions: on` or `captions: off`
says whether the words stand in the picture while they are said; without it they do in a tall video only.
A video from the user's pictures has `pictures: own` and `credit: @name`. The studio writes these itself, so that videos differ:
`shape` (the way of telling: straight, backwards, riddle, two-sides, one-day, one-thing,
recipe, trial, myth, numbers, witness, then-today), `hand` (the camera: lively, calm, near,
wide) and `ambience: yes` (quiet sounds of the place).
`thumb: <second> "LINE|LINE"`; `auto` instead of the second lets the studio look for the best moment.
`hook: no`: it begins calmly, and nobody checks the first ten seconds for a hook.
`tension:` says what keeps people in the story: `knows` (the viewer knows more than the hero), `thing` (one
thing comes back three times), `falls` (the hero really loses once), several with commas, or `none`.
`thing: ticket` names the thing that comes back; it stands there only when it is in at least three scenes.
A video has one format: a long one (`length: long`, or chapters, or over 3 minutes) is wide, all others
are tall. `formats: wide` or `formats: tall` is somebody who wants it otherwise.
`chapters: parts` says that the chapters of a long one are the parts of one story, not several stories.
`full: <video>` names the long video of the same channel to which a Short leads; with
`length: quick` it is a teaser. `teaser: yes` in a long one orders its teaser together with the film;
`teaser: twist` also says how it stops (`question`, `twist`, `feeling`, `half`, `danger`). In the teaser itself
`stops: twist` remembers it, so that the next one stops in another way.
`world: ancient Egypt, mud-brick houses, clay ovens, oil lamps` says when and where the story happens; without
it, it is today. `cast: you = person looks="an Egyptian man with short black hair, wearing a linen tunic"` says how
somebody looks there. Both are only for the painted styles ([painted](PAINTED.md)).
Shared characters are in `packs/core/cast.txt`.

## Scenes

`== background options cut=slide|tear|whip|iris|cut` starts a scene.
`@ a; b; c` puts things on stage before it opens. `<< name` puts
another video of the channel here (long videos; chapters and music come along).

Backgrounds: outback farm city road stadium room sea reef shore marsh deck sky cave sewer park
map rays paper dots blueprint desk dark tech cellar roof.
`city era=roman|medieval|victorian|1900|hanoi|modern`, `stadium grass=1` (soccer),
`sea open=1` (only water, for boats), `sea storm=1`, `shore storm=1`,
`room style=bedroom|lab|office|palace|attic|kitchen|shop|cafe|class|thermae|living|bath|hotel`
(`cafe` a restaurant, `class` a classroom, `thermae` a Roman bath).
Any of them: `night dusk dawn fog rain snow sick dust scroll`.

Special ones: `split a=HIM b=HER left=room right=park`, `chat title=MOM`,
`photo file=x.jpg credit="..." move=in|out|left|right`. With `fit=whole` the picture is always seen
whole, on the colour of its own edge, and `focus=0.3,0.6` is where the camera goes when it comes nearer.

Moving drawings, worked out from real numbers. In plain narration a short name is enough
(second column); in the browser each has its own settings.

| Background | Plain | Options |
|---|---|---|
| `globe` | `[globe june paris]` | `day=172 mark="Paris\|Singapore" tilt=1` |
| `daylight` | `[daylight june paris singapore]` | `day= mark=` hours of sun |
| `orbit` | `[orbit seasons]` | `show=all\|earth\|seasons\|cannon`, `off= stop=` switch gravity or speed off |
| `moon` | `[moon full]` | `age=` days, `run=1` a whole month |
| `river` | `[river delta]` | `show=all\|cycle`, `at=0..1` from the mountain to the sea |
| `map` | `[map nile]` `[map paris]` | `river= pin= lon= lat= span=` |
| `fall` | `[fall moon earth]` | `on="Earth\|Moon"`, `show=feather\|lift\|cat\|sheet` |
| `curve` | `[curve car]` | `show=car\|coaster\|zoom`, `mph=1` |
| `kick` `pitch` | `[kick bend]` `[pitch 4-3-3]` | `show=bend\|spin\|angles`, `show=team\|offside\|pass f=4-3-3` |
| `wave` | `[wave chord]` | `show=string\|octave\|chord\|clash` |
| `traffic` | `[traffic]` | 22 cars on a ring road, a jam from nothing; `mph=1` |
| `birthday` | `[birthday 23]` | `people=23`, `start=` people at the beginning, `over=` seconds to fill the room |
| `wheel` `double` | `[wheel pi]` `[double chess]` | `show=pi\|sine`, `show=paper\|chess` |

`from=2.3` starts a drawing in the middle of its movement, good for a first scene.

## Cues

| Cue | Does |
|---|---|
| `{+cat#c r face=smug}` | a cat called `c` enters on the right |
| `{c face=angry pose=point}` | changes it; `-flag` turns a flag off |
| `{c >l}` | walks to the left |
| `{-c}` `{-c run}` `{-c drop}` | leaves (also fly fade spin left right) |
| `{"BIG TEXT" c.top stamp}` | words on screen, here as a rubber stamp |
| `{+bubble on=c text="No."}` | speech bubble at its mouth |
| `{!boom gain=0.6}` | a sound; `{!hush gain=0.8}` stops the music for 0.8 s |
| `{cam zoom=1.3 on=c}` `{cam punch}` `{cam shake}` `{cam reset}` | camera |
| `{cam see="the rower in a small boat" shot=close}` | painted styles only: here a new picture begins, and this is what it shows. `shot=wide\|medium\|close`; `take=2` paints it another time, `world="..."` is for a picture in another time or place than the story ([painted](PAINTED.md)) |
| `(0.4)` | a pause. The pause before the joke is the joke |
| `IBM~eye_bee_em` | shown one way, spoken another |
| `(sad) The dog left.` | how the sentence is said, at its start: `lively joy excited wow warm sad serious tense scary whisper afraid angry dry curious`. Without a mood the voice only reads |
| `The dog ^never left.` | the word with the weight |

**Places:** `ll l cl c cr r rr`, plus `.floor .low .mid .air .top`; then `dx= dy=`.
**On anything:** `s=1.4` size, `z=-1` behind, `shake spin float pulse hop flip`,
`in=drop|fade|left|right|zoom|walk`, `bob` (rocks on the water; everything with it moves as one).
People in a boat: `@ rower#a c dy=46 bob noshadow; rowboat#boat c dy=66 z=1 bob noshadow`.
In plain narration the words are enough: "She rowed out in a boat" at `[sea]` or `[shore]`.
**People:** poses stand hips point pointup cheer panic shrug salute think facepalm
cross hold present give drink reach tap wave write bow sneak sit lie slump walk
run; faces happy grin smug angry yell shock sad worried sick tired sus dead sleep
crazy proud; `hold=<prop>`; `bust` shows only the upper half (windows, beds).
**Animals:** emu rat cat bat pigeon dog have faces and moves. Others (octopus, horse,
seal, eagle and about 80 more) are played by their icon: in plain narration `[sea] octopus` is enough. **Icons:** 1,400 of them, `icon:name`.

`./run.sh vocab` lists everything; `./run.sh vocab fish` searches.

Rules the engine follows by itself: people face the middle; new words replace old
words, so there is only one thing to read (`keep` prevents it); cards at the top
stay on screen when the camera zooms; everything stays inside the picture.

## Plain narration (for `stage`)

```
title: ...
---
[farm] farmer, emu
In 1932, Australia went to war with birds. *THE BIRDS WON* The birds won.
```

For talks, chats and split screens a line starts with the speaker: `<mia> You said five
minutes.`, and a photo scene is `[photo: words to search for]`.

A blank line separates scenes. The `[place] who, who` line is optional.
`*TEXT*` is shown, not spoken.

## What makes it good

- The first sentence is the strangest true thing, in 14 words or fewer.
- Every sentence changes something in the picture.
- Set up, pause, punch line. Then move on; never explain the joke.
- The last line points back to the first.
- Only real numbers. If it is not in a source, it is not in the script.
