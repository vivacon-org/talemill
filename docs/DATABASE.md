# What the studio remembers

Stories, channels, looks and films are files: they can be read, compared and put into git. The
database holds only what no file tells, in one file, `data/studio.db` (SQLite; there is no server
and no address). It is **not in git and cannot be made again**: copy it to keep it safe, when the
studio is closed or with `sqlite3 data/studio.db "VACUUM INTO 'copy.db'"`.

| Table | One row is | Good to know |
|---|---|---|
| `jobs` | one piece of work | `work` is the order as JSON, enough to do it again; `hidden` = taken off the page |
| `job_steps` | one step of a job | how far it is, and what takes how long |
| `posts` | one video at one place | keeps what the video was like on that day, because its file may change |
| `numbers` | one post on one day | totals, not what was new that day; NULL = not known |
| `results` | a view: every post with its newest numbers | `days` = how long it had been online by then |

A video in the trash takes its posts off the page, but not out of the database; when the video
comes back, they do too. A channel in the archive keeps everything here. When it is deleted for
good, its posts with their numbers and its jobs are deleted with it.

Which look works? Compare posts of the same age:

```sql
SELECT style, count(*) AS posts, avg(views) AS views, avg(kept) AS watched
FROM results WHERE days BETWEEN 5 AND 10 GROUP BY style ORDER BY views DESC;
```

## When the studio is closed during a job

- A job that waited waits again.
- A film that was being drawn is drawn again, a story that was being written is written again.
  If the story was finished already, it goes on from there and no writer is asked twice.
- A long video whose chapters were being written stops with a message: the chapters that were
  ready are videos in the list, and all of them again would double them.
- After three tries it stops, because perhaps the job breaks the studio.

Only one studio in a folder has this list (`data/open.lock`). A second one at another address
works too, but its jobs are forgotten. Commands like `studio build` do not open the database.

## Changing the tables

Never change a file in `migrations/` that was used. Add `0002_name.sql` and one line to
`MIGRATIONS` in `plugins/ledger-sqlite/src/lib.rs`. Before the studio applies it, it copies the
old file to `data/studio.before-0002.db`.

## Moving to Cloudflare D1

D1 is SQLite at Cloudflare. The tables, and one example of each kind of statement in the plug-in,
were tried with D1 on this computer (Wrangler 4.177, `--local`); nothing was tried at Cloudflare
itself. The rules at the top of `0001_start.sql` keep it possible. What is left to do:

1. Create the database and run `wrangler d1 migrations apply <name> --remote` in this folder. The
   list of what was applied has the same name and form there (`d1_migrations`).
2. Copy the rows of `jobs`, `job_steps`, `posts`, `numbers`, in this order, as `INSERT` lines made with
   `quote(column)`, then `wrangler d1 execute <name> --remote --file`. Not with `.dump`: it writes line
   breaks with `unistr()`, which D1 refuses. (Tried with real rows.)
3. Write `plugins/ledger-d1`: the same trait `Ledger`, the same SQL, sent over HTTPS. Statements that
   belong together go into one batch, because D1 has no `BEGIN`. It should send the changes of
   jobs from a thread of its own: the list of jobs waits for the ledger.
4. If two computers share it, `jobs` needs a column for the computer, or both do the same work.
