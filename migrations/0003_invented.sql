-- A topic can be a story that is made up: superpowers, visitors from space. Then nobody looks for
-- an article about it, and the video says openly that it is invented.
--
-- The same rules as in 0001_start.sql: it also runs on Cloudflare D1.
ALTER TABLE topics ADD COLUMN invented INTEGER NOT NULL DEFAULT 0 CHECK (invented IN (0, 1));
