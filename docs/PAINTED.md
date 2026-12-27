# The painted styles

**Anime film** and **American comic** are not drawn by the studio. A picture model on this computer
paints every picture, and a third engine, `crates/paint`, films them: each style with its own camera,
its own cuts and its own effects. A style chooses it with `engine = "paint"`; the others are as before.

```sh
./run.sh setup --painter          # once, 5.4 GB; or Settings, Plug-ins, Painter
```

The painter needs a Mac with an Apple chip. On another computer everything else works; a video in such a
style then says what is missing before any work is done.

## From words to pictures

1. **Shots.** `domain/src/shots.rs` cuts the story where a sentence begins, every 2 to 5 seconds. No AI.
2. **What they show.** The writer describes all pictures with one question for 30 of them
   (`app/src/imagine.rs`). Without a writer the rules describe them from what stands on the stage.
   The words are in the script, so they can be read and changed: `{cam see="..." shot=close}`.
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

| | Anime film | American comic |
|---|---|---|
| Picture | fills the screen | a panel on a page of three to five |
| Camera | slides, comes nearer, never stands still; a long shot is cut to the face | travels from panel to panel, then looks at the whole page |
| Between scenes | whip pan | the page is pulled away, the next one lies under it |
| Shock | flash, focus lines, shaking | the figure steps out of its panel |
| Loud sounds | shaking | words in the picture: BOOM, SPLASH |
| Running | the world flies past in streaks | the figure steps out of its panel |

Signs, years and numbers never lie on a face: `aside` in `crates/paint/src/lib.rs` moves them.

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

All of them may be used to earn money. The larger models of the same family, FLUX.2 klein 9B for
example, may **not**: do not exchange them without reading their licence. The upload text says that an AI
model painted the pictures. YouTube wants a mark for pictures that look real; these are drawings.

## Another painted style

Copy `packs/styles/painted-anime.toml`. `brush` are the words with which every order begins; name a kind of
art and its tools, not a living artist. `staging` is the director: `anime` or `comic`. A new director is a file
in `crates/paint/src`. Then paint its card: `./target/release/studio paint --styles`.

Another painter, for example a service with a key, is a plug-in with the trait `Painter` (`ports.rs`).
