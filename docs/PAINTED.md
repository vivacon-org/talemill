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
   of an old cartoon, and fills the hole behind it. For close-ups in the anime style there is a second
   picture with closed eyes; only the eyes are taken from it.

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
| Portrait of a person, once for each video | 10 to 20 s |
| One picture, or the same one with closed eyes | 1.5 to 2 min |
| Anime film of 40 s, one format: 12 shots, 19 pictures | about 30 min |
| The same as a comic, for **both** formats: 15 pictures | about 20 min |
| Filming, when everything is painted | 20 s |

The anime film needs other pictures for the wide format, so both formats take twice as long. A comic
page has the same panels in both. A painting can be stopped at any time; it goes on where it was. The
page *Pictures* paints single ones, so a change costs two minutes and not thirty.

While it paints, the painter needs about 5 GB of memory; it gives them back after every picture.

## What it is made of

| Part | What | Licence |
|---|---|---|
| Program | stable-diffusion.cpp, C++, runs for one picture and ends | MIT |
| Picture model | FLUX.2 klein **4B**, 4 steps | Apache 2.0 |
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
