# Video Studio

Give it an idea, get a finished animated video for YouTube, TikTok and Reels.
Everything can run on this computer and cost nothing: the writer, the voice, the
drawing, the music, the captions, the thumbnails and the quality check.
Written in Rust only, the web pages too.

```sh
./run.sh setup     # once: voice, models and music (about 8 GB)
./run.sh           # opens the studio in the browser: http://127.0.0.1:4100
```

## From idea to video

1. **Choose a channel** on the left. Each channel has its own videos, style,
   voice and way of talking. *New channel* makes another one.
2. **Type an idea**, click a topic, or press *Find ideas*. Choose the kind of video,
   how long it is and how it looks.
3. Press **Make the video** and it does the rest, or **Write it, then let me
   look** to stop before drawing. *My own text* skips the writer.
   **Plan it with me** lets you decide before a word is written: tick the facts,
   choose the first sentence, put the steps in order. For a long video you choose the
   chapters: tick the proposals, add your own, change the order.

You can change everything at every step, also while the video is being made:

| Step | What you can do |
|---|---|
| **1 Story** | Change, cut, join and remove sentences. *Rewrite* offers three other versions. *Is it boring?* shows the sentences where somebody who does not know the story would leave. |
| **2 Pictures** | Pick a word, then change what happens there: faces, poses, clothes, things, words, sounds, camera, place. Or click on something in the picture and pull it. Moving drawings have their own settings: month, cities, planets, formation. |
| **3 Sound** | 11 voices, speed, 54 tunes, volumes. |
| **4 Style** | Your video in every style. *Make my own* changes lines, colours, letters and paper. |
| **5 Finish** | Thumbnail, files, text for the upload, subtitles in 18 languages, quality check. |

The preview plays with sound at once; there is no rendering to wait for. Undo is
⌘Z. Every change is saved at once; if the studio was away for a moment, the page saves
again by itself. After a change, *Update the video* makes the files again.

## Styles

29 of them, so every channel can have its own. Three are a world of their own, not paper:

- **Anime:** tall people with large shining eyes, light and shadow on faces and clothes, painted
  skies and places
- **Documentary:** real pictures that fill the screen, painted places with dark figures, film
  colours and grain
- **3D cartoon:** round soft people in rooms with real light, shadow and reflections, like a
  short animated film. It needs a graphics chip; on a computer without one it is not offered.
  Drawing takes longer: about two minutes for a one-minute video on an Apple M5
- **Paper and pen:** paper stickers (the first one), marker doodle, drawing hand, maths
  notebook, layered paper, water colour, comic book, old engraving, concert poster, blueprint
- **Built from something:** toy bricks, knitted wool, Roman mosaic, church window, stadium
  screen, pixel game, soft clay
- **Light and film:** neon night, hologram, video tape, old film, black white and red,
  shadow theatre, calm drawing, chalkboard, modern flat

Each is a small text file in `packs/styles/`; your own are saved there too, as `my-...`.

## Tidy up: the archive

**Settings** (the gear at the bottom left) lists all channels and all styles. *Archive* puts
one away: it is not offered any more, but nothing is deleted and *Bring back* undoes it at any
time. Older videos keep their style. Under *Archive* there is also *Delete for good*: it asks
first, and then it is gone. A channel goes with its videos, films, subtitles and numbers; a
style is only one file, and finished films stay as they are. *Paper stickers* cannot be put
away, because it stands in when another style is missing.

## Kinds of video

| Kind | What it is |
|---|---|
| Told story | a true story with a storyteller |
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

A key is typed on that page. It is kept in `~/.config/video-studio/keys.toml`, which only
you can read: not in the project, so it never gets into git. On a server use the variables
`GEMINI_API_KEY`, `GROQ_API_KEY`, `OPENROUTER_API_KEY`, `ANTHROPIC_API_KEY` instead.

Which one is fast and which one is good, with numbers: [docs/WRITERS.md](docs/WRITERS.md).

## Subtitles in other languages

