# How a video is made, as text

The studio keeps all of this in its database (`data/studio.db`), and the pages change it there.
This folder shows the same things as files, so that you can read how one step leads to the next.
A studio with an empty database begins with what is here.

## The way

```text
channel  ──►  topic + spirit  ──►  story (.txt)  ──►  script (.vs)  ──►  subtitles  ──►  film
who tells     what about, and      the words, for     the words with     other          output/
              how it feels         people             pictures           languages
```

1. **A channel tells in one way.** There are eleven ways, and each has one folder here.
   [then-and-now/channel.toml](then-and-now/channel.toml) says who tells (`face`, `voice`), how it
   talks (`tone`), how it looks (`style`) and which way it is (`kind`).
2. **A topic waits on a list.** [topics.toml](topics.toml): `topic` is what to look up, `hook` is
   why anybody would watch, `spirit` is how it should feel, `country` is whose viewers it is for.
3. **The story is written**, by a writer (an AI) from looked-up facts, or by you. It is plain text:
   [then-and-now/videos/a-cold-drink.txt](then-and-now/videos/a-cold-drink.txt). The lines at the
   top are for the upload; below the line `---` are the scenes, with an empty line between them.
4. **The studio puts it on stage**, without an AI: faces, places, things, camera and sounds stand in
   curly brackets between the same words. [a-cold-drink.vs](then-and-now/videos/a-cold-drink.vs).
   Everything can be changed on the page *Pictures*, or here by hand
   ([the format](../docs/SCRIPT-FORMAT.md)).
5. **Subtitles** are lists of lines, from and to:
   [the-bear-who-joined-the-army.vi.toml](weird-history/subtitles/the-bear-who-joined-the-army.vi.toml).
6. **The film** is made from the script and goes to `output/<channel>/<video>/`. It is never kept
   in the database: it can be made again.

## The eleven ways

| Folder | Way | In one line |
|---|---|---|
| `weird-history` | Told story | a storyteller and a true story |
| `how-earth-works` | How it works | moving drawings from real numbers |
| `gravity-is-weird` | What if | physics worked out by code; no AI, so there is no .txt |
| `him-and-her` | Side by side | two people, one split screen, points |
| `small-talk` | Conversation | two voices and a twist |
| `read-receipts` | Phone chat | messages on a phone |
| `then-and-now` | Then and now | the same thing 100 years apart |
| `you-wake-up` | You are there | "you" are in the middle of it |
| `press-rewind` | Countdown | from the last place to number one |
| `wrong-answers` | Quiz | questions, a clock, and why |
| `real-pictures` | Real pictures | free old photos, shown as they are |

## Try it

```sh
rm example/then-and-now/videos/a-cold-drink.vs                                # git brings it back
./run.sh stage example/then-and-now/videos/a-cold-drink.txt --kind then-now   # step 3 to 4: makes it new
./run.sh sheet example/then-and-now/videos/a-cold-drink.vs                    # the whole video in one picture
./run.sh build example/then-and-now/videos/a-cold-drink.vs --draft            # the film, small and quick
```

## Your own work as text

```sh
./run.sh export my-copy      # everything in the database that people decided, in this form
./run.sh import my-copy      # and back; what is there already stays as it is
```

A folder with only some of these files works too: a `topics.toml` alone adds topics.
