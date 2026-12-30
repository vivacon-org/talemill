# Films and pictures

What is too big for the [database](DATABASE.md) goes through one door, the port `Files`
(`crates/domain/src/ports.rs`). Today the plug-in `files-folder` keeps it in folders of this
computer. A bucket of Amazon S3 or Cloudflare R2 can take its place later; nothing else in the
studio has to change.

| Name | What | Lost? |
|---|---|---|
| `output/<channel>/<video>/...` | films and thumbnails | can be made again |
| `output/<channel>/<video>/painted/...` | the painted pictures of a video in a painted style | can be painted again, about a minute each; a movement (`...-calm-00.jpg` and so on) 10 to 19 |
| `output/.styles/<style>/painted/...` | the pictures on the cards of the painted styles | can be painted again |
| `output/.trash/<channel>/<video>-<time>/...` | the same for videos in the trash | the script is in the database |
| `pictures/<file>` | real pictures, and your own | found pictures can be found again, **your own cannot** |

**No text is kept as a file.** Captions, upload text and the storyboard come from the script, so they
are made when somebody asks: a copy would be old after the next change. What was measured in a
finished film cannot be worked out again, so it is in the database, as the note `report`. The sound
is in the film. (A script that is only a loose file is in no database: its notes lie beside its film.)

**A name is not a path.** It is made from the channel and the video (`domain/src/files.rs`), so
the database holds no paths, and no row changes when the files move. In a folder the name is also
the path, so you find your films without the studio.

**What stays on every computer:** `.cache/` (spoken sentences, previews, films that are being
made), `models/` and `assets/`. They are only needed there, or come with *Set up*.

FFmpeg and the listener want real files. So a film is made in a room of its own, `.cache/work/`,
and is kept when it is complete. The room goes when the work is over, also when it was stopped.

## Another folder

```toml
[folder]
dir = "/Volumes/Team/studio"   # gets the folders output/ and pictures/
```

Copy `output/` and `pictures/` there first, then start the studio again.

## A bucket: S3 or R2

Not written yet. It needs an account, a bucket and a key from you. One plug-in is enough for
both: R2 speaks the language of S3, only the address is another one.

1. `plugins/files-s3` with the trait `Files`:

   | Method | In a bucket |
   |---|---|
   | `put`, `write` | an upload with its `Content-Type`, or a browser does not play it |
   | `read`, `take` | a download. Drawing asks `read` for real pictures, so try again when the network fails, and keep a copy in `.cache` |
   | `list` | `ListObjectsV2` with the folder and a `/` at the end, page by page (1,000 names each) |
   | `rename` | there is no such thing: copy every file, then delete the old ones |
   | `source` | a signed link, so films go straight from the bucket to the browser |
   | `site` | the address of these links; the page may then show them |

2. The bucket and its address in `studio.toml`. The key like all keys, in
   `~/.config/talemill/keys.toml`, never in the database.
3. One line in `files` in `crates/cli/src/plugins.rs`, and its words in `catalog.rs`.
4. Add it to `stores` in `crates/testkit/tests/studio/files.rs`: it must keep the same promises.
5. Copy what is there once. The names stay the same, so any program that copies folders into a
   bucket will do.

Good to know about R2 (read on 26 December 2026):

- 10 GB are free, then $0.015 for each GB and month; downloads cost nothing
  ([prices](https://developers.cloudflare.com/r2/pricing/)).
- A signed link works for 7 days at most, and only at `<account>.r2.cloudflarestorage.com`, not at
  an address of your own ([links](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)).
- S3 lets a link say "save this file under that name" (`response-content-disposition`). The
  [list of R2](https://developers.cloudflare.com/r2/api/s3/api/) does not name this. Try it first:
  without it the download buttons open the film instead of saving it.

**When is it needed?** Not as long as one computer runs the studio and the others open its page:
that one sends the films. It is needed when several computers run a studio with one database, or
when the server has a small disk.
