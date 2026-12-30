# Testing

The tests prove the output with code. They run without any AI, ask no network, cost no
tokens and give the same answer every time.

```sh
./run.sh test                      # everything: the Rust tests, then the cases
./run.sh try                       # a second studio with your videos, to try something out by hand
./run.sh test sticker              # the Rust tests, then only cases with this word in the name
./target/release/studio test looks # only the cases, once the studio is built
./target/release/studio test --accept   # take the new pictures as the right ones
```

`try` works in this folder, in `.try`: program, assets and models are the real ones, the films and the cache are
clones, the database is a copy. git keeps only the code, so nothing else would bring back a video that a
trial deleted. Do not copy the project somewhere else for this: that writes 270 to 500 MB every time.

All tests write up to 2 GB, most of it for programs that are built anew; at the end `./run.sh test` throws the
builds away that nothing uses any more, like `./run.sh clean`. While you work, test only the crate that you
change (`cargo test --release -p studio-domain`), and everything once before a merge.

The exit code is 1 when something fails.

## Rust tests: `crates/testkit`

A studio made of fakes: a voice that gives every word the same time, a writer with prepared
answers, articles from `tests/articles`, an encoder that counts frames. The art engine, the
sound mixer and the packs are the real ones. Every test works in a temporary folder.

They go the whole way: idea, facts, draft, second reading, hints, script, storyboard, frames,
files, subtitles in another language; also with a writer that invents, talks nonsense, breaks
or is stopped at any moment. The voice that records while the story is written, the files that are
made side by side, the last hand of the editor, a video that goes to the trash and comes back, and
the archive of channels and styles have tests of their own, and so has the database: two people who
save the same video, topics, text files in and out. Films and pictures of the tests are in a store
that has no paths, as a bucket has none, so code that goes past the port `Files` finds nothing;
`files.rs` holds the promises that every plug-in for files must keep. Every script in `example` is
read, printed, checked and timed as well. The database of the tests is in memory; yours is never touched.

`plugins/ledger-sqlite/tests/promises` holds the promises that every database must keep. The file keeps them,
and so does D1, against a small imitation of Cloudflare's server; there two computers also share, lose the
internet and miss changes. Against the real Cloudflare, with a database that may be emptied:
`STUDIO_D1_TEST=<account>/<database> STUDIO_D1_KEY=... cargo test --release -p ledger-d1 -- --ignored`.

`tales.rs` tests invented stories: nothing is looked up or checked, a missing article or a broken
network does not stop them, the description says that they are invented, and a story that must be
true is as strict as before.

The physics is tested against the formulas of the textbook, and the data of every world against
itself: gravity, size and escape speed must fit together. The 3D engine is tested with real
pictures: the same moment is the same picture from every thread, and the other styles are
untouched. Its pictures are not compared with stored ones, because every graphics chip rounds a
little differently; without a graphics chip these tests are skipped.

A painted film is tested with a painter that needs no model: pictures are painted once, only what
changed is painted again, a stopped painting goes on where it was, and every video keeps its own
pictures. Its people move too, in a black, a red and a white drawing. With the real model:
`cargo test --release -p painter-sdcpp -- --ignored`.

The loops that correct a video have tests of their own: every reason to stop, a writer that
never learns, a correction that brings a new mistake. All short scripts are corrected twice:
the first time must not make anything worse or change a word, the second must find nothing.

```rust
let k = Kit::written_by(ScriptedWriter::good(ARTICLES, NARRATION).on(ask::CHECK, "3 | a secret plan"))?;
```

An answer belongs to every question that has all its words. When a prompt changes, only the
list `ask` in `writer.rs` may need new words. A question nobody expected fails the test.

## Cases: `tests/cases/*.toml`

A case is a script and what must be true for its video:

```toml
script = "tests/scripts/emu-war.txt"   # .vs, or .txt that the rules put on stage
shows = ["THE BIRDS WON", "20,000"]    # must stand in the picture
pictures = [1.5, "20 wide"]            # must look like tests/golden
```

Always checked: no error in the script, every word in the captions, in order and without
overlap, and nothing in the review that says FIX. More fields, all with a default:

| Field | Means | Default |
|---|---|---|
| `seconds` | length from, to | what the platforms pay for: 61 to 180 |
| `words_per_second` | pace from, to | 1.7 to 3.3 |
| `score` | smallest score of the review | 80 |
| `scenes` | 9, or [6, 12] | any |
| `says` | words that must be said | |
| `allow` | checks that may say FIX, as ["hook"] | |
| `kind`, `style` | for plain text; another look | story; as the script says |
| `styles` | draws the pictures in each of these; ["all"] | |

**Golden pictures** guard the looks. A new style in `packs/styles` gets its pictures with
`studio test looks --accept`. When a picture is different, the table says how much and where,
and `output/test/` shows old, new and difference side by side. If the change was wanted, take
it with `--accept` and look at the pictures in the commit. Every picture is drawn twice, the
second time by a new art engine in another order: both must be the same, bit by bit.

## What is not covered

- The plug-ins themselves: Ollama, Claude, Kokoro, Whisper, Wikipedia, Commons, FFmpeg, the painter.
  *Plug-ins* in the browser has a test button for them.
- Whether a story is good, a joke works or a voice sounds natural. Watch it once. Tested is only that
  a mood changes the curves of the voice as it should, and that a model is cut in the right place.
- Very weak changes of a look: a tenth less grain or glow is not noticed.
- The web pages and the server, except the list of jobs and the database.
- A finished file: `studio check` measures it.
