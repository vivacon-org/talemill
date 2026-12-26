# The physics engine: videos without a writer

`crates/sim` works out what happens when something falls, flies, bounces, topples or breaks.
The same numbers move the drawing, trigger the sounds and stand in the story. No AI writes a
word, and no number is made up.

```
"Drop a piano from the Eiffel Tower on Mars"
   -> understand   a thing, a place, a world, what happens     idea.rs
   -> run          the experiment: tracks, events, numbers     flight.rs touch.rs swing.rs
   -> tell         a book of sentences with gaps for numbers   story.rs, packs/experiments
   -> outline      scenes with "[sim fall what=piano ...]"     staged like every other story
```

In code it is one function: `studio_sim::tell(idea, seed, &used)`. It gives a finished outline,
or a `Refusal` with one plain sentence why not and three ideas that work. "used" are the
narrations of the other videos of the channel, so that nothing is said twice. The kind is
`packs/kinds/experiment.toml` ("What if").

## The experiments

| In a script | Shows | Arguments |
|---|---|---|
| `sim fall what=piano from=eiffel on=mars` | a fall with real air; `what=cat|piano` or `on=earth|moon` side by side | what, from (a place or metres), on, air=0 |
| `sim dominoes` | dominoes, each larger than the last | n, grow, first (metres), on |
| `sim throw what=baseball on=moon` | the longest throw | what, on, speed (m/s), angle, air=0 |
| `sim orbit on=deimos` | three throws around a small moon | on |
| `sim bounce what=superball` | a ball until it lies still | what, on, from, air=0 |
| `sim galton` | balls through pegs make a bell | rows, balls, seed |
| `sim chaos` | double pendulums that start almost alike | n, gap (degrees), angle, time |
| `sim wave` | a row of pendulums that finds itself again | n, lap (seconds), swings, on |
| `sim race` | straight, deep and mixed track | wide, high, tracks, same |
| `sim stack` | books over the edge of a table | n, more |
| `sim cradle` | Newton's cradle | n, up, heavy, time |
| `sim lift from=empire jump=3.1` | a jump in a falling elevator | from, on, jump (m/s), cut |
| `sim tunnel` | a fall through a planet | on, to=paris-tokyo |
| `sim swing` | pushes in and out of the rhythm | long, push, pushes, wrong, on |
| `sim pi digits=3` | two blocks that count pi | digits (1 to 4) |
| `sim tower` | a small ball on a large one | from, balls, ideal |

Things, places and worlds are the `id`s in `packs/experiments/things.toml`, `places.toml` and
`worlds.toml`.

**The clock.** Real times do not fit into a video, so every scene bends time, and the picture
says so: "slow motion x8", "sped up x20".

| Argument | Means |
|---|---|
| `hit=5` | the decisive moment comes 5 seconds after the scene begins. `{cam moment}` in the text does the same, and keeps it at its word when the words change |
| `slow=8` | slow motion around that moment |
| `rate=20` | how fast it runs before |
| `rest=3` | how long the scene goes on after the moment |
| `skip=30` | begins at second 30 of the experiment |
| `until=12` | stops there |
| `beats="..."` | the sounds: seconds from the moment, name, how loud. Code writes them |

## How it is worked out

- Bodies that touch each other (dominoes, pegs, blocks) use rapier2d with
  `enhanced-determinism`. Everything else has its own small integrator, because there the
  exact path matters more than collisions.
- Fixed steps, seeded random numbers, no clock of the computer: the same experiment always
  gives the same result, bit by bit, also when many threads ask at once.
- Air: drag grows with the square of the speed, and the air gets thinner with the height.
  Gravity gets weaker with the height only where that matters (orbit, tunnel).
- `crates/art/src/lab.rs` draws it in the look of every style. A picture depends only on the
  storyboard and the time. It tells the review where its writing stands, so that a label that
  lies on another one is found.

## Numbers and where they come from

Every entry in `packs/experiments/*.toml` names its Wikipedia article in `source`; the
articles that a story used are named in the description of the video. For things, `how` says
which article gave which number, and what is only an **estimate**: the width of the piano, the
car and the animals; mass and size of the hammer, the feather and the rubber ball. A floor of
a house counts as 3 metres (article *Storey*).

What the voice says is rounded, and sums are done with the rounded numbers: 193 - 7 is 186 in
the picture and in the sentence. In a book, write a difference as `{speed-jump}` and never as a
number of its own.

## Writing a book

`packs/experiments/story-<experiment>.toml` holds sentences, `story-lines.toml` what all share.

```toml
normal = { on = "earth" }                      # what is meant when nobody says it
plan = ["ask guess run why twist close"]       # orders of the parts, one is picked
hook = "domino dominoes"                       # one of these, or a number, is in sentence one
title = ["{a} at {speed}", "(on!=earth) What {a} does {on}"]

[[part]]
kind = "run"
when = "air & #time > 6"                       # only then
runs = { m = "fall what={what} on=moon" }      # one more experiment: {m:speed}
text = """
[sim {main} slow=8]
First way to say it. / Second way. / Third way.
^It lands after {time}, at {speed}.
? {joke}
(alive) That is {speed|like}.
"""
```

`/` separates ways to say one sentence, `^` is the decisive moment, `?` may be left out, `(...)`
is a condition, `@again` takes a line from `story-lines.toml`. A digit in a sentence is refused:
numbers come from the experiment. Many versions are put together and the best one is kept: 70
to 93 seconds, short sentences, nothing that was said before.

A new thing, place or world is a few lines in its file. A new experiment is a function
`fn(&Args) -> Run` in `crates/sim`, a line in `EXPERIMENTS`, a drawing in `lab.rs`, a book, and a
line in `TOPICS` and `KNOWN` of `idea.rs`.

To try it: `cargo run -p studio-sim --example tell -- "drop a cat from the Burj Khalifa" 5`
prints a story, `--example numbers` all results, `--example speed` how long every idea takes.

## What is tested

- `tests/laws.rs`: every experiment against its formula, most within 1%, and the same bits
  twice and from many threads.
- `tests/stories.rs`: every idea of the kind makes a whole story without errors; every number
  that is said or shown comes from the experiment or the data; ten videos share no sentence
  of more than five words; ten falls neither; what is not understood is said.
- `tests/pictures.rs`: no label lies on another one, in tall and wide.
- `studio test experiment`: golden pictures of all experiments and of one whole story.

## What it does not know

- How much larger a domino can be than the one that pushes it is worked out here (blocks of
  one shape, some friction), not taken from an article.
- The tunnel has no air and goes through even rock. The real Earth is denser inside.
- Things do not break, bend or turn in the air. A piano is a disc of the same drag.
- On Jupiter and Venus there is no ground, or no tower. The story says so; the drawing builds one.
