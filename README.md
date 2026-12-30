# Talemill

Give it an idea, get a finished animated video for YouTube, TikTok and Reels.
Everything can run on this computer and cost nothing: the writer, the voice, the
drawing, the music, the captions, the thumbnails and the quality check. It works on a Mac and on Windows.
Written in Rust only, the web pages too.

```sh
./run.sh setup     # once: voice, models and music (about 8 GB)
./run.sh           # opens the studio in the browser: http://127.0.0.1:4100
```

On Windows it is `.\run setup` and `.\run`: the same words after `.\run` as after `./run.sh` everywhere below.
What has to be installed first is under [Set up](#set-up).

## From idea to video

1. **Choose a channel** on the left. There are eleven ways of telling a story, and each has
   one channel with its own videos, style, voice and way of talking.
2. **Type an idea**, or take one from *Topics that wait*. A topic has a **spirit**: how the
   video should feel. Choose how long it is and how it looks.
   Under **True or invented?** you decide whether it has to be true, and under **First ten
   seconds** whether it begins with a hook (see below).
3. Press **Make the video** and it does the rest, or **Write it, then let me
   look** to stop before drawing. *My own text* skips the writer, and
   *My pictures* makes the video of pictures that you have ([below](#a-video-from-my-pictures)).
   **Plan it with me** lets you decide before a word is written: tick the facts,
   choose the first sentence, put the steps in order. For a long video of several stories
   you choose them: tick the proposals, add your own, change the order.

**True or invented?** is chosen for every video:

| Choice | What happens |
|---|---|
| **Only true** | It looks everything up and checks every sentence. No source: it stops and tells you. This is how it begins |
| **True if I find it** | It looks first. If there is nothing, or nobody can be asked, it invents the story and goes on |
| **Invented** | Superpowers, aliens, an IQ of 500: nothing is looked up, all is made up. *Invent new ones* fills the list of topics |

An invented story has no sources, and its description says that it is invented. *Told story*,
*You are there* and *Countdown* have this choice. The others explain how something is, ask for a right
answer or show real pictures, so they stay true.

**First ten seconds** is chosen for every video too. *With a hook* (this is how it begins) puts the most
dangerous or the strangest moment first, then what is at stake, then a question that only the end
answers. *Calm beginning* starts where the story starts. The title and the thumbnail always look for
survival and urgency; *Finish*, *Title and thumbnail*, *Find catchier ones* proposes others.

**What keeps people in it** is chosen for every told story: the viewer knows something that the person in the
story does not know; one thing comes back three times and means something else each time; the hero really
loses once before the turn. *They take turns* (this is how it begins) gives every story what the last videos
did not have; you can also choose one, two or all three, or *Nothing extra*. A true story uses them only
where the facts allow it.

**One video, one format.** A long video is wide, for YouTube. All others are tall, for Shorts, TikTok
and Reels. Nothing is made twice; under *Finish* you can choose the other format for one video.

**A long video is one video about your idea.** Before a word is written the studio studies the story: the article
about it, those about its people, places and organisations, how things worked at that time, and old books and
newspapers. Then it plans the whole story around one question that only the end answers, writes it in about
8 parts, and every part knows what was told before. The parts are the chapters on YouTube, not videos of their
own. If too little is known for ten minutes, it says so and does not fill the time with something else.
*Several stories about one theme* is the other choice under *Length*, *Long*.

**Teasers.** A long video can have its own advertising: a Short of about 30 seconds that shows the
beginning of one chapter, stops right before the surprise and sends people to the full video. It is made
only if you switch it on, under *Length*, *Long*. There you also choose how the teaser stops: with a question, a twist, an unsaid word, half
of the truth, or danger that arrives. *The writer chooses* takes the one that fits, and not the one of the
last teasers. For a video that is there already: *Finish*, *Make a teaser*. In YouTube
Studio, choose the full video as the *Related video* of the Short: links in its description cannot be
tapped.

**Learn from a video.** Many people watched somebody's video to the end, and you would like to know why? Next
to *Topics that wait* there is *Learn from a video*: paste its words (on YouTube below the video: *more*,
*Show transcript*). The writer says why people stay and what they feel step by step, and proposes 3, 5 or 8
other stories that pull in the same way, with other people, places and events. Take one, or keep it for
later. The words are not kept, and no sentence of them comes back. True stories are looked up first.

You can change everything at every step, also while the video is being made:

| Step | What you can do |
|---|---|
| **1 Story** | Change, cut, join and remove sentences. *Rewrite* offers three other versions. *Is it boring?* shows the sentences where somebody who does not know the story would leave. |
| **2 Pictures** | Pick a word, then change what happens there: faces, poses, clothes, things, words, sounds, camera, place. Or click on something in the picture and pull it. Moving drawings have their own settings: month, cities, planets, formation. |
| **3 Sound** | 11 voices, speed, 54 tunes, volumes. *Captions* on or off, and a copy of the video in the other language. *Feeling*: the voice acts the story: joyful, sad, tense, dry and ten more, with weight on the words that matter. New stories have it; for an older one press *Let the voice act*. To change one sentence, click its mood in step 1. |
| **4 Style** | Your video in every style. *Make my own* changes lines, colours, letters and paper. |
| **5 Finish** | Title, thumbnail, format, the file, teasers, text for the upload, subtitles in 18 languages, quality check. |

The preview plays with sound at once; there is no rendering to wait for. Undo is
⌘Z. Every change is saved at once; if the studio was away for a moment, the page saves
again by itself. After a change, *Update the video* makes the files again.

## Working as a team

Everybody runs the studio on their own computer. What somebody decides is in **one database** that all
share, at Cloudflare (D1, free): channels, topics and their spirit, the words of every video, subtitles,
looks, posts and numbers ([how it works](docs/DATABASE.md)).

- **The first time** the studio asks for a **key** to the database. The owner of the Cloudflare account
  makes one for every person; the studio shows the page for it. The key stays on your computer.
- **The one with the videos starts first.** They go to the shared database then. Everybody who comes later
  gets them.
- **Yours alone** are the choices under *Settings*, *Plug-ins* (who writes, who paints), your keys, and
  the list of jobs. So a Mac and a Windows computer can work side by side.
- **Who did what** is under *Settings*, *History*. Type your name there once.
- **Two people, one video:** nobody writes over the other. Who saves second is asked which
  version should stay.
- **Topics that wait** is one list for all: add yours, take one, or take one off the list.
- Films are not in the database. They are in `output/` on the computer that made them. Another one shows
  the video and its words, and *Make the video* makes the film there too ([docs/FILES.md](docs/FILES.md)).

New here? [example/](example/README.md) shows the whole way as text files, from a topic to the
finished script. A studio with an empty database begins with them. More about the database and how
to copy it: [docs/DATABASE.md](docs/DATABASE.md).

## Styles

33 of them. In three of them every picture is **painted by a picture model on this computer**, free and
without a network ([docs/PAINTED.md](docs/PAINTED.md)):

- **Anime film:** pictures that fill the screen, close-ups, whip pans, speed lines, eyes that blink
- **TV anime:** the same, but in the strongest shots people really move: every drawing is painted anew,
  eight a second. It needs 21.7 GB more (`./run.sh setup --moves`, or the second button of the
  painter) and two hours or more for a video, so let it work over night
- **American comic:** pages with panels, the camera travels from one to the next, sound words,
  people who step out of their panel

Get the painter once: `./run.sh setup --painter` (5.4 GB), or *Settings*, *Plug-ins*, *Painter*. It
needs a Mac with an Apple chip, and time: about a minute for every picture. So order such a
video and do something else. The painter makes mistakes, a hand too many for example: under
*Pictures* every one has its words and a button **Draw again**.

Four are a world of their own, not paper:

- **Anime:** tall people with large shining eyes, light and shadow on faces and clothes, painted
  skies and places
- **Documentary:** real pictures that fill the screen, painted places with dark figures, film
  colours and grain
- **3D cartoon:** round soft people in rooms with real light, shadow and reflections, like a
  short animated film. It needs a graphics chip; on a computer without one it is not offered.
  Drawing takes longer: about two minutes for a one-minute video on an Apple M5
- **3D anime:** the same rooms with slim people, large eyes, hard shadows, coloured light from
  behind and ink lines; faces fill the picture in a close-up. It needs a graphics chip too, and
  about half as much time again. *Make my own* changes the camera, the light, the lines and the colours ([docs/3D.md](docs/3D.md))
- **Paper and pen:** paper stickers (the first one), marker doodle, drawing hand, maths
  notebook, layered paper, water colour, comic book, old engraving, concert poster, blueprint
- **Built from something:** toy bricks, knitted wool, Roman mosaic, church window, stadium
  screen, pixel game, soft clay
- **Light and film:** neon night, hologram, video tape, old film, black white and red,
  shadow theatre, calm drawing, chalkboard, modern flat

Each is a small text file in `packs/styles/`; your own are in the database, as `my-...`.

## Tidy up: the archive

**Settings** (the gear at the bottom left) lists all channels and all styles. *Archive* puts
one away: it is not offered any more, but nothing is deleted and *Bring back* undoes it at any
time. Older videos keep their style. Under *Archive* there is also *Delete for good*: it asks
first. Then the films, subtitles and numbers of a channel are gone; what it was, and the words of
its videos, stay in the database: *History*, *Removed channels*, and among the topics, where
*Bring this video back* makes a video of them again. A style is gone, and finished films stay as they are. *Paper stickers* cannot be put
away, because it stands in when another style is missing.

## Ways of telling

Each has one channel, so that no two channels look alike. *Channel settings* changes the way of a
channel; if another channel has it, the two swap. One single video can be told in another way: *Way of
telling*, below the idea, shows how the channel tells and changes it for this video only.

| Way | What it is |
|---|---|
| Told story | a true story with a storyteller, or an invented one |
| What if | something falls, flies, topples or bounces, on Earth or on Mars. The studio works it out and tells it with real numbers and sources. **No AI writes a word**, so it takes no tokens and cannot invent anything ([docs/PHYSICS.md](docs/PHYSICS.md)) |
| How it works | moving drawings worked out from real numbers: Earth, planets, moon, rivers, gravity, slopes, doubling, soccer, strings and notes |
| Side by side, Then and now | a split screen with points |
| Conversation, Phone chat | people with their own voices |
| You are there, Countdown, Quiz | the viewer takes part |
| Real pictures | free photos and paintings from Wikimedia Commons, shown as they are |

Three lengths: 20 to 35 seconds, 65 to 120 seconds, and 9 to 12 minutes with chapters.
Why these, and what the platforms pay for: [docs/EARNING.md](docs/EARNING.md).

## Who writes

**Settings**, **Plug-ins** shows who does each part, whether it works, and lets you change
it: choose, press *Test*, done. No restart.

| Writer | What it is |
|---|---|
| On this computer (Ollama) | free, private; as fast as your computer's memory allows |
| Claude | uses Claude Code and the plan you are logged in to; the idea, the facts and the story are sent to Anthropic |
| Gemini | Google, with a free key and no credit card; Google may use what you send to improve its products |
| Groq | open models on very fast computers, with a free key; about 5 videos a day |
| OpenRouter | one key for many companies, only the models that cost nothing; about 6 videos a day |
| Claude with a key | for a server without Claude Code; every word is paid for |
| Another program | LM Studio, llama.cpp, MLX or any "chat completions" service |

A key is typed on that page. It is kept in `~/.config/talemill/keys.toml`, which only
you can read: not in the project, so it never gets into git. On a server use the variables
`GEMINI_API_KEY`, `GROQ_API_KEY`, `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY` instead.

Which one is fast and which one is good, with numbers: [docs/WRITERS.md](docs/WRITERS.md).

## A video from my pictures

A comic, drawings or photos become a video in about half a minute:

1. On the page of a channel press **My pictures** and drop up to 12 pictures (JPEG or PNG).
   Files are put in order by their names; the arrows change it.
2. Choose the language: **English** or **Tiếng Việt**. Everything else can stay empty.
3. Press **Make the video**.

The writer looks at the pictures and tells their story in their own mood: it says what cannot
be seen, leads to what stands in a speech bubble, and ends with a punch line. The mood also
chooses voice and music. Your pictures are not painted over or cut: each is seen whole, on a
background in the colour of its own paper, and the camera goes gently to what matters.

- **Your own words:** write a line under a picture and it is said as it is. With a line under every
  picture no writer is asked, and nothing leaves this computer.
- **Who sees them?** The writer. *Ollama* works on this computer; Claude and Gemini get the
  pictures sent, small. With a free Gemini key Google may use them.
- **Vietnamese** needs its voice once: `./run.sh setup --vietnamese`, or *Settings*, *Plug-ins*,
  *Vietnamese voice*. It takes 0.6 GB on the disk and 1.4 GB of memory while it speaks, and gives
  that back when it rests. 25 voices from the North, the Centre and the South.
- **Is it clear?** This voice says a sentence a little differently every time. So the listener hears
  every new sentence, and what is not clear is said again, up to three times. Under *Settings*,
  *Plug-ins*, *Listener* you choose how often, or switch it off.
- Use only pictures that you made or may use, and name who made them: it goes into the description.

## Language and captions

Two choices where you order a video:

- **Language:** *English* or *Tiếng Việt*. The voice, the title, the description and the words in the
  picture are in this language. The story is found, checked and staged in English, because the sources
  and the rules know English; then the writer tells it again in Vietnamese, sentence by sentence, and
  everything still happens at its word. That takes a few minutes more for a Short, and 10 to 20
  minutes more for a long video. Your idea can be in Vietnamese too, and your own Vietnamese text is
  said exactly as you wrote it.
- **Captions:** the words that stand in the picture while the voice says them, *shown* or *not shown*.
  Without a choice they are in Shorts and not in long videos. You can change it later in step 3, Sound.

The settings of a channel say how its new videos begin. A video that is there already gets a copy in the
other language in step 3, Sound; the first one stays as it is. *Choose all pictures again* works only in the
English one. The experiments that are worked out by code keep a few English words in their drawings.
Vietnamese needs its voice once ([above](#a-video-from-my-pictures)).

## Subtitles in other languages

*Finish* → *Subtitles in other languages*: click a language. Every line can be changed
there; lines you wrote stay as you wrote them. When the story changes, only the changed
lines are translated again. Code checks every line: lost numbers, English left over, wrong
letters, too long to read. It cannot judge whether a joke works in Hindi.

- **YouTube:** download the `.srt` and add it under *Subtitles*; title and description are there too.
- **TikTok, Reels:** *Make a video with these words* draws them into the picture
  (languages with Latin or Cyrillic letters). The voice and the signs stay as they are.
- **A Vietnamese video** can have English subtitles too.
- **Every new video:** choose the languages in the settings of the channel.

## Rights

| What | Licence | Credit needed? |
|---|---|---|
| Music: 54 tunes from FreePD | CC0, public domain | no; proof in `assets/music/LICENCE.md` |
| Sound effects | made by this program | no |
| Characters and backgrounds | drawn by this program | no |
| Icons: Fluent Emoji | MIT | no, in videos |
| Movement in TV anime: AniSora V3.2 | Apache 2.0, also to earn money | no; the upload text says that an AI model painted the pictures |
| Painted pictures: FLUX.2 klein 4B | Apache 2.0, also to earn money | no; the upload text says that an AI model painted them |
| Voice: Kokoro 82M | Apache 2.0 | no |
| Vietnamese voice: VieNeu-TTS v3 Turbo | Apache 2.0; its makers allow the preset voices in videos that earn money | no; the upload text says that a computer speaks |
| Listener: Whisper | MIT | no, nothing of it is in the video |
| My pictures | yours | the name you typed is in the upload text |
| Real pictures: Wikimedia Commons | only CC0 and public domain | no, but it is shown and in the upload text |
| Facts: Wikipedia | CC BY-SA 4.0 | the sources are in the upload text; leave them there |

## Before you publish

1. Watch it once with sound. The check cannot hear whether a joke works.
2. Open the sources. The writer uses only what it found, code checks every number and
   name, and a second reading compares every sentence with the articles and corrects it.
   The *Story* page lists what it could not confirm. This finds most mistakes, not all:
   it is an AI too. If the writer finds no article, it says so and writes nothing.
3. Change something. YouTube does not pay for channels full of near-identical
   template videos. *Finish* says how your video stands against these rules.

## Where things are

| Path | What |
|---|---|
| `data/studio.db` | this computer's copy of the shared database ([docs](docs/DATABASE.md)), and its own jobs and choices; not in git |
| `data/backups/` | a copy of it for each of the last 14 days on which it was used |
| `data/logs/` | what the studio did and when, one file a day, the last 14 days |
| `example/` | one video of every channel as text, to understand the work and to begin with |
| `pictures/` | real pictures; their licences are in the database. Not in git: **back up your own ones** ([docs](docs/FILES.md)) |
| `output/<channel>/<video>/` | finished files; can be made again |
| `output/.trash/` | the films of videos in the trash. Delete them yourself |
| `.cache/` | can be deleted at any time |
| `target/`, `crates/ui/target/` | what Cargo built, about 3 GB. Cargo never throws old versions away: `./run.sh clean` does, and nothing has to be built again |

A finished folder holds `*-tall.mp4` (1080x1920) or, for a long video, `*-wide.mp4` (1920x1080), and its
thumbnail. Everything that is text is in the database or made from the script
when you ask for it, so it is never old: the page *Finish* has the description, the subtitles and
all measurements, and `package <video> --out <folder>` writes the text as files.

## Set up

```sh
# Mac
brew install rust rustup trunk ffmpeg cmake ollama
/opt/homebrew/opt/rustup/bin/rustup toolchain install stable --target wasm32-unknown-unknown
./run.sh setup               # or: ./run.sh setup --no-writer   (1 GB, no AI writer)
./run.sh
```

**Windows** (10 or 11, 64 bit), in PowerShell. The first five lines are needed once for the computer; the third
one is large, because Rust needs the C++ tools of Microsoft:

```powershell
winget install Git.Git Rustlang.Rustup Gyan.FFmpeg Kitware.CMake LLVM.LLVM
winget install Ollama.Ollama        # only if a model on this computer should write
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
# now close this window and open a new one
rustup toolchain install stable --target wasm32-unknown-unknown
cargo install --locked trunk

cd talemill                         # the folder that "git clone" made
.\run setup --no-writer             # 1 GB; without --no-writer about 8 GB, with a writer for Ollama
.\run                               # the first time it builds the studio, that takes a while
```

Windows is new since December 2026. If something does not work there, the message and the newest file in `data\logs`
say what it was.

Without Ollama choose a writer under *Settings*, *Plug-ins*: Gemini with a free key, or Claude Code. Two things need
a Mac: the painted styles, and `try`. The rest is the same.

`setup.toml` lists every download with its checksum. Which plug-in does which
job is in `studio.toml`.

**From a phone, or a computer without a studio:** only with a password, and only in a network
you trust, because the connection is not encrypted. On a server, put it behind
HTTPS (Caddy, a tunnel or a VPN).

```sh
STUDIO_PASSWORD='at least 8 letters' ./run.sh serve --listen 0.0.0.0:4100
```

## When something goes wrong

The card of a video that failed says why, and **Try again** goes on after what is finished: the parts
of a long video are not written twice.

The log has the whole story. The terminal in which the studio runs shows it, and so does `./run.sh log`
in a second one; the files are in `data/logs/`. It holds every step of every video with its time, which
model answered and how fast, what the page asked for, and every error. An answer of the writer that the
studio cannot use is written down completely. Your keys are never in it, but your ideas and stories are.

`STUDIO_LOG=debug ./run.sh` also writes down every question to the writer with its answer.

## Without the browser

A video is `<channel>/<video>`, as in the address of its page, or a file with a script.

| Command | Does |
|---|---|
| `channels`, `topics [channel]` | what there is, and what waits |
| `write "<topic>" --channel <channel>` | facts, story, pictures: a new video (`--spirit "like a war report"`, `--truth found` or `--truth invented`, `--calm`: without a hook, `--tension knows,thing`: what keeps people in it, or `none`) |
| `teaser <video>` | a Short that makes people curious about a long video (`--end twist`: how it stops) |
| `learn <file.txt> --channel <channel>` | why people watched a video to its end, and other stories like it (`--invented`, `--many 8`, `--keep`: put them on the list) |
| `again <number>` | brings back the video of a topic whose words were kept |
| `import <folders>`, `export <folder>` | the database from and to text files, as in [example/](example/README.md) |
| `database` | how much is in the shared database; `database d1` asks for a new key if the old one does not work |
| `move <video> <channel>`, `retire <channel> --why "..."` | a video to another channel; a channel goes, its topics stay |
| `stage <file.txt>` | your own text -> script, without AI |
| `build <videos>` | the finished videos: a long one wide, all others tall (`--tall`, `--wide`: this format instead; `--draft`) |
| `sheet <video>` | the whole video in one picture (`--style comic`, `--every 2`) |
| `paint <videos>` | only the pictures of a painted style, to look at them first (`--describe`: the writer says what they show, `--look`: only list them) |
| `lint`, `check` | mistakes, quality |
| `package <videos>` | the thumbnail and the text for the upload (`--out <folder>`: also captions and text as files) |
| `watch <videos>` | is it boring? A first viewer hears the story and says where they would leave (`--prove`: tests the viewer) |
| `improve <videos>` | corrects the plan of scripts by code: a livelier start, words that cover no face (`--look`: only say it) |
| `vocab [word]` | every character, thing, place and sound |
| `subtitles <videos> --to es,hi` | translate and check (`--out <folder>`: the files for YouTube; `--video`: also the video with these words) |
| `test` | checks the studio's own output without AI ([testing](docs/TESTING.md)) |
| `profile <video>` | how long each part of making this video takes |
| `bench "<article>" --with ollama:<model> --with claude:sonnet` | writers against each other: time and mistakes |

More: [script format](docs/SCRIPT-FORMAT.md) · [architecture, plug-ins, styles](docs/ARCHITECTURE.md) · [the 3D look](docs/3D.md) · [the painted styles](docs/PAINTED.md) · [the physics](docs/PHYSICS.md) · [writers compared](docs/WRITERS.md) · [testing](docs/TESTING.md) · [database](docs/DATABASE.md) · [films and pictures](docs/FILES.md) · [what platforms pay for](docs/EARNING.md) · [the subject to begin with](docs/NICHE.md)
