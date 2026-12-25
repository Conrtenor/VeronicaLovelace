#!/bin/bash
# Gets Veronica's two models from Hugging Face, once, 4.9 GB together:
#   MAI-UI-2B by Tongyi-MAI (Apache 2.0), which works the screen. In the format of llama.cpp made by mradermacher, 2.3 GB.
#   Qwen3-ASR 1.7B by Qwen (Apache 2.0), which hears your requests. In the format of llama.cpp made by ggml-org, 2.5 GB. Veronica
#   works without it, but understands your voice less well.
# It asks before it downloads anything, goes on where it stopped, and uses a file only if it is exactly the one that
# Veronica was tested with. Nothing about you is sent.
#
#     scripts/get-model.sh          asks first
#     scripts/get-model.sh --yes    does not ask
set -euo pipefail
home="${VERONICA_MODEL_SOURCE:-https://huggingface.co}"
place="${VERONICA_MODELS:-$HOME/Library/Application Support/Veronica/models}"
worker="mai-ui-2b mradermacher/MAI-UI-2B-GGUF/resolve/d5225b4924a14ac6d919fcf8c2673e7be6aef62c"
ears="qwen3-asr-1.7b ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/3b2c29585c2180452ccb14d3b6b58127f352400d"
files=(
  "$worker MAI-UI-2B.Q8_0.gguf 957cdf72613d43fe3a4d38daca566ac54a019cb17535bc0ad39beda5f17b9e9e"
  "$worker MAI-UI-2B.mmproj-Q8_0.gguf abeaacca571eeaf59ff193d3485025d0e532cd9c04501ef6779a685182fe561e"
  "$ears Qwen3-ASR-1.7B-Q8_0.gguf cd5f5ce9d7c9c03ff47d54d7f2726e63a39e61e3001640c5d08b6e4d3aed1e6d"
  "$ears mmproj-Qwen3-ASR-1.7B-Q8_0.gguf 24eaf9a96fa94fe36ed0c1de68d44cccdb3f2229ee614e5b1b5bab951bc37883"
)

is_right() { [[ "$(shasum -a 256 "$1" | cut -d ' ' -f 1)" == "$2" ]]; }

missing=()
for file in "${files[@]}"; do
  read -r folder source name sum <<<"$file"
  if [[ -f "$place/$folder/$name" ]] && is_right "$place/$folder/$name" "$sum"; then
    echo "$name is there already."
  else
    missing+=("$file")
  fi
done
if [[ ${#missing[@]} -eq 0 ]]; then
  echo "Veronica has its models. Nothing to do."
  exit 0
fi

echo "This downloads ${#missing[@]} of 4 files (4.9 GB for all)"
echo "  from $home"
echo "  to   $place"
if [[ "${1:-}" != "--yes" ]]; then
  read -r -p "Go on? [y/N] " answer || answer=
  [[ "$answer" == [yY]* ]] || { echo "Nothing was downloaded."; exit 1; }
fi

for file in "${missing[@]}"; do
  read -r folder source name sum <<<"$file"
  mkdir -p "$place/$folder"
  part="$place/$folder/$name.part"
  # A whole file whose last step was interrupted needs no second download.
  if ! { [[ -f "$part" ]] && is_right "$part" "$sum"; }; then
    curl --fail --location --continue-at - --output "$part" "$home/$source/$name"
  fi
  if ! is_right "$part" "$sum"; then
    rm -f "$part"
    echo "$name is not the file that Veronica was tested with, so it was deleted. Try again later." >&2
    exit 1
  fi
  mv "$part" "$place/$folder/$name"
done
echo "Done. Veronica has its models."
