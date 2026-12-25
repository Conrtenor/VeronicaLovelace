#!/bin/bash
# Writes THIRD-PARTY.txt: the licences of everything that is built into Veronica.app. Run it after the parts in Cargo.lock change.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo metadata --format-version 1 --locked --filter-platform aarch64-apple-darwin | python3 -c '
import collections, json, os, sys
data = json.load(sys.stdin)
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
# Only what ends up in the app, not what is for tests or for building.
todo, used = [i for i, p in packages.items() if p["name"] == "enchant-mac"], set()
while todo:
    one = todo.pop()
    if one in used: continue
    used.add(one)
    todo += [d["pkg"] for d in nodes[one]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
texts, bare = collections.defaultdict(list), []
for p in sorted((packages[i] for i in used if packages[i]["source"]), key=lambda p: (p["name"], p["version"])):
    name, folder = p["name"] + " " + p["version"], os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(folder) if f.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")) and os.path.isfile(os.path.join(folder, f)))
    # Where there is a choice, one text is enough.
    mit = [f for f in files if "MIT" in f.upper()]
    others = [f for f in files if "APACHE" not in f.upper()]
    for f in mit[:1] + [f for f in files if "NOTICE" in f.upper() or "COPYRIGHT" in f.upper()] if mit else others or files:
        texts[open(os.path.join(folder, f), encoding="utf-8").read().strip()].append(name)
    if not files: bare.append((name, p["license"], p["repository"] or ""))
line = "=" * 100
print("Veronica.app has these works of others in it. Thank you to everyone who made them.\n")
print("The Rust standard library, by The Rust Project Developers (https://www.rust-lang.org), is used under the Apache License 2.0.\n")
print("These come without a text of their own. Those that offer the Apache License 2.0 are used under it: see LICENSE. The others")
print("are under the MIT License, with the text below and the copyright of their authors:\n")
for name, license, home in bare: print(f"  {name}  ({license})  {home}")
print("""
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject
to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR
ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH
THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.""")
for text, names in texts.items(): print("\n" + line + "\n" + ", ".join(names) + "\n" + line + "\n\n" + text)
' > THIRD-PARTY.txt
echo "Wrote THIRD-PARTY.txt"
