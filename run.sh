#!/bin/sh
# ./run.sh             opens the studio in the browser
# ./run.sh setup       gets the voice, the models and the music (once)
# ./run.sh ui          builds the web pages again
# ./run.sh test        proves the program and the videos, without an AI (docs/TESTING.md)
# ./run.sh log         shows what the studio does, line by line (the files are in data/logs)
# ./run.sh <command>   everything else; ./run.sh help lists it
cd "$(dirname "$0")" || exit 1

pages() {
  # rustup knows WebAssembly; the rust of Homebrew does not
  (cd crates/ui && PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" trunk build --release)
}
old() {
  [ ! -f crates/ui/dist/index.html ] ||
    [ -n "$(find crates/ui/src crates/ui/index.html crates/ui/style.css crates/api/src crates/domain/src -newer crates/ui/dist/index.html | head -1)" ]
}

case "$1" in
  ui) pages; exit ;;
  log) exec tail -n 60 -F "data/logs/$(ls data/logs 2>/dev/null | tail -1)" ;;
  test) cargo test -q --release -p studio-domain -p studio-onnx -p voice-kokoro -p studio-app -p studio-testkit -p studio-audio -p encoder-ffmpeg -p studio-sim -p studio-art3d -p studio-paint -p painter-sdcpp -p writer-server -p ledger-sqlite -p studio-web -p studio || exit 1 ;;
  "") set -- serve --open ;;
esac
if [ "$1" = serve ] && old; then pages || exit 1; fi
[ -x target/release/studio ] || echo "Building the studio; the first time takes some minutes."
cargo build -q --release -p studio && exec ./target/release/studio "$@"
