#!/bin/sh
# ./run.sh             opens the studio in the browser
# ./run.sh setup       gets the voice, the models and the music (once)
# ./run.sh ui          builds the web pages again
# ./run.sh test        proves the program and the videos, without an AI (docs/TESTING.md)
# ./run.sh try         opens a second studio at http://127.0.0.1:4177 to try something out: with your
#                      videos, but nothing in it changes yours; .try/ can be thrown away
# ./run.sh log         shows what the studio does, line by line (the files are in data/logs)
# ./run.sh <command>   everything else; ./run.sh help lists it
cd "$(dirname "$0")" || exit 1

pages() {
  # rustup knows WebAssembly; the rust of Homebrew does not
  (cd crates/ui && PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" trunk build --release "$@")
}
old() {
  [ ! -f crates/ui/dist/index.html ] ||
    [ -n "$(find crates/ui/src crates/ui/index.html crates/ui/style.css crates/api/src crates/domain/src -newer crates/ui/dist/index.html | head -1)" ]
}

# Films, pictures, packs and the cache are cloned: they share their place on the disk with the real ones until one
# of them changes, so this writes almost nothing. The database, the films and the settings are not in git.
try() {
  rm -rf .try && mkdir -p .try/data .try/crates/ui
  # new pages must not reach a studio that is open: its program is older than they are
  if old; then pages --dist "$PWD/.try/crates/ui/dist" || exit 1; else ln -s "$PWD/crates/ui/dist" .try/crates/ui/dist; fi
  for f in assets models docs example migrations tests setup.toml; do ln -s "$PWD/$f" ".try/$f"; done
  cp studio.toml .try/
  for f in packs output pictures .cache; do
    # without clones the films stay away: they are too large to copy
    [ ! -e "$f" ] || cp -cR "$f" .try/ 2>/dev/null || cp -R --reflink=always "$f" .try/ 2>/dev/null || { rm -rf ".try/$f"; [ "$f" != packs ] || cp -R packs .try/; }
  done
  [ ! -f data/studio.db ] || sqlite3 -readonly data/studio.db ".backup .try/data/studio.db" || exit 1
  # the jobs belong to the real one
  [ ! -f .try/data/studio.db ] || sqlite3 .try/data/studio.db "delete from job_steps; delete from jobs;" || exit 1
}

case "$1" in
  ui) pages; exit ;;
  try)
    cargo build -q --release -p studio && try && STUDIO_ROOT="$PWD/.try" exec ./target/release/studio serve --listen 127.0.0.1:4177 ;;
  log) exec tail -n 60 -F "data/logs/$(ls data/logs 2>/dev/null | tail -1)" ;;
  test) cargo test -q --release -p studio-domain -p studio-onnx -p voice-kokoro -p voice-supertonic -p studio-app -p studio-testkit -p studio-audio -p encoder-ffmpeg -p studio-sim -p studio-art3d -p studio-paint -p painter-sdcpp -p writer-server -p writer-claude -p studio-art -p ledger-sqlite -p studio-web -p studio || exit 1 ;;
  "") set -- serve --open ;;
esac
if [ "$1" = serve ] && old; then pages || exit 1; fi
[ -x target/release/studio ] || echo "Building the studio; the first time takes some minutes."
cargo build -q --release -p studio && exec ./target/release/studio "$@"
