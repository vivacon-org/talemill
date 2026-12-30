# The database

One database holds everything that somebody decided, and the whole team shares it: it is at Cloudflare
(D1, which is SQLite there). Every computer has a copy of it in `data/studio.db`, reads from that and writes
to Cloudflare ([how](#how-it-works)). Films, voices and pictures are never in it: they are files
([films and pictures](FILES.md)), and the films can be made again.

The copy is **not in git**. `data/backups/` gets one more on every day on which the studio is used, and
keeps 14.

| Table | One row is | Good to know |
|---|---|---|
| `channels` | a channel | `kind` is its way of telling and can be there only once: one channel for each way |
| `topics` | something to make a video about | with its `spirit` (how it should feel), `origin` (who brought it), `country` (for whom), `state` (open, made, dropped), `invented` (1 = a made-up story, nothing is looked up). `script`: it was a video once, and its words were kept |
| `videos` | a video as text ([script format](SCRIPT-FORMAT.md)) | `version` goes up with every change; `removed_at` = in the trash |
| `subtitles` | one video in one language | |
| `notes` | what the studio found out about a video | `made` (quality), `report` (every measurement), warnings, what a first viewer said |
| `past_channels` | a channel that was removed | its settings and why, no films |
| `records` | a small thing: own looks, licences of pictures, the archive | a name and a value as JSON. **Never a key**: keys stay on each computer, in `~/.config/talemill/keys.toml` |
| `choices` | what was chosen under *Plug-ins* | **only on this computer**: another one has other programs |
| `deeds` | who did what on a page | the page *History* |
| `jobs`, `job_steps` | one piece of work, and its steps | **only on this computer**. `work` is the order as JSON, enough to do it again |
| `posts`, `numbers` | one video at one place; one post on one day | totals, not what was new that day; NULL = not known |
| `results` | a view: every post with its newest numbers | `days` = how long it had been online by then |

## Working on it together

Every computer runs its own studio (README, *Set up*), and needs a **key** once. `./run.sh` asks for it, and
`./run.sh database d1` asks for a new one if the old one does not work any more. The owner of the Cloudflare
account makes the keys, best one for each person: then one can be taken back without the others. The
studio shows the page of Cloudflare for it, already filled in: such a key may use the databases of the account,
and nothing else. It stays in `~/.config/talemill/keys.toml` (or in the variable `STUDIO_D1_KEY`).
Account and database are in `studio.toml`, `[d1]`; they are no secret.

**The first time on a computer:**

| Shared database | This computer | What happens |
|---|---|---|
| empty | has videos | They go to Cloudflare in one packet: all of it arrives, or nothing. The file as it was is kept as `data/studio.before-d1-1.db` |
| has videos | empty | It gets everything |
| has videos | has others | Two databases are never mixed. The studio asks; after a yes this computer shows the shared ones, and its own are kept in `data/studio.before-d1-1.db` |
| empty | empty | The studio asks, because somebody else may have the videos and has to start first |

Do not put `data/` on a shared drive: SQLite can break there.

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
- A long video goes on after the parts that are finished: the job remembers them with the plan of the story,
  and only the missing ones are written.
- After three tries it stops, because perhaps the job breaks the studio.

Only one studio in a folder does the jobs (`data/open.lock`). A second one at another address
and the commands work with the same database, but the jobs of a second one are forgotten.

## Changing the tables

Never change a file in `migrations/` that was used. Add `0005_name.sql` and one line to
`MIGRATIONS` in `plugins/ledger-sqlite/src/lib.rs`. Before the studio applies it, it copies the
old file to `data/studio.before-0005.db`.

## How it works

`plugins/ledger-d1` does it. A question to Cloudflare takes about 0.2 seconds, and a page has
dozens. So every computer reads from a copy, its own `data/studio.db`. What somebody changes goes to
Cloudflare first, with the version it was made from, and only then into the copy. Triggers at Cloudflare
write down every row that changed (the table `changes`, which only D1 has), and a computer gets just those
rows. It looks for them when a page is used, at most every 5 seconds (`every`).

| | |
|---|---|
| No internet | Everything can be read. Saving fails with a message, and works again when Cloudflare answers |
| Two people, one video | As always: who saves second is asked |
| Jobs, choices under *Plug-ins* | Every computer has its own. They are not sent |
| Films, thumbnails, real pictures | Not sent. They are on the computer that made them, so another one shows the video and its text, but has to make the film again, or needs a copy of `output/` and `pictures/` ([common places](FILES.md)) |
| Copies | `data/backups/` goes on. Cloudflare can also bring back every minute of the last 7 days ([Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/)) |
| Free, each day | 5 million rows read, 100,000 written, 500 MB for a database ([prices](https://developers.cloudflare.com/d1/platform/pricing/), [limits](https://developers.cloudflare.com/d1/platform/limits/), read on 28 December 2026). Ours has about 600 rows and less than 1 MB |
| Many computers | Cloudflare takes 1,200 questions in 5 minutes for one account ([limits](https://developers.cloudflare.com/fundamentals/api/reference/limits/)). A computer with an open page asks 60 times at most, and once more for each change. With more than ten, take a larger `every` |
| `./run.sh try` | works with a copy in a file and never writes to Cloudflare (`ledger = "sqlite"` in its own `studio.toml`). The same line would bring the studio back to a file, if Cloudflare were gone one day: the copy has everything |

New tables reach Cloudflare when the first computer with the new studio opens it. An older studio then says
that it needs the new version, and does not touch anything.