*Finish* → *Subtitles in other languages*: click a language. Every line can be changed
there; lines you wrote stay as you wrote them. When the story changes, only the changed
lines are translated again. Code checks every line: lost numbers, English left over, wrong
letters, too long to read. It cannot judge whether a joke works in Hindi.

- **YouTube:** download the `.srt` and add it under *Subtitles*; title and description are there too.
- **TikTok, Reels:** *Make a tall video with these words* draws them into the picture
  (languages with Latin or Cyrillic letters). The voice and the signs stay English.
- **Every new video:** choose the languages in the settings of the channel.

## Rights

| What | Licence | Credit needed? |
|---|---|---|
| Music: 54 tunes from FreePD | CC0, public domain | no; proof in `assets/music/LICENCE.md` |
| Sound effects | made by this program | no |
| Characters and backgrounds | drawn by this program | no |
| Icons: Fluent Emoji | MIT | no, in videos |
| Voice: Kokoro 82M | Apache 2.0 | no |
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
| `channels/<channel>/channel.toml` | settings of a channel |
| `channels/<channel>/videos/*.vs` | the videos as text ([script format](docs/SCRIPT-FORMAT.md)); **back this up** |
| `channels/<channel>/subtitles/` | translations, one small text file for each video and language |
| `channels/<channel>/.trash/` | removed videos with all that belongs to them; *Undo* brings one back, later you can do it by hand. Delete them yourself |
| `archive.toml` | which channels and styles are in the archive, and since when |
| `pictures/` | real pictures with their licence; only on your computer, not in git |
| `data/studio.db` | jobs, where you posted a video, its numbers ([database](docs/DATABASE.md)); not in git, **back this up** |
| `output/<channel>/<video>/` | finished files; can be made again |
| `.cache/` | can be deleted at any time |

A finished folder holds `*-tall.mp4` (1080x1920, captions in the picture),
`*-wide.mp4` (1920x1080), `captions.srt`, two thumbnails, `upload.txt`, the quality
reports, and for every other language `subtitles-es.srt` and `upload-es.txt`.

## Set up

```sh
brew install rust rustup trunk ffmpeg cmake ollama
/opt/homebrew/opt/rustup/bin/rustup toolchain install stable --target wasm32-unknown-unknown
./run.sh setup               # or: ./run.sh setup --no-writer   (1 GB, no AI writer)
```

`setup.toml` lists every download with its checksum. Which plug-in does which
job is in `studio.toml`.

**From another computer or phone:** only with a password, and only in a network
you trust, because the connection is not encrypted. On a server, put it behind
HTTPS (Caddy, a tunnel or a VPN).

```sh
STUDIO_PASSWORD='at least 8 letters' ./run.sh serve --listen 0.0.0.0:4100
```

## Without the browser

| Command | Does |
|---|---|
| `write "<idea>" --channel <channel>` | facts, story, pictures: a new script |
| `stage <file.txt>` | your own text -> script, without AI |
| `build <files>` | the finished videos (`--tall`, `--wide`, `--draft`) |
| `sheet <file>` | the whole video in one picture (`--style comic`, `--every 2`) |
| `lint`, `check`, `package` | mistakes, quality, thumbnails and text only |
| `watch <files>` | is it boring? A first viewer hears the story and says where they would leave (`--prove`: tests the viewer) |
| `improve <files>` | corrects the plan of scripts by code: a livelier start, words that cover no face (`--look`: only say it) |
| `vocab [word]` | every character, thing, place and sound |
| `subtitles <files> --to es,hi` | translate, check, make the files (`--video`: also the tall video) |
| `test` | checks the studio's own output without AI ([testing](docs/TESTING.md)) |
| `profile <file>` | how long each part of making this video takes |
| `bench "<article>" --with ollama:<model> --with claude:sonnet` | writers against each other: time and mistakes |

More: [script format](docs/SCRIPT-FORMAT.md) · [architecture, plug-ins, styles](docs/ARCHITECTURE.md) · [the 3D look](docs/3D.md) · [the physics](docs/PHYSICS.md) · [writers compared](docs/WRITERS.md) · [testing](docs/TESTING.md) · [database](docs/DATABASE.md) · [what platforms pay for](docs/EARNING.md)
