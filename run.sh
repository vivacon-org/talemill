#!/bin/sh
# ./run.sh             opens the studio in the browser
# ./run.sh setup       gets the voice, the models and the music (once)
# ./run.sh ui          builds the web pages again
# ./run.sh test        proves the program and the videos, without an AI (docs/TESTING.md)
# ./run.sh try         opens a second studio at http://127.0.0.1:4177 to try something out: with your
#                      videos, but nothing in it changes yours; .try/ can be thrown away
# ./run.sh clean       throws away old builds; nothing has to be built again (the tests do it too)
# ./run.sh database    says how much is in the shared database; "database d1" asks for a new key (docs/DATABASE.md)
# ./run.sh log         shows what the studio does, line by line (the files are in data/logs)
# ./run.sh <command>   everything else; ./run.sh help lists it
# On Windows type .\run instead of ./run.sh
cd "$(dirname "$0")" || exit 1

case "$(uname -s)" in
  MINGW* | MSYS*)
    windows=1
    # their installers do not always tell where they are
    PATH="$PATH:/c/Program Files/CMake/bin"
    [ -n "$LIBCLANG_PATH" ] || [ ! -d "/c/Program Files/LLVM/bin" ] || export LIBCLANG_PATH='C:\Program Files\LLVM\bin' ;;
esac

# Before the first build: names everything that is not installed, not only the first of it.
tools() {
  missing=
  for t in cargo trunk ffmpeg cmake; do command -v $t > /dev/null || missing="$missing $t"; done
  [ -z "$missing" ] || { echo "Not installed yet:$missing. README.md, \"Set up\", says how to get it. Then open a new window."; exit 1; }
}

# for the pages: rustup knows WebAssembly; the rust of Homebrew does not
wasm() {
  (cd crates/ui && PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" && "$@")
}
pages() {
  wasm trunk build --release "$@"
}
old() {
  [ ! -f crates/ui/dist/index.html ] ||
    [ -n "$(find crates/ui/src crates/ui/index.html crates/ui/style.css crates/ui/Trunk.toml crates/api/src crates/domain/src -newer crates/ui/dist/index.html | head -1)" ]
}

# Films, pictures, packs and the cache are cloned: they share their place on the disk with the real ones until one
# of them changes, so this writes almost nothing. The database, the films and the settings are not in git.
try() {
  [ -z "$windows" ] || { echo "This needs a Mac or Linux: Windows cannot copy the films without taking their room again."; exit 1; }
  rm -rf .try && mkdir -p .try/data .try/crates/ui
  # new pages must not reach a studio that is open: its program is older than they are
  if old; then pages --dist "$PWD/.try/crates/ui/dist" || exit 1; else ln -s "$PWD/crates/ui/dist" .try/crates/ui/dist; fi
  for f in assets models docs example migrations tests setup.toml; do ln -s "$PWD/$f" ".try/$f"; done
  # it plays with a copy, never with the database of the team
  sed 's/^ledger = "d1"/ledger = "sqlite"/' studio.toml > .try/studio.toml
  for f in packs output pictures .cache; do
    # without clones the films stay away: they are too large to copy
    [ ! -e "$f" ] || cp -cR "$f" .try/ 2>/dev/null || cp -R --reflink=always "$f" .try/ 2>/dev/null || { rm -rf ".try/$f"; [ "$f" != packs ] || cp -R packs .try/; }
  done
  [ ! -f data/studio.db ] || sqlite3 -readonly data/studio.db ".backup .try/data/studio.db" || exit 1
  # the jobs belong to the real one
  [ ! -f .try/data/studio.db ] || sqlite3 .try/data/studio.db "delete from job_steps; delete from jobs;" || exit 1
}

TESTED="-p studio-basics -p studio-net -p studio-domain -p studio-onnx -p voice-kokoro -p voice-vieneu -p asr-whisper -p studio-app -p studio-testkit -p studio-audio -p encoder-ffmpeg -p studio-sim -p studio-art3d -p studio-paint -p painter-sdcpp -p writer-server -p writer-claude -p studio-art -p ledger-sqlite -p ledger-d1 -p studio-web -p studio"

# Cargo keeps every version that it ever built: 13 GB after three days. What the studio, its tests and
# its pages are made of today stays, so nothing has to be built again.
tidy() {
  used=target/used.json
  cargo build -q --release -p studio --message-format=json > $used &&
    cargo test -q --release $TESTED --no-run --message-format=json >> $used && only target/release/build
  [ ! -d crates/ui/target ] || { wasm cargo build -q --release --target wasm32-unknown-unknown --message-format=json > $used &&
    only crates/ui/target/release/build && only crates/ui/target/wasm32-unknown-unknown/release/build; }
  # what a second build of the same crate starts from; without it that build only takes longer once
  [ ! -d target/release/incremental ] || find target/release/incremental -mindepth 1 -maxdepth 1 -mtime +3 -exec rm -rf {} +
  rm -f $used target/keep.txt
}
# In this folder only the parts stay that Cargo has just named.
only() {
  grep -o "$1/[^/\"]*/[^/\"]*" $used > target/keep.txt || return 1
  # of a finished program it names only the copy outside: inside, the three newest stay
  ls -d "$1"/*/*/fingerprint/*.json | grep -E '/(bin|example)-[^/]*$' | sed -E 's|/[^/]*(/fingerprint/[^/]*)$|/*\1|' | sort -u |
    while read -r p; do ls -t $p | head -3; done | sed 's|/fingerprint/.*||' >> target/keep.txt
  for d in "$1"/*/*/fingerprint; do echo "${d%/fingerprint}"; done | grep -vxF -f target/keep.txt | while read -r d; do rm -rf "$d"; done
}

case "$1" in
  ui) pages; exit ;;
  try)
    cargo build -q --release -p studio && try && STUDIO_ROOT="$PWD/.try" exec ./target/release/studio serve --listen 127.0.0.1:4177 ;;
  log) exec tail -n 60 -F "data/logs/$(ls data/logs 2>/dev/null | tail -1)" ;;
  test) cargo test -q --release $TESTED || exit 1; tidy ;;
  clean)
    rm -rf target/debug crates/ui/target/debug crates/ui/target/wasm32-unknown-unknown/debug
    tidy && du -sh target crates/ui/target; exit ;;
  "") set -- serve --open ;;
esac
[ -x target/release/studio ] || tools
if [ "$1" = serve ] && old; then pages || exit 1; fi
[ -x target/release/studio ] || echo "Building the studio; the first time takes some minutes."
cargo build -q --release -p studio && exec ./target/release/studio "$@"
