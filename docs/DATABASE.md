# The database

One place holds everything that somebody decided: `data/studio.db` (SQLite, one file, no
server). Channels, topics and scripts used to be files; since 26 December 2026 they are here, so
that everybody in the team works with the same ones. Films, voices and pictures are never in it:
they are files ([films and pictures](FILES.md)), and the films can be made again.

It is **not in git**. `data/backups/` gets a copy on every day on which the studio is used, and
keeps 14. Copy one to another disk from time to time.

| Table | One row is | Good to know |
|---|---|---|
| `channels` | a channel | `kind` is its way of telling and can be there only once: one channel for each way |
| `topics` | something to make a video about | with its `spirit` (how it should feel), `origin` (who brought it), `country` (for whom), `state` (open, made, dropped), `invented` (1 = a made-up story, nothing is looked up). `script`: it was a video once, and its words were kept |
| `videos` | a video as text ([script format](SCRIPT-FORMAT.md)) | `version` goes up with every change; `removed_at` = in the trash |
| `subtitles` | one video in one language | |
| `notes` | what the studio found out about a video | `made` (quality), `report` (every measurement), warnings, what a first viewer said |
| `past_channels` | a channel that was removed | its settings and why, no films |
| `records` | a small thing: own looks, licences of pictures, choices on *Plug-ins*, the archive | a name and a value as JSON. **Never a key**: keys stay on each computer, in `~/.config/video-studio/keys.toml` |
| `deeds` | who did what on a page | the page *History* |
| `jobs`, `job_steps` | one piece of work, and its steps | `work` is the order as JSON, enough to do it again |
| `posts`, `numbers` | one video at one place; one post on one day | totals, not what was new that day; NULL = not known |
| `results` | a view: every post with its newest numbers | `days` = how long it had been online by then |

## Working on it together

**Today:** one computer runs the studio and has the file, everybody else opens its page (README,
*Working as a team*). Do not put the file on a shared drive and open it from two computers:
SQLite can break there.

When two people change the same video, the page sends the version it knows. If the database has a
newer one, nothing is saved and the person is asked which one should stay. Every change of a page
passes `crates/web/src/history.rs`, which writes the line for *History*; a test fails when a new
address has no words there.

**Text files in and out:** `studio export <folder>` writes everything that people decided as text,
`studio import <folder>` reads it. The form is that of [example/](../example/README.md). What is in
the database already stays: importing twice changes nothing. A folder whose way of telling has a
channel already becomes topics, with the scripts of its videos.

Which look works? Compare posts of the same age:

```sql
SELECT style, count(*) AS posts, avg(views) AS views, avg(kept) AS watched
FROM results WHERE days BETWEEN 5 AND 10 GROUP BY style ORDER BY views DESC;
```

## When something is removed

| What | What is left |
|---|---|
| a video in the trash | everything; its films wait in `output/.trash/` |
| a channel in the archive | everything |
| a channel deleted for good | its settings in `past_channels`, its topics, the script of every video as a topic. Films, subtitles, posts and numbers are gone |
| a topic taken off the list | the topic, as "dropped", so that nobody finds it again |

## When the studio is closed during a job

- A job that waited waits again.
- A film that was being drawn is drawn again, a story that was being written is written again.
  If the story was finished already, it goes on from there and no writer is asked twice.
- A long video whose chapters were being written stops with a message: the chapters that were
  ready are videos in the list, and all of them again would double them.
- After three tries it stops, because perhaps the job breaks the studio.

Only one studio in a folder does the jobs (`data/open.lock`). A second one at another address
and the commands work with the same database, but the jobs of a second one are forgotten.

## Changing the tables

Never change a file in `migrations/` that was used. Add `0004_name.sql` and one line to
`MIGRATIONS` in `plugins/ledger-sqlite/src/lib.rs`. Before the studio applies it, it copies the
old file to `data/studio.before-0004.db`.

## Moving to Cloudflare D1

This is how a team without a common computer could share it. D1 is SQLite at Cloudflare; it needs
an account. The rules at the top of `0001_start.sql` keep it possible. The tables and statements of
`0001` were tried with D1 on this computer (Wrangler 4.177, `--local`); those of `0002` and `0003`
follow the same rules but were **not** tried, and nothing was tried at Cloudflare itself. What is left to do:

1. Create the database and run `wrangler d1 migrations apply <name> --remote` in this folder. The
   list of what was applied has the same name and form there (`d1_migrations`).
2. Copy the rows, parents before children (`channels`, `videos`, `subtitles`, `notes`, `topics`,
   `past_channels`, `records`, `deeds`, `jobs`, `job_steps`, `posts`, `numbers`), as `INSERT` lines
   made with `quote(column)`, then `wrangler d1 execute <name> --remote --file`. Not with `.dump`:
   it writes line breaks with `unistr()`, which D1 refuses.
3. Write `plugins/ledger-d1`: the same traits `Library` and `Ledger`, the same SQL, sent over HTTPS.
   Statements that belong together go into one batch, because D1 has no `BEGIN`.
4. If two computers do jobs, `jobs` needs a column for the computer, or both do the same work. The
   films need a common place too ([docs/FILES.md](FILES.md)).
