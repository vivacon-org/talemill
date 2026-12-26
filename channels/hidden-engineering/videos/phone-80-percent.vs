title: Why Your Phone Slows Down at 80%
series: hidden-engineering
about: Your phone charges fast, then crawls. It is not broken. It is protecting itself from growing metal spikes.
tags: how it works, battery, phone charging, 80 percent, lithium ion, engineering, explained, animation
style: toy3d
voice: am_michael
speed: 1.12
music: funky-energy-loop
thumb: 5.5 "WHY 80%|TAKES FOREVER"
source: Wikipedia, "Lithium-ion battery", section on constant-current constant-voltage charging (CC BY-SA 4.0) https://en.wikipedia.org/wiki/Lithium-ion_battery
source: iFixit, "Why Charging Your Gadgets Over 80% Is Such a Bad Idea" https://www.ifixit.com/News/90983/why-charging-your-gadgets-over-80-is-such-a-bad-idea
---
== room style=bedroom
@ phonebat#p r.low charge dy=-90 v=20; you#y l face=happy
Your phone goes from {p dur=1.4 v=79} twenty to eighty {y face=grin pose=cheer} percent {p hop} really fast. {!count gain=0.6; p -hop v=81} And then... {!hush gain=1.4; y face=tired pose=slump; +flies on=y; "WHY?" c.top} it takes forever. {cam on=p zoom=1.2} That is on purpose. (0.5)

== blueprint cut=slide
@ battery#b c.mid v=15
Let's {!pop} open it up. {+label#n c.top text="INSIDE THE BATTERY"} See these little guys? {b v=25; !bubbles} They are lithium ions.
{-n} When you charge, they move {+arrow c.low color=teal rot=0} from the left side to the right side. {-arrow} And they sit down.

== dark cut=whip
@ seats#s c.mid v=0
Now {+label#n c.top text="THINK OF A CINEMA"} think of an empty cinema. {s v=35; !count gain=0.4} The first people walk in and sit anywhere. {s v=62} Super easy. Super fast.
But when {s v=84} it is almost full, {+label#n c.top text="EXCUSE ME. SORRY."} every new person has to {s shake; !squeak} climb over everyone else, {s v=90} looking for the last {s -shake} free seat.

== blueprint cut=tear
@ battery#b c.mid v=80
Your battery has the {b rate=1.3 v=88} same problem. {+label#n c.top text="80% FULL"} The ions arrive, but the {!boing gain=0.5} free seats are hard to find. So what happens if you {b rate=2; !zap; cam shake} push them in faster?

== blueprint cut=cut
@ battery#b c.mid rate=1.6 v=88
{b plating; !boom gain=0.6} They {+label#n c.top text="LITHIUM PLATING"} give up. They stick to the surface, and turn into {cam on=b zoom=1.3; !zap} solid metal. {cam reset; +icon:warning#w r.air s=1.2} Metal that can grow like little spikes.
{b shake} If a spike {+fire on=b w=500; !fire} reaches the other side, you get a short circuit. {-fire} That is {!buzz} very bad.

== paper cut=slide
@ chargecurve#c c.mid
So the charger {!ding} follows a rule. {+label#n c.top text="FULL SPEED..."} First, full speed. Then the battery reaches its {+label#n c.top text="4.2 VOLTS"} voltage limit, about four point two volts.
And the charger {+label#n c.top text="...THEN BE NICE"} slows down. More, and more, and more.

== room cut=whip style=living
@ engineer#e l face=proud pose=present
It is like {!pop} pouring a beer. {+icon:beer-mug#b r.low s=2; e pose=pointup} Fast at first. Slow at the {b pulse} top. {!hush gain=0.5} Or you get {b hop; !splash} foam everywhere.

== tech cut=slide
@ phonebat#a l.low dy=-90 v=100; phonebat#b r.low dy=-90 v=80
And there is a {!ding} bonus. {+label#n c.top text="WHICH ONE LIVES LONGER?"} Sitting at one hundred percent all night {a hot; +steam on=a} stresses the battery. {a shake} That is why many phones now {b pulse; +check on=b} have a button that stops at {"80%" c.top} eighty.

== room cut=iris night style=bedroom
@ phonebat#p r.low charge dy=-90 v=80; you#y l face=happy pose=wave
So your phone is {!hush gain=0.5} not slow. {+hearts on=p; y face=smug} It is just waiting for {p dur=0.3 v=81; !ding; +label#n c.top text="EXCUSE ME. SORRY."} everyone to find a seat.
