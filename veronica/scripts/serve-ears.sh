#!/bin/bash
# Starts the model that hears your requests again, Qwen3-ASR 1.7B, on this machine only. Veronica.app does this by itself.
# Without it Veronica has to rely on what macOS heard, which gets more words wrong in a room with some noise.
# It answers in two languages at once (-np 2), in a quarter of a second. After two minutes without work it sleeps. Veronica
# wakes it when the bar opens, which takes half a second.
set -euo pipefail
# An app does not know where Homebrew puts its programs.
export PATH="$PATH:${VERONICA_PROGRAMS:-/opt/homebrew/bin:/usr/local/bin}"
command -v llama-server >/dev/null || exit 3

# In the same places as the model of serve-model.sh.
here=$(cd "$(dirname "$0")" && pwd)
model=Qwen3-ASR-1.7B-Q8_0.gguf
ears=mmproj-Qwen3-ASR-1.7B-Q8_0.gguf
found=
for place in "${VERONICA_MODELS:-$HOME/Library/Application Support/Veronica/models}" "$here/../models" "$here/../../../../models"; do
  if [[ -f "$place/qwen3-asr-1.7b/$model" && -f "$place/qwen3-asr-1.7b/$ears" ]]; then
    found="$place/qwen3-asr-1.7b"
    break
  fi
done
if [[ -z "$found" ]]; then
  echo "The model for hearing is not here yet. Get it with scripts/get-model.sh" >&2
  exit 4
fi
cd "$found"
# serve-model.sh makes this key. Without it every website in the browser could ask what you said.
key="$HOME/Library/Application Support/Veronica/model.key"
exec llama-server --host 127.0.0.1 --port 18084 -m "$model" --mmproj "$ears" \
  -np 2 -c 2048 -ctk q8_0 -ctv q8_0 -b 512 -ub 512 --cache-ram 0 --sleep-idle-seconds "${SLEEP_AFTER:-120}" \
  --api-key-file "$key"
