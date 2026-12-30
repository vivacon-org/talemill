# The painted styles

**Anime film**, **TV anime** and **American comic** are not drawn by the studio. A picture model on this computer
paints every picture, and a third engine, `crates/paint`, films them: each style with its own camera,
its own cuts and its own effects. A style chooses it with `engine = "paint"`; the others are as before.

```sh
./run.sh setup --painter          # once, 5.4 GB; or Settings, Plug-ins, Painter
./run.sh setup --moves            # only for TV anime: 21.7 GB more; or the second button there
```

The painter needs a Mac with an Apple chip. On another computer everything else works; a video in such a
style then says what is missing before any work is done.

## From words to pictures

1. **Shots.** `domain/src/shots.rs` cuts the story where a sentence begins, every 2 to 5 seconds. No AI.
2. **What they show.** The writer describes all pictures with one question for 30 of them
   (`app/src/imagine.rs`). Without a writer the rules describe them from what stands on the stage.
   The words are in the script, so they can be read and changed: `{cam see="..." shot=close}`.
   Before that it says **when and where** the story happens and how its people look there, because the painter has
   not read the story: without it "you" wear a hoodie in ancient Egypt. This is in the script too: `world:` in
   the header, `looks="..."` in the `cast:` lines, and `world="..."` at a single picture that shows another place.
   On the page *Pictures* they are the fields *When and where the story happens* and *How the baker looks*. A
   story of today has none of them. A film from before gets them with *Let the writer describe all again*; then
   all of its pictures are painted anew.
3. **People.** Everybody gets a portrait first. The painter sees it with every picture in which they
   are, so they keep their face and their clothes. People are called by what they are ("the rower"),
   never by their name: a model may know a famous name and paint somebody real.
4. **Painting.** `domain/src/painting.rs` makes the orders, `app/src/paint.rs` paints what is missing. The
   name of a picture is made from everything that was ordered. So nothing is painted twice, and what
   changed is painted again. Pictures that no film needs any more are thrown away at the end.
5. **Larger, and in layers.** Every picture becomes four times larger with clean lines. A second model
   finds the figure in it. The engine moves the figure and the background apart, as on the glass plates
   of an old cartoon, and fills the hole behind it. For close-ups in the anime style the face alone is
   painted once more with closed eyes (`eyes.rs`).

## One picture for both formats

A video has one format, so normally every picture has the shape of the film. When a film is made tall
**and** wide (`build --tall --wide`), every picture of the anime style is painted once, as a square with
the people in the middle. The tall film sees its middle, the wide one a band across it. The camera
(`beat` in `crates/paint/src/anime.rs`) looks for the heads: it starts above the hat, it never cuts a
group in half in the wide film, and in the tall one it goes from one person to the other when they do not
fit side by side. What is painted already is used first, whatever its shape is, so the films of an older
version need nothing new.

The preview works at once: what is not painted yet is drawn by the flat engine, with the small sign
*not painted yet*.

## How they move

| | Anime film | TV anime | American comic |
|---|---|---|---|
| Picture | fills the screen | fills the screen | a panel on a page of three to five |
| People | one picture, in front of its background | in the strongest shots up to 17 drawings, eight a second; in the others one picture that bends | one picture |
| Camera | slides, comes nearer, never stands still; a long shot is cut to the face | looks on where people move; else nearer, back or still, never the same three times in a row | travels from panel to panel, then looks at the whole page |
| Between scenes | whip pan | whip pan | the page is pulled away, the next one lies under it |
| Shock | flash, focus lines, shaking | the same, and in a shot without drawings a crouch before it and half a second of stillness after it | the figure steps out of its panel |
| Loud sounds | shaking | shaking | words in the picture: BOOM, SPLASH |
| Running | the world flies past in streaks | drawn, with lines of wind | the figure steps out of its panel |

Signs, years and numbers never lie on a face: `aside` in `crates/paint/src/lib.rs` moves them.

## TV anime: people who really move

