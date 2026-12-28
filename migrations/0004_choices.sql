-- What somebody chooses under "Settings", "Plug-ins" belongs to one computer: another one may have no
-- graphics chip, no Claude Code or no Ollama. So these rows are like the jobs: they stay in the file of
-- this computer and never go to Cloudflare, where the table is empty.
--
-- The same rules as in 0001_start.sql: it also runs on Cloudflare D1.
CREATE TABLE choices (
  -- section and name as in studio.toml: 'plugins.writer'. Never a key
  name       TEXT PRIMARY KEY,
  value      TEXT NOT NULL CHECK (json_valid(value)),
  changed_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT, WITHOUT ROWID;

-- they were shared before
INSERT INTO choices (name, value, changed_at) SELECT id, value, changed_at FROM records WHERE what = 'setting';
DELETE FROM records WHERE what = 'setting';
