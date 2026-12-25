#!/bin/bash
# Starts Veronica's model, MAI-UI-2B, on this machine only. Veronica.app does this by itself.
# It remembers eight conversations at once (-np 8): the list of names, the picture, the check, how to
# split requests, the commands in menus, the check for those, what can be filled in, and other languages. They share room
# for 16,384 tokens (-kvu), which is enough for very full screens, and each can have up to 5,120 of them.
# A room of its own for each took 2.1 GB more, and most of that was empty.
# What it remembers is kept in a compact form (-ctk, -ctv): 0.8 GB less, with the same answers and speed. With a room for
# 12,288 tokens it would be 0.2 GB less again, but three very full screens at once ended in an error.
# After a minute without work it sleeps (--sleep-idle-seconds): 0.2 instead of 1.6 GB. Veronica wakes it
# when the bar opens, in half a second. Its lessons, the same for everybody, wait in files (--slot-save-path).
# It keeps no older ones (--cache-ram 0). That cache grows to 8 GB, and did not make it faster.
# Its answers are mostly names from the list, so it guesses the rest of a name instead of spelling it
# out (--spec-type). The answers stay the same and come in nearly half the time.
set -euo pipefail
# An app does not know where Homebrew puts its programs.
export PATH="$PATH:${VERONICA_PROGRAMS:-/opt/homebrew/bin:/usr/local/bin}"
# Veronica explains these two in the bar (live.rs), so the numbers belong together.
if ! command -v llama-server >/dev/null; then
  echo "llama-server is missing. Install it with: brew install llama.cpp" >&2
  exit 3
fi

# The model is where get-model.sh puts it, or in models/ of the source: beside scripts/, or beside dist/ if this is the
# copy inside of Veronica.app.
here=$(cd "$(dirname "$0")" && pwd)
model=MAI-UI-2B.Q8_0.gguf
eyes=MAI-UI-2B.mmproj-Q8_0.gguf
found=
for place in "${VERONICA_MODELS:-$HOME/Library/Application Support/Veronica/models}" "$here/../models" "$here/../../../../models"; do
  if [[ -f "$place/mai-ui-2b/$model" && -f "$place/mai-ui-2b/$eyes" ]]; then
    found="$place/mai-ui-2b"
    break
  fi
done
if [[ -z "$found" ]]; then
  echo "The model is not here yet. Get it with scripts/get-model.sh" >&2
  exit 4
fi
cd "$found"
lessons="$HOME/Library/Caches/Veronica/"
mkdir -p "$lessons"
# Websites in the browser can reach programs on this machine. Only who knows this key gets an answer, and only you can
# read it. Veronica finds it in the same place.
own="$HOME/Library/Application Support/Veronica"
key="$own/model.key"
if [[ ! -s "$key" ]]; then
  (umask 077 && mkdir -p "$own" && openssl rand -hex 32 > "$key")
fi
exec llama-server --host 127.0.0.1 --port 18080 \
  -m "$model" --mmproj "$eyes" \
  -np 8 -kvu -c 16384 -ctk q8_0 -ctv q8_0 --kv-unified-per-slot 5120 --sleep-idle-seconds "${SLEEP_AFTER:-60}" \
  --slot-save-path "$lessons" --cache-ram 0 --jinja --api-key-file "$key" \
  --spec-type ngram-simple --spec-ngram-simple-size-n 2 --spec-ngram-simple-size-m 6
