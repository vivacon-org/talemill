# Architecture

```
 crates/ui  (browser, WebAssembly)
     │  crates/api: the types both sides use
     ▼
 crates/web  (server) ◀── crates/cli   reads studio.toml, picks plug-ins
     │                        │
     ▼                        ▼
 crates/app ◀──────────── plugins/*, crates/art, art3d, paint, crates/sim, crates/audio
     │        use cases: ideas, write, stage, plan, sound, render, check, subtitles, bench
     ▼
 crates/domain   the language, the compiler, the rules, the ports
```

`domain` knows nobody: no files, no network, no graphics. It is also compiled for
the browser, so the editor changes a script with the same code that reads it.
`app` knows only the traits in `domain/src/ports.rs`. Only `cli/src/plugins.rs`,
`hub.rs` and `catalog.rs` know which plug-ins exist.

| Crate | Job |
|---|---|
| `domain` | `plan` keeps what the user decided before the writing; `kind`, `play`, `length` say how a video is staged; `sky`, `physics` hold the numbers of the moving drawings; `earning` knows the rules for payment; `script` reads and prints `.vs`; `edit` changes it; `stage` is the auto-director; `catalog` has friendly names for everything; `style`, `channel`; `compile` turns script + word times into the storyboard; `director` adds camera moves; `review` scores a result; `craft` finds what is not well told; `subtitle` knows the languages, times and checks translations |
| `app` | the use cases, one file for each ([below](#one-file-one-job)); `slot` holds a plug-in that can be exchanged while the studio runs; `clock` measures every call of a writer; `bench` compares writers |
| `art` | `theatre` draws a frame; `look` turns a style into pens and colours; `person`, `animals`, `widgets`, `backgrounds`, `world` and `motion` (moving drawings); `cache` and `raster` make it fast |
| `art3d` | the second drawing engine, for styles with `engine = "3d"`: rooms and people from simple shapes, light and shadow on the graphics chip, as round toys or as a drawn film; writing still comes from `art` ([3D](3D.md)) |
| `paint` | the third engine, for styles with `engine = "paint"`: it films pictures that a painter made, as an anime or as pages of a comic; writing still comes from `art` ([painted](PAINTED.md)) |
| `onnx` | the one environment that ONNX Runtime allows in a program, for all plug-ins with such a model |
| `sim` | the physics: 16 experiments, the data of worlds, places and things with their sources, and the stories told about them ([physics](PHYSICS.md)) |
| `basics` | small things that need no library: WAV, ZIP, SHA-256, base64 |
| `net` | the way to the internet for everything that asks a website: IPv4 first, and the one place that chooses who encrypts |
| `audio` | makes all sound effects, cleans the voice, ducks the music, hits -14 LUFS |
| `api` | what browser and server tell each other |
| `web` | axum server: `guard` (who may ask), `history` (who did what), `trail` (what was asked, for the log), `quiet` (sends the helpers to rest), `routes`, `jobs/` (two hands: one writes, one draws, so a new idea does not wait for a long video; `queue`, `desk` = what the page sees, `order` and `chapters` = writing, `make` = drawing), `shelf` (worked-out storyboards), `pictures` |
| `cli` | `args` (what can be typed), `commands/` (one function each), `settings` (studio.toml), `plugins` (builds the studio), `hub` (exchanges plug-ins while it runs), `catalog` (describes and tests them), `logbook` (the log) |
| `ui` | Leptos pages; own workspace, because it is built for WebAssembly by `trunk`. Every file has a number in its name that comes from what is in it, so the browser may keep it for good (`lasting` in `web/routes.rs`); beside it lies a small copy, `.gz`, for phones and servers |
| `plugins/*` | the ports: `Voice`, `Listener`, `Writer`, `FactSource`, `PictureSource`, `Library` and `Ledger` (the [database](DATABASE.md): channels, topics, scripts and choices; jobs, posts and numbers), both in `ledger-sqlite`, which `ledger-d1` extends for a [database at Cloudflare](DATABASE.md#how-it-works); `Files` ([films and pictures](FILES.md)) in `files-folder`; `Painter` ([painted pictures](PAINTED.md)) in `painter-sdcpp`; FFmpeg does three small ones: `Encoder` (films), `ImageFiles` (pictures), `Meter` (measures a film). Music has two: `SoundMixer` and `SoundLibrary` |
| `vendor/` | not ours: `sea-g2p` (Vietnamese to sounds), with its long lists of words written so that the compiler gets through them in 3 seconds instead of 20; its `Cargo.toml` says what is different |
| `testkit` | stand-ins for all plug-ins and the checks behind `studio test` ([testing](TESTING.md)) |

Two plug-ins wrap others: `source-review` adds the essays of The Public Domain Review to
Wikipedia, and `standin` in `cli` asks a second writer when the first one fails. A source can
also have `wonders`: strange true things that people collected, from which ideas are made.

## One file, one job

`Studio` in `app/src/lib.rs` is only the front door: it holds the ports and hands each
question to the part that answers it. A part gets the two or three ports it needs, not the
whole studio, so it can be read, tested and exchanged alone:

| Part | Job | Ports |
|---|---|---|
| `research`, `ideas` | idea to articles; topics | writer, facts |
| `deep` | for a long video: the articles around the story too (people, places, how things worked, old newspapers). The writer names them and the paragraphs that matter, by number; code reads them and drops what does not belong to the story | writer, facts |
| `long` | the plan of ten minutes, one question and about 8 parts, and the parts to one script; or several stories to one script | writer |
| `draft`, `faults`, `claims`, `editor` | articles to a true, well told story | writer |
| `pitch` | titles and thumbnails with survival and urgency; only asked when the first one has none | writer |
| `retell` | a finished script in another language; what is asked and what is wrong with an answer is pure code in `domain/retell.rs` | translator or writer, voice |
| `teaser` | the Short that brings people to a long video: a chapter up to the cliffhanger, which has five kinds (`domain/teaser.rs`) | writer, or none |
| `learn` | the words of a video that worked: why people stay, step by step, and other stories with the same pull. No name, place or sentence of it comes back: `domain/lesson.rs` checks that with code | writer, facts |
| `hints`, `staging`, `polish` | story to a script that moves | writer; none |
| `album` | "My pictures": from the user's pictures to a script; the question, the reading of the answer and the script are pure code in `domain/album.rs` | writer that can `look`, images; none when every picture has its words |
| `viewer` | is it boring? The story as somebody hears it for the first time | writer |
| `narrator`, `rehearsal` | words to voice; the same while the story is written | voice |
| `imagine`, `paint` | what the pictures of a painted film show; painting those that are missing | writer; painter, files |
| `film` | storyboard to frames to a file | artist, encoder |
| `publisher` | thumbnail, captions, upload text | artist, images, mixer, files |
| `inspector` | measures and judges a finished film | artist, meter, listener |
| `production` | all files of a video; what can run side by side does | the parts above |
| `posts` | where a video was posted, what it was like then, its numbers | ledger |
| `channels`, `topics`, `notes` | what the team shares: channels and scripts, topics with their spirit, what was found out about a video | library |
| `archive`, `trash` | putting away, bringing back, deleting for good | library, ledger, files |
| `store` | files of this computer: the cache, and the rooms in which films are made. What shall stay goes to `Files` | none |
| `folders` | the database from and to text files ([example/](../example/README.md)) | library |

Who follows the work implements a small trait: `Audience` hears how a story grows, `Watch`
how far the films are. The page, the terminal and the tests each bring their own.

## How the editor works

The `.vs` text is the only truth. The page holds the parsed script, changes it, and
sends it to the server, which saves it, records only the changed sentences, and
answers with a new storyboard and a key. Pictures and sound are asked for by that key,
so an old answer can never show up in a new version. While it plays, the page fetches
frames in small groups ahead of the sound.

## Idea to script

0. If the user plans: code picks the strongest sentences of the articles, the user ticks,
   adds, chooses the first sentence and the order. The writer must follow; the chosen
   first sentence is put in by code, not by trust. A long video tells one story: it is studied
   (`deep.rs`), planned as a whole, and written part by part; every part gets the plan and the words
   before it. Only for several stories the writer proposes them with a reason and the user chooses;
   without a plan it searches, up to three rounds, until they are long enough. The reason must
   be in the article.
1. The writer turns the idea into short searches; Wikipedia answers; the writer picks the
   articles; code checks that they really speak about the idea. Nothing found: stop, or invent
   the story, as the user chose for this video (`domain/truth.rs`).
2. The writer writes; code checks length, form, and every number and name against the
   articles (`faults.rs`). What code can correct it corrects. Otherwise the writer gets only
   the sentences that are wrong; the whole text again only when that does not help.
3. A second reading (`claims.rs`) compares every sentence with the articles. Sentences
   that say more than the articles are written again, only those, and checked again. What
   is still open is shown to the user on the *Story* page. A chapter of a long video whose
   first text was more than a third invented is thrown away: the article does not tell it.
   A sentence that is nearly word for word in an article is never blamed. A joke or an
   opinion without a name or a number may stay (three at most); the *Story* page names it.
4. Then somebody reads the whole once more (`editor.rs`), because sentences that were
   corrected one by one do not make a story. Code looks for what it can see for sure
   (`domain/craft.rs`): the same thing said twice, three sentences that begin alike, worn-out
   phrases, difficult words, a first sentence about somebody nobody knows yet, a lesson at
   the end. **Only if it finds something the writer is asked, once.** It then also proposes
   three other first sentences and chooses, and it writes a new last joke if the check took
   the old one away. Every new sentence except that joke is compared with the articles; one
   that fails is not taken. The *Story* page names the joke, so that you decide.
5. The writer proposes who acts, how, and what appears in each sentence. Code uses only
   what exists; the rules in `stage.rs` decide the rest. Without a writer the rules do it all.
6. The plan is measured before anything is drawn (`polish.rs`), and code corrects what it
   can: a quiet start, a long still moment, words over a face, a pace that is too slow.
7. Somebody who knows nothing about the topic hears the finished story (`viewer.rs`) and gives
   every sentence 0 to 3 points. Rows of sentences without points are shown under *Story* and
   in the quality check. Nothing is changed by itself. How far this viewer can be trusted:
   [writers](WRITERS.md#is-it-boring).

**An invented story** skips 1 and 3, and in 2 and 4 only the length, the form and the language are
checked: its names and numbers are no mistakes. It is told by the same way with other rules
(`packs/tales`), and `own: fiction` in its header puts "This story is invented" into the
description. In a long video that may be invented, only the chapters without an article are.

The kind *What if* skips 1 to 5: the port `Teller` (`crates/sim`) works out what happens and
tells it. The same idea gives the same numbers; another video about it gets other sentences.
What it has no numbers for it refuses at once, with ideas that work.

**Not every video the same.** Before the writer begins, `memory.rs` looks at the last videos of
the channel and `variety.rs` (`domain`) makes a recipe from what was used least: way of telling,
beginning, ending, camera, look, music. The recipe is a part of the question and lines in the
header of the script, so it can be read and changed. What keeps people in a story (`domain/tension.rs`)
takes turns in the same way. No AI is asked for it. The beginning that
belongs to a kind (`Kind::opens`: "You wake up") stays: the hook, the editor and the check know it.

**Nobody without clothes.** Old articles tell such things, also about children. `earning::bare` finds
the sentence, the writer is asked for another one, and what is left goes (`wording::dressed`). The same
check stands before the painter.

## Correcting in rounds

The story, the facts and the plan are corrected by the same loop (`domain/improve.rs`). It
keeps the best version it has seen, not the last one, and it always ends, for one of these
reasons, which the user can read under *Finish*, "What the studio corrected by itself":

| It stops because | Story | Facts | Plan |
|---|---|---|---|
| it is good enough | nothing left but small things | nothing open | 100 points |
| the same version came back | yes | yes | yes: no idea helped |
| it does not get better | after 2 rounds | after 1 | after 1 |
| the rounds are used up | 3 | 3 | 16 |
| the time is used up | 8 minutes | 5 minutes | 40 seconds |

- **What the writer hears.** The mistakes of its last nine first drafts are counted
  (`lessons.rs`, in `.cache/lessons`). The three most frequent ones are told to it before the
  next draft. A mistake that it does not make any more disappears from the list.
- **What a correction of the plan must prove** (`repair.rs` proposes, `polish.rs` judges): the
  score rises, no single check gets worse, nothing is pushed out of the picture, and where it
  says that something moves the picture really looks different. Without the last two the score
  rises and the video gets worse: a close-up of one person hid the cat the story was about.
- Only new videos are corrected. What you changed yourself stays; `studio improve` does it
  when you ask.

## A video in another language

Everything that knows what a sentence is about (articles, checks, staging) knows English. So a story is
written and staged in English, saved, and then told again; when that fails, the order goes on there the
next time.

1. `domain/retell.rs` `open` lists every text that somebody hears or reads and that is not in the language
   yet. In a spoken line a mark like `{1}` stands where something happens in the picture.
2. `app/retell.rs` asks for 24 texts at a time, with the whole story, the names and the last answers before
   them. `wrong` finds what is missing, too long, not in the language, or has lost a number or a mark;
   only that is asked for again. A sentence that stays silent stops the work.
3. `put` writes the answers into the script. A lost mark goes to the word that is as far into the sentence.
4. The narrator gives a character whose voice does not speak the language one that does.

The user's own words in another language go the other way: into English for the staging, and then they are
put back as they were. One more language needs a voice, a line in `album::TONGUES` and its rule in `Tongue::has`.

## Subtitles in other languages

1. `subtitle::spoken` cuts the storyboard into sentences with their times.
2. `app/subtitles.rs` asks the translator (a `Writer`) only for lines that are new or
   changed, 16 at a time, each with the number of letters that can be read in its time.
3. `subtitle::mistakes` checks each line without knowing the language. Wrong lines are
   asked for once more with the reason; what is still wrong is shown to the user.
4. `subtitle::subtitles` divides a line into pieces of at most two rows and shares the time
   by length. `in_language` does the same for the captions in the picture.

A translation finds its English sentence by the text, not by a number, so moving
sentences loses nothing. One more language is one line in `LANGUAGES`.

## Where the time goes

Work that waits for somebody else goes on beside the work of this computer:

- the voice is recorded while the story is still being written (`rehearsal.rs`): every scene
  that is complete is spoken at once, and only sentences that change later are spoken again;
- the thumbnails are drawn while the sound is mixed;
- the finished sound is checked, and the first film measured, while the films are drawn;
- the subtitles are translated while the video is drawn.

The video chip of the computer compresses the films, if it has one (`codec` in
`studio.toml`); the processor stays free for drawing. Without a chip x264 does it.

All questions about one story begin with the same facts, so a model on this computer need
not read them every time. (The MLX engine of Ollama 0.40 reads them twice before it
remembers them; llama.cpp once.)

Every job shows the seconds of each step. The calls of the writer (how long until the first
letter, how fast it reads and writes) are saved as the note `writer` of the video.
`studio profile` measures the drawing side, `studio bench` the writers.

## Who may open the studio

Without a password it listens only to this computer and only under its own name (against
DNS rebinding). Changes need a header that other web pages cannot send. With
`--listen` for other computers, `STUDIO_PASSWORD` is required. Jobs go on after a restart
([database](DATABASE.md)).

## Memory

A voice, a writer on this computer and the kept drawings make the studio quick, and they are large: together
up to 13 GB. What does not fit into the memory goes to the disk and back, which is slow and wears an SSD out. So
`Voice`, `Writer`, `Painter` and `Artist` have `rest()`: give back what comes again by itself with the next question.
`app/src/rest.rs` calls it when nobody needed the studio for three minutes (`web/src/quiet.rs`), before the
painter begins, and for the painter before the film is drawn. A plug-in that keeps a model between two questions
needs a `rest()`; a new cache in a drawing engine belongs into its `Artist::rest`. Measured on 2026-12-27: 4.4 GB while
nobody used it before, 0.2 GB now; the first sentence after a rest takes a second or two.

A Mac compiles an ONNX model for its chip before it runs. Without a folder for the result it does so at every
load, and writes 1 GB for the voice and 3 GB for the cut-out model each time; on 25 December that was at least 134 GB
in 16 hours. So `studio-onnx` keeps it in `compiled` beside the model (0.7 GB for both). Always open a model with
`studio_onnx::session`, never with `ort` directly.

## The log

Everything uses the crate `log`: `log::info!` for what happens, `log::warn!` for what went wrong while the
work goes on, `log::error!` for a job that failed. `logbook` in `cli` writes it to `data/logs` and, while the
studio is open, to the terminal. From libraries only errors are kept. Rules:

- An answer that cannot be used goes through `wording::unusable`, which writes all of it down.
- Never log what the page sent, only the address: it can be a key. `writer-server` hides its key in errors.
- A job has its number in every line (`job 13: ...`), so `grep "job 13"` tells its whole story.

A job that failed can be done again. An order remembers its finished parts and their plan (`Order.ready`, written by
`Jobs::ready`), and a long video never fails because of the sentences between them: a bad answer is asked
for once more, and then the studio writes simple ones (`long.rs`, `framed` and `simple_frame`).

## The storyboard

The storyboard is the technical input of the renderer: every entrance, move,
sound and word with its time. It is worked out from the script each time and not
kept. A frame depends only on the storyboard and the time, so frames are drawn on
all cores in any order, and the same input always gives the same video.

## Add a plug-in

1. `cargo new --lib plugins/voice-mine`, depend on `studio-domain`. A plug-in may also wrap
   another one: `source-wikisource` adds old books to whatever facts it is given.
2. Implement the trait from `ports.rs` (`Voice`, `Writer`, ...).
3. Add one line to the `match` in `crates/cli/src/plugins.rs` (or `hub.rs`, if it can be
   exchanged while the studio runs) and its settings to `settings.rs` and `studio.toml`.
   Describe it in `catalog.rs`, and it appears on the page *Plug-ins* with its settings, its
   test and its problems.

To remove one, set it to `"none"` (listener, writer, facts), or delete the folder
and its line.

## Add a style

Copy a file in `packs/styles/`, change the numbers, reload the page. Or press *Make my
own* in the studio. Every field is explained in `crates/domain/src/style.rs`.

`family` says how the picture is made, and the app lists styles by it: `anime` and
`documentary` have their own way of drawing people, places and light (`crates/art/src/anime`),
`3d` and `painted` are other engines, everything else shares the flat drawings.

## Add a way of telling

A file in `packs/kinds/`: what the writer must do, an example, topics, and `play`, one of
the ways of staging in `crates/domain/src/play.rs` (`story`, `versus`, `talk`, `chat`,
`quiz`, `photos`). Add its name to `WAYS` in `crates/app/src/kinds.rs`, which is the order on the
left side. Then *New channel* appears: every way has exactly one channel.

A file with the same name in `packs/tales/` lets this way tell invented stories too: other rules,
another example, other topics. Then the page offers *True or invented?* for it. A way that teaches
something should not have one.

## Add art without code

- **Prop:** a block `[name width height]` and SVG in `packs/core/core.props`.
  Outlines, sticker edge and shadow are added for you. `#ff00ff` becomes `color=`.
- **Character:** one line in `packs/core/cast.txt`.
- **A pack of your own:** a new folder in `packs/` with the same two files.

## Add music

Put an MP3 into `assets/music/` and an entry into `catalog.json`. Only add music that is
CC0 or your own; any other licence is added to the upload text as a credit.

## Speed

Things that do not change are drawn once and kept (`cache.rs`); people move in
steps of 15 per second like hand-made animation, while the camera and captions run
at 30. Sticker edges, shadows and paper grain are integer loops (`raster.rs`).
Changed sentences only are spoken again (`.cache/voice`).

## How the voice acts

`acting.rs` in `domain` gives every sentence a mood and the words with the weight. It uses rules
(words, faces, place, punctuation, what came before), so it costs no tokens; if a writer is there, its
answer to the question about the pictures brings moods too. Both stand in the script, where the user
can change them. A line that is marked already is never changed.

A voice gets them through `Voice::act`; one that cannot act just speaks. Kokoro has no moods, so
`voice-kokoro` cuts its model in two (`cut.rs` in `onnx`). The first half says how long, how high and
how loud every sound is, `acting.rs` in the plug-in changes these curves, and the second half
makes the voice from them. Unchanged curves give exactly the sound of the whole model.
`cargo run --release -p voice-kokoro --example moods` says one sentence in all moods, and
`hear` in `asr-whisper` writes down what can be understood.

`voice-vieneu` speaks Vietnamese (and English words in it); `voices.rs` in `cli` gives every sentence to the
plug-in that knows its voice. A voice that is not English has the code of its language in its tags. The model
writes 12.5 frames of codes a second, one after the other like a writer writes words (`engine.rs`), and a small
decoder makes sound of them. It does not know how long a sentence shall be, so the speed is changed afterwards
(`stretch.rs`), and where the words begin is worked out from the sound (`timing.rs`).

**Is it clear?** That model rolls dice: the same sentence is a little different with every "take". So a voice
can say `varies()`, and then `narrator.rs` lets the listener hear every new sentence; when more than one word in
twenty is not understood, `again()` says it once more, and the clearest take is kept. Sounds are compared, not
letters: `Voice::said` tells how a word sounds, because "giơ" and "dơ" are the same for everybody who only listens.
Measured on 2026-12-28 with 24 hard sentences (numbers, names, English words), misheard words:

| | at once | up to 3 takes |
|---|---|---|
| VieNeu, Trúc Ly | 2.0% | 1.0% |
| VieNeu, Thiện Minh | 3.0% | 1.4% |
| Supertonic 3, which spoke before | 1.4 and 2.3% | it always says the same |

The listener itself is wrong now and then, so a bad result means "listen yourself". The large Whisper (574 MB) hears a
sentence in 1 to 2 seconds on a Mac; the small one is five times faster and mishears every tenth word of clean
Vietnamese. `cargo run --release -p voice-vieneu --example clear` measures it again for any voice and text.

**More cores, or the graphics chip?** Measured on an M5 with 10 cores, 60 s of tall film:

| | |
|---|---|
| Drawing alone, all cores | 8.1 to 8.3 s |
| Drawing and saving, before / now | 14.3 to 15.0 s / 12.1 to 12.2 s |
| The video chip alone, the lower limit | about 7 s |
| Tall and wide at the same time instead of one after the other | not faster: the cores and the chip are busy already |

All cores draw and the video chip compresses; the 3D look is drawn on the graphics chip. Drawing
the flat looks there too could save at most 5 s a film. It would change every pixel of the looks,
and a small server has no such chip. The writer is where the time is.

## On a small ARM server (Oracle A1: 2 cores, 12 GB)

Everything here builds for `aarch64-linux`; build on the server or in an ARM
container. It has **not been run there yet**. Expect it to be several times slower
than a laptop, so render at night. Choose the quick listener there and no second takes, or set `listener = "none"` if memory is short. The voice
takes as many threads as there are cores, and x264 replaces the video chip by itself. `write` with a 12B model fits but is slow;
write on the laptop and let the server only build.
