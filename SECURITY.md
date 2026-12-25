# Security

Veronica can click and type in every app, so mistakes in it matter.

**To report a problem**, please use "Report a vulnerability" on the Security page of this repository, not a public issue.

## What protects you

- The model only suggests. Every action goes through one place (`veronica/crates/enchant-core/src/safety`) that allows it, asks you or refuses
- Before it sends a message, or changes something that does not look like what you said, it asks, in every mode. Before paying, deleting, installing and changes to permissions it asks unless you
  chose "Never ask"
- It never types in password fields and never answers macOS's own questions
- Its model listens on `127.0.0.1` only and answers nobody without a key, so no website can ask it. The key is in a file that only you can read
- Control+Escape stops it at any time

## What does not

- **Text on the screen can mislead it.** A page can call a button "Continue" that buys something. Veronica goes by the name of a button
- Serious buttons are recognised by a list of English and Turkish words
- A program that runs as you can read the log and the key
- "Never ask" means that. Use it only for things you could undo
