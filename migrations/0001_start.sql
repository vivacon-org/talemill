-- What no file tells: the jobs, where a video was posted, and how many people watched it.
-- Stories, channels, looks and films stay files; nothing here repeats them, except what a
-- video was like on the day it was posted, because the file may change afterwards.
--
-- The same file runs on this computer (SQLite) and on Cloudflare D1. So: no BEGIN or COMMIT,
-- no PRAGMA, no numbers over 2^53, and a change of the tables is always a new file 0002_...
-- Times are seconds since 1970 (UTC), days are '2026-12-26'. NULL means "not known", never 0.

-- One row for every piece of work: writing a story, drawing a film.
CREATE TABLE jobs (
  id       INTEGER PRIMARY KEY,
  channel  TEXT NOT NULL,
  slug     TEXT NOT NULL,
  title    TEXT NOT NULL,
  state    TEXT NOT NULL CHECK (state IN ('waiting', 'doing', 'done', 'failed', 'stopped')),
  -- the order as JSON, enough to do it again after the studio was closed
  work     TEXT CHECK (work IS NULL OR json_valid(work)),
  -- how often somebody began with it: what breaks the studio is not begun for ever
  tries    INTEGER NOT NULL DEFAULT 0,
  error    TEXT NOT NULL DEFAULT '',
  seconds  REAL NOT NULL DEFAULT 0,
  -- the user took it off the page; for the statistics it stays
  hidden   INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
  added_at INTEGER NOT NULL DEFAULT (unixepoch()),
  ended_at INTEGER
) STRICT;

-- The steps of a job in their order: how far it is, and what takes how long.
CREATE TABLE job_steps (
  job_id  INTEGER NOT NULL REFERENCES jobs (id) ON DELETE CASCADE,
  place   INTEGER NOT NULL,
  name    TEXT NOT NULL,
  mark    TEXT NOT NULL CHECK (mark IN ('waiting', 'doing', 'done', 'failed')),
  note    TEXT NOT NULL DEFAULT '',
  seconds REAL NOT NULL DEFAULT 0,
  PRIMARY KEY (job_id, place)
) STRICT, WITHOUT ROWID;

-- One row for every place where a video was posted: the same film on YouTube and on TikTok is two.
CREATE TABLE posts (
  id         INTEGER PRIMARY KEY,
  channel    TEXT NOT NULL,
  slug       TEXT NOT NULL,
  -- 'youtube', 'tiktok'... The program knows the list, so a new platform needs no new table
  platform   TEXT NOT NULL,
  aspect     TEXT NOT NULL CHECK (aspect IN ('tall', 'wide')),
  language   TEXT NOT NULL DEFAULT 'en',
  link       TEXT NOT NULL DEFAULT '',
  -- the name the platform gave it, taken from the link: numbers find their post by it
  remote     TEXT,
  posted_on  TEXT NOT NULL CHECK (posted_on IS date(posted_on)),
  -- what it was like on that day, to see later what works
  title      TEXT NOT NULL,
  kind       TEXT NOT NULL DEFAULT '',
  style      TEXT NOT NULL DEFAULT '',
  voice      TEXT NOT NULL DEFAULT '',
  music      TEXT NOT NULL DEFAULT '',
  seconds    REAL,
  score      REAL,
  -- the fingerprint of the script the film was made from
  made_from  TEXT NOT NULL DEFAULT '',
  -- everything else about how it was told: {"opening": "question", "shape": "riddle"}
  told       TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(told)),
  added_at   INTEGER NOT NULL DEFAULT (unixepoch()),
  -- the video was moved to the trash: a new one with the same name does not get these posts
  removed_at INTEGER,
  UNIQUE (platform, remote)
) STRICT;

CREATE INDEX posts_video ON posts (channel, slug);

-- What a post had reached by the end of a day: totals, not what was new on that day. So a day can
-- be written twice without counting twice, and a day that is missing does no harm.
CREATE TABLE numbers (
  post_id   INTEGER NOT NULL REFERENCES posts (id) ON DELETE CASCADE,
  day       TEXT NOT NULL CHECK (day IS date(day)),
  views     INTEGER CHECK (views >= 0),
  likes     INTEGER CHECK (likes >= 0),
  comments  INTEGER CHECK (comments >= 0),
  shares    INTEGER CHECK (shares >= 0),
  -- people who follow because of it; can be less than none
  followers INTEGER,
  minutes   INTEGER CHECK (minutes >= 0),
  -- how much of it people watch, in percent; a Short that runs again has more than 100
  kept      REAL CHECK (kept >= 0),
  -- earned, in US cents
  cents     INTEGER CHECK (cents >= 0),
  PRIMARY KEY (post_id, day)
) STRICT, WITHOUT ROWID;

-- Every post with its newest numbers, and how many days it had been online by then.
CREATE VIEW results AS
SELECT p.*, n.day, CAST(julianday(n.day) - julianday(p.posted_on) AS INTEGER) AS days,
       n.views, n.likes, n.comments, n.shares, n.followers, n.minutes, n.kept, n.cents
FROM posts p
LEFT JOIN numbers n ON n.post_id = p.id AND n.day = (SELECT max(day) FROM numbers WHERE post_id = p.id);
