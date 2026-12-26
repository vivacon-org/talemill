-- From here on the database is the one place for everything that people make in the studio:
-- channels, topics, videos as text, subtitles, choices, and who did what. There is no second copy
-- in files. Films, sound and real pictures are too big for it; they stay on the disk of the studio
-- and can be made or fetched again.
--
-- The same rules as in 0001_start.sql: it also runs on Cloudflare D1.

-- One row for each way of telling: UNIQUE (kind) is the rule "one way, one channel".
CREATE TABLE channels (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  -- the way of telling, as in packs/kinds: 'story', 'quiz', 'chat'...
  kind       TEXT NOT NULL UNIQUE,
  -- everything else about it as JSON: voice, look, tone, music (crates/domain/src/channel.rs)
  settings   TEXT NOT NULL CHECK (json_valid(settings)),
  added_at   INTEGER NOT NULL DEFAULT (unixepoch()),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

-- The videos as text (docs/SCRIPT-FORMAT.md). The films are made from this.
CREATE TABLE videos (
  id         INTEGER PRIMARY KEY,
  channel    TEXT NOT NULL REFERENCES channels (id) ON DELETE CASCADE,
  -- its name in addresses and folders
  slug       TEXT NOT NULL,
  title      TEXT NOT NULL DEFAULT '',
  script     TEXT NOT NULL,
  -- goes up with every change: who saves says which version they saw
  version    INTEGER NOT NULL DEFAULT 1,
  added_at   INTEGER NOT NULL DEFAULT (unixepoch()),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch()),
  -- in the trash since then
  removed_at INTEGER
) STRICT;

-- in the trash there may be several with the same name
CREATE UNIQUE INDEX videos_name ON videos (channel, slug) WHERE removed_at IS NULL;

-- A video in another language: the lines as JSON (crates/domain/src/subtitle.rs, Track).
CREATE TABLE subtitles (
  video_id   INTEGER NOT NULL REFERENCES videos (id) ON DELETE CASCADE,
  language   TEXT NOT NULL,
  track      TEXT NOT NULL CHECK (json_valid(track)),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch()),
  PRIMARY KEY (video_id, language)
) STRICT, WITHOUT ROWID;

-- What was found out about a video, as JSON: 'made' (from which script the films were made, and
-- how good they are), 'warnings', 'improved', 'viewer' (is it boring?), 'writer' (how long it took).
CREATE TABLE notes (
  video_id   INTEGER NOT NULL REFERENCES videos (id) ON DELETE CASCADE,
  name       TEXT NOT NULL,
  value      TEXT NOT NULL CHECK (json_valid(value)),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch()),
  PRIMARY KEY (video_id, name)
) STRICT, WITHOUT ROWID;

-- What a video could be about, and the spirit to tell it in. A topic belongs to a way of telling,
-- not to a channel, so it survives when channels come and go.
CREATE TABLE topics (
  id         INTEGER PRIMARY KEY,
  kind       TEXT NOT NULL,
  topic      TEXT NOT NULL,
  hook       TEXT NOT NULL DEFAULT '',
  spirit     TEXT NOT NULL DEFAULT '',
  -- who brought it: the name of a channel that is gone, 'found', 'team', 'research'
  origin     TEXT NOT NULL DEFAULT '',
  -- for the people of this country, as 'AU'; '' = everybody
  country    TEXT NOT NULL DEFAULT '',
  state      TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'made', 'dropped')),
  -- 'channel/video', when it was made
  video      TEXT NOT NULL DEFAULT '',
  -- the script, when it was a video once: it can be made again without a writer
  script     TEXT NOT NULL DEFAULT '',
  added_at   INTEGER NOT NULL DEFAULT (unixepoch()),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch()),
  UNIQUE (kind, topic)
) STRICT;

-- Channels that were removed: enough to begin them again one day. Never a film.
CREATE TABLE past_channels (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  kind       TEXT NOT NULL,
  about      TEXT NOT NULL DEFAULT '',
  -- how it talked
  spirit     TEXT NOT NULL DEFAULT '',
  settings   TEXT NOT NULL CHECK (json_valid(settings)),
  videos     INTEGER NOT NULL DEFAULT 0,
  removed_on TEXT NOT NULL CHECK (removed_on IS date(removed_on)),
  why        TEXT NOT NULL DEFAULT ''
) STRICT;

-- Small things, each a name and a value as JSON: 'style' (own looks), 'picture' (who made a real
-- picture), 'setting' (what the page Plug-ins says; never a key), 'away-channels', 'away-styles'.
CREATE TABLE records (
  what       TEXT NOT NULL,
  id         TEXT NOT NULL,
  value      TEXT NOT NULL CHECK (json_valid(value)),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch()),
  PRIMARY KEY (what, id)
) STRICT, WITHOUT ROWID;

-- Who did what. The same again within half an hour is counted in "times".
CREATE TABLE deeds (
  id      INTEGER PRIMARY KEY,
  at      INTEGER NOT NULL DEFAULT (unixepoch()),
  who     TEXT NOT NULL DEFAULT '',
  what    TEXT NOT NULL,
  channel TEXT NOT NULL DEFAULT '',
  thing   TEXT NOT NULL DEFAULT '',
  times   INTEGER NOT NULL DEFAULT 1
) STRICT;