`moves = 8` in `packs/styles/painted-tv.toml` says in how many shots of a film people move: those with action
first (a word like "leaps" or "throws" in the picture's words, a shock, a run), then the others, spread over
the film. More of them is only a question of time. For each one `plugins/painter-sdcpp/src/moves.rs` does this:

1. **A rough clip.** AniSora, a video model for Japanese animation, moves the finished picture: two seconds,
   256 x 448 points. It is smudged, and it only has to know where everything goes.
2. **Which moments need a drawing.** Every second frame could be one. What hardly differs from the drawing
   before is left out, and a beginning where the person does not move yet is cut.
3. **Every moment is drawn anew** by the painter, with clean lines. It begins with the rough frame under a lot
   of noise: enough that the smudges go, so little that the face keeps its expression. A small face gets the
   portrait of its person as well; a large one does not, because the calm look of the portrait would win.
   The painter is told what the picture shows, or dough would become a bowl on the way, and how the people look,
   or their skin would become lighter with every drawing; it is never told of a
   state like "closed eyes", or they would be closed in every drawing.
4. **The background stands still.** Large areas get their colours back from the clip. Where the clip does not
   move, the drawing before stays, point for point. Somebody who moves is always one whole drawing.
5. **Larger**, as every picture, so that the film is sharp in Full HD.

The drawings lie beside their picture: `<picture>-calm-00.jpg` and so on, and `<picture>-calm.txt` says which
one is seen when. While they are missing, the shot is filmed as one picture that bends
(`crates/paint/src/acting.rs`): it blinks, the head turns a little, hair and clothes arrive last.

One movement takes about 10 minutes on a cool MacBook Air with M5 and up to 19 on a hot one, so a film with
eight of them needs two hours or more. Start it in the evening. It can be stopped at any time: movements that
are finished stay.

Look at the pictures **before** people move in them. What is wrong in the picture (a second hammer) is wrong in
all of its drawings, and "Draw again" makes only the picture new. *Pictures* has two buttons for it: first
**Paint**, then **Let them move now**.

Write what somebody **does** into the words of a picture. "The rower stands on the shore" has nothing to
move; "the rower pulls the soldier into the boat" has.

## The painter makes mistakes

A hand too many, an oar that ends in the air, a coat of another colour. No program finds this
surely, so look at the pictures before the film is published: *Pictures*, *The painted pictures*. Every one has its words, its size and a
button **Draw again**. It helps to write shorter words, with one or two people who do one thing. A large
thing right behind a person, "in front of a lighthouse", is easily taken for a part of the person; write
"far behind him a small lighthouse".

Words, numbers, maps, charts, chats and real pictures are never painted. The painter cannot write and knows
no numbers, so the other engines draw them, as in every style.

## Time

Measured on a Mac with M5, with nothing else running:

| | |
|---|---|
| Portrait of a person, once for each video | 15 to 20 s |
| A picture with somebody near | 50 s |
| A picture without people | 30 s |
| Somebody far away; two people | 65 s; 100 s |
| Closed eyes | 20 s |
| Anime film of 40 s, **both** formats: 12 shots, 18 pictures | about 15 min |
| The same as a comic, both formats: 15 pictures | 13 min |
| One movement of TV anime: a clip of 2 s, 11 to 17 drawings | 10 to 19 min |
| Filming, when everything is painted | 20 s |

The first version needed 30 minutes for one format of this film, and other pictures for the second one: about
an hour for both. What made it four times faster:

- one picture for both formats instead of two;
- fewer points (640 x 640; 704 x 704 when faces are far away and small), then made larger. Every portrait
  that the painter looks at costs time too, so it sees them small;
- three steps instead of four. Only portraits get four, because every other picture is painted after them;
- closed eyes: only the face, and not the whole picture again.

**Heat** is the strongest brake. A MacBook Air has no fan: when it is hot, the same picture takes almost
twice as long. Put it on something hard and cool, and close other programs.

A painting can be stopped at any time; it goes on where it was. The page *Pictures* paints single ones, so
a change costs a minute.

While it paints, the painter needs about 5 GB of memory; it gives them back after every picture. The
studio makes room for it first: the voice, the drawings and a writer on this computer leave the memory
before the first picture (Ollama alone would keep its model for five more minutes, 8 to 9 GB).

## What it is made of

| Part | What | Licence |
|---|---|---|
| Program | stable-diffusion.cpp, C++, runs for one picture and ends | MIT |
| Picture model | FLUX.2 klein **4B**, 3 or 4 steps | Apache 2.0 |
| Reads the words | Qwen3 4B | Apache 2.0 |
| Larger pictures | Real-ESRGAN, the model for anime | BSD 3-Clause |
| Finds the figure | anime-seg (ISNet) | Apache 2.0 |
| Moves people | AniSora V3.2 by bilibili, made from Wan 2.2 | Apache 2.0 |
| Reads the words for it | UMT5-XXL | Apache 2.0 |
| Its small eyes | taew2.1 | MIT |

All of them may be used to earn money. The larger models of the same family, FLUX.2 klein 9B for
example, may **not**: do not exchange them without reading their licence. The upload text says that an AI
model painted the pictures. YouTube wants a mark for pictures that look real; these are drawings.

## Another painted style

Copy `packs/styles/painted-anime.toml`, or `painted-tv.toml` if people shall move. `brush` are the words with which every order begins; name a kind of
art and its tools, not a living artist. `staging` is the director: `anime` or `comic`. A new director is a file
in `crates/paint/src`. Then paint its card: `./target/release/studio paint --styles`.

Another painter, for example a service with a key, is a plug-in with the trait `Painter` (`ports.rs`).