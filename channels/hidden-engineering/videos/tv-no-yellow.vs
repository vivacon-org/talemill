title: There Is No Yellow in Your Screen
series: hidden-engineering
about: Look at a banana on your phone. The screen makes no yellow light at all. Your brain is doing it.
tags: how it works, screens, pixels, rgb, color, television, engineering, explained, animation
voice: am_michael
speed: 1.12
music: funshine
thumb: 2.2 "THIS IS NOT|YELLOW"
source: Wikipedia, "RGB color model" (CC BY-SA 4.0) https://en.wikipedia.org/wiki/RGB_color_model
source: Wikipedia, "Trichromacy" (CC BY-SA 4.0) https://en.wikipedia.org/wiki/Trichromacy
source: LG Display Newsroom, "Display 101: Color Depth" https://news.lgdisplay.com/en/?p=143911
---
== room style=living
@ tvzoom#t c.mid zoom=0
Look at this yellow {cam zoom=1.2 on=t} banana. {cam reset} {!hush gain=0.7} (0.2) {"NO YELLOW" c.top stamp} There is no yellow in it. {!boom gain=0.5} None.

== dark cut=whip
@ tvzoom#t c.mid zoom=0
Don't believe me? {t zoom=0.62 dur=2} {!whoosh} Let's zoom in. {t zoom=0.86 dur=1.6} {!whoosh gain=0.7} And in. {t zoom=1 dur=1.4} {!whoosh gain=0.5} And in. (0.4) {+label#n c.top text="RED. GREEN. THAT'S IT."} Red stripes. Green stripes. {!ding} That is the banana.

== paper cut=slide
@ subpixel#p c.mid r=0 g=0 b=0
Every {+label#n c.top text="1 PIXEL"} dot on your screen is three tiny lights. {p r=255} {!pop} Red, {p g=255} {!pop} green, {p b=255} {!pop} and blue. {p r=0 g=0 b=0} That's all it has.
{+label#n c.top text="RED + GREEN"} Turn on red {p r=255} {!tick} and green {p g=214} {!tick} together, {!ding} and you see yellow.

== dark cut=tear
@ rgbmix#m c.mid b=0
But red and green light {m gap=0.6} don't become {m gap=0.3} {!hush gain=0.5} yellow light. {+question c.top} So where does the yellow {m gap=1} come from?

== paper cut=whip
@ icon:eye#e c.top s=1.7; cones#c c.low r=0 g=0 b=0 s=0.8
From {!pop} you. Your eye has three kinds of {c r=255 g=255 b=255} color sensors. {c r=0 g=0 b=0} One is best at {c r=255} {!tick} red, {c r=0 g=255} {!tick} one at green, {c g=0 b=255} {!tick} one at blue.

== paper cut=cut
@ cones#c c.mid r=0 g=0 b=0; 
When real {+icon:banana#b l.top s=1.2} yellow light comes in, {c r=230 g=230} {!pop} red and green both shout. {-b} {c r=0 g=0} (0.2)
Your {+icon:television#t l.top s=1.2} screen just shines red and green, {c r=230 g=230} {!pop} and the same two shout. {!hush gain=0.4} {+icon:brain#h r.top s=1.3} Your brain {h shake} can't tell the difference.

== rays color=gold cut=slide
@ icon:brain#h c.air s=2.4; you#y l face=shock pose=panic
So it {!tada} {"FAKE YELLOW" c.top stamp} makes up a yellow. {y face=crazy} Your screen {!rimshot} {h hop} is a magic trick, and your brain falls for it every time.

== tech cut=tear
@ lcd#l c.mid r=255 g=255 b=255
How do you {+label#n c.top text="TINY SHUTTERS"} get the other colors? {-n} On an LCD screen, there is one white lamp behind the red, green and blue. 
{l r=40 g=200 b=120} {!slide gain=0.5} In front of it, liquid crystals {l r=255 g=90 b=20} open and close {l r=120 g=40 b=230} like tiny window blinds.
{+label#n c.top text="256 STEPS EACH"} Each one has two hundred fifty six steps. {-l} {+count#k c.mid n=16777216 text="COLORS" dur=1.2} {!count} Multiply that, and you get 16 million colors.

== tech cut=slide
@ count#k c.mid n=8000000 text="PIXELS IN A 4K TV" 
And a 4K TV does that {k pulse} for {!count gain=0.6} eight million dots, {+label#n c.floor text="60 times every second" size=56} {!whoosh} sixty times every second.

== room style=living cut=iris
@ tvzoom#t c.mid zoom=0; you#y l s=0.75 dy=150 z=3 face=smug pose=think
All that work {+arrow r.mid rot=180} {!hush gain=0.7} to show you {y pose=point face=grin} (0.2) {"A BANANA" c.top} {!rimshot} a banana that isn't there.
