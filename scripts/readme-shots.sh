#!/usr/bin/env bash
# Rebuilds the README pictures: demo screenshots, each framed in a MacBook.
# Needs a release demo build (cargo build --release --features demo) and xvfb.
#   scripts/readme-shots.sh [out-dir]
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-docs/readme}"
bin="${ZEUS_BIN:-./target/release/zeus}"
raw="$(mktemp -d)"
mkdir -p "$out"

# name | --demo-page flags
shots=(
  "chat-dark|chat,zeus,mode-dark,loaded"
  "chat-light|chat,zeus,mode-light,loaded"
  "chat-dracula|chat,dracula,mode-dark,loaded"
  "chat-catppuccin|chat,catppuccin,mode-dark,loaded"
  "chat-nord|chat,nord,mode-dark,loaded"
  "chat-messages|chat,messages,mode-dark,loaded"
  "doodles|chat,zeus,mode-light,loaded,doodles-accent,doodle-style-travel,doodle-intensity-200"
  "composer|chat,zeus,mode-dark,loaded,composer-tools"
  "reactions|chat,zeus,mode-dark,loaded,reactions"
  "pdf|chat,catppuccin,mode-dark,loaded,pdf"
  "chat-search|chat,zeus,mode-light,loaded,chat-search"
  "settings-appearance|settings,zeus,mode-dark,section-0"
  "settings-chats|settings,zeus,mode-light,section-1"
  "settings-notifications|settings,dracula,mode-dark,section-2"
  "settings-camera|camera-settings,zeus,mode-dark"
  "settings-app-icon|zeus,mode-light,settings-search=App icon"
)

for entry in "${shots[@]}"; do
  name="${entry%%|*}"; page="${entry#*|}"
  xvfb-run -a -s "-screen 0 1600x1000x24" \
    "$bin" --demo-size 1600x1000 --demo-shot "$raw/$name.png" --demo-page "$page"
  bg=dark; [[ "$page" == *mode-light* ]] && bg=light
  python3 -I scripts/macbook-mockup.py "$raw/$name.png" "$out/$name.png" --bg "$bg"
done
# The README's banner, feature cards, theme grid and bento come from
# scripts/readme-art/art.html, rendered with Playwright (Node) over raw shots.
art=(
  "dark|chat,zeus,mode-dark,loaded" "light|chat,zeus,mode-light,loaded"
  "dracula|chat,dracula,mode-dark,loaded" "catppuccin|chat,catppuccin,mode-dark,loaded"
  "nord|chat,nord,mode-dark,loaded"
  "doodles|chat,zeus,mode-light,loaded,doodles-accent,doodle-style-travel,doodle-intensity-200"
  "call|call-group-video,zeus,mode-dark" "pdf|chat,catppuccin,mode-dark,loaded,pdf"
  "search|chat,zeus,mode-light,loaded,chat-search" "settings|settings,zeus,mode-dark,section-0"
  "info|chat,zeus,mode-dark,loaded,info"
)
mkdir -p "$raw/art"
for entry in "${art[@]}"; do
  xvfb-run -a -s "-screen 0 1600x1000x24" \
    "$bin" --demo-size 1600x1000 --demo-shot "$raw/art/${entry%%|*}.png" --demo-page "${entry#*|}"
done
node scripts/readme-art/render.js "$raw/art" "$out"
# The artwork is mostly flat colour; pngquant (if installed) cuts it to a quarter.
if command -v pngquant >/dev/null; then
  pngquant --quality 80-95 --speed 1 --force --ext .png "$out"/art-*.png
fi
rm -rf "$raw"
