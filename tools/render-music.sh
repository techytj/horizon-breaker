#!/usr/bin/env bash
# Make the world songs the game ships with: compose every stem (src/music.rs), then store
# each as Ogg Vorbis in assets/music. Run it after changing a song. Needs ffmpeg with libvorbis.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p assets/music
# (a placeholder song set lets the game build the first time, before any songs exist)
for w in 1 2 3 4 5 6; do for s in calm tension danger; do [ -f assets/music/$w-$s.ogg ] || : > assets/music/$w-$s.ogg; done; done
cargo build --release --quiet
./target/release/horizon-breaker --render-music "$tmp"
for f in "$tmp"/*.wav; do
  ffmpeg -hide_banner -loglevel error -y -i "$f" -c:a libvorbis -q:a 6 "assets/music/$(basename "${f%.wav}").ogg"
done
du -ch assets/music/*.ogg | tail -1
