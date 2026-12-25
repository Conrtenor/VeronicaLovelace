<img src="docs/pictures/icon.png" width="128" align="right" alt="Veronica's icon: its pointer, an arrow of red glass whose white outline ends in two spirals, on sky blue">

# Veronica Lovelace

An assistant that lives on your Mac and does things in your apps when you ask. Veronica for short. Press
**fn+Enter**, say or type what you want, and watch its own pointer do it. Everything runs on your Mac. There is no account and no
cloud.

> "Scroll until you see the reviews" · "Turn on dark mode" · "Move Clara's lesson to the time she asks for in her mail"

![Veronica's pointer in three moments of a click, on light and dark screens. The tip leads, and the rest swings behind it](docs/pictures/flight.png)

**Version 0.1.1, beta.** It works well with everyday requests and with apps it was tuned on. In an app that it has never seen, it
finishes about 4 in 10 longer tasks at the first try. It may also do the wrong thing, so do not leave it alone with
anything that matters. All of it was only tried on one Mac so far (M4 Pro, 24 GB, macOS 27).

## What you need

- A Mac with Apple silicon and macOS 15. For voice and the best answers to questions: macOS 26 or newer
- 4.9 GB on the disk for the two models, one that works the screen and one that hears you. They take about 3.7 GB of memory
  while Veronica works, and 2.7 GB more if you speak to it, so 16 GB or more is best. One or two minutes after the last request
  they give most of that back
- [Homebrew](https://brew.sh), which gets llama.cpp, the program that runs the models

## Install

1. Download `Veronica-0.1.1.dmg` from the [release page](https://github.com/Conrtenor/VeronicaLovelace/releases), open it, and drag
   Veronica to Applications.
2. Get llama.cpp and the models, once, in the app Terminal. The second line asks first, and checks the files:

   ```bash
   brew install llama.cpp
   bash /Applications/Veronica.app/Contents/Resources/get-model.sh
   ```

3. Open Veronica. The first time macOS stops it, because the app was not sent to Apple to be checked. Press "Done", open **System
   Settings > Privacy & Security**, scroll down to the message about Veronica, and press **Open Anyway**. You only do this once.

macOS then asks for these permissions:

| Permission | What for | Without it |
|---|---|---|
| Accessibility | To read the names of buttons, and to click and type | Nothing works |
| Screen Recording | To look at buttons that have no name | It cannot find some of them |
| Microphone | To hear you | You type instead |

### Or build it yourself

For this you also need [Rust](https://rustup.rs) 1.98 or newer, and Xcode or its command line tools (`xcode-select --install`). macOS
does not stop an app that you built.

```bash
git clone https://github.com/Conrtenor/VeronicaLovelace.git
cd VeronicaLovelace/veronica
brew install llama.cpp       # runs the models
scripts/get-model.sh         # gets the models. It asks first, and checks the files
scripts/make-certificate.sh  # makes a certificate for this Mac, so that macOS remembers your permissions
scripts/make-app.sh          # builds dist/Veronica.app
```

## Use

- **fn+Enter** opens a small black pill to type in, in any app. Control+Option+Space does the same. Press Return and it
  is gone. Or just speak
- The red arrow in the menu bar is Veronica. When there is something to do it comes out as a pointer, and afterwards it
  goes back there. Bars beside it mean that it listens
- **Control+Escape stops it at once.** So does saying or typing "stop". Using your mouse or keyboard does not stop it
- A click on the arrow in the menu bar shows the permission modes, the languages, "Hey Veronica", staying on, answers out loud, and Quit

More of what you can say: [What Veronica can do](docs/what-it-can-do.md).

## What it may do

You choose in the menu bar how much it asks:

| Mode | |
|---|---|
| Ask before everything | Every click needs your yes |
| Ask before serious things | It asks before it sends, pays, deletes, installs and the like. This is how it starts |
| Never ask | It does not ask, except in the two cases below |

In every mode it asks before it sends a message, and before it changes something that does not look like what you said, such as a
line with another name. It never types in password fields, and never answers macOS when that asks you for a permission or a password. It knows serious buttons by their names, in English and Turkish. **In another language,
or when a name says nothing, it may miss one.**

## Privacy

- Your requests, your screen and your voice never leave your Mac. Veronica only talks to its own models, which only
  listen on this Mac and answer nobody else. The apps and websites it uses for you work as always
- It keeps a log in `~/Library/Application Support/Veronica`: what you asked for, what it heard you say then, what it did and the names of icons it has seen, also the text of messages. Only
  your user can read it, and you can delete it at any time. It hides lines that seem to hold a password. No pictures and no sound are kept
- The internet is only needed for the models, once, and for more languages, if you say yes to that. macOS gets those

## Remove it

Quit it with the arrow in the menu bar and delete `Veronica.app`. What else it has made:

- `~/Library/Application Support/Veronica`: the models, the log and the key of the models
- `~/Library/Caches/Veronica`: what the model has learned at the start, to wake up faster
- its permissions, in System Settings under Privacy & Security
- if you built it yourself, the certificate "Enchant Dev", in the app Keychain Access

If you added languages, macOS keeps those. llama.cpp goes with `brew uninstall llama.cpp`.

## Known limits

- Long tasks in apps it does not know: it often says that it did not find out how, and sometimes does only half
- Text on a web page could try to trick it. The questions before serious things are there for that too, but there is no
  complete protection. See [SECURITY.md](../SECURITY.md)
- Chrome and apps like Slack are hardly tested. Safari and Apple's own apps are
- Answers are in English. It cannot count or add up what is on a page

## More

- [What is new](CHANGELOG.md)
- [Contributing](../CONTRIBUTING.md): how the code is organised, and how to test it
- [Measurements](docs/measurements.md): everything that was tried, also what did not work

**Made with:** [Qwen3-ASR](https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF) by Qwen (Apache 2.0), which hears you, [MAI-UI-2B](https://huggingface.co/Tongyi-MAI/MAI-UI-2B) by Tongyi-MAI (Apache 2.0), in the
[format](https://huggingface.co/mradermacher/MAI-UI-2B-GGUF) made by mradermacher, and [llama.cpp](https://github.com/ggml-org/llama.cpp) (MIT).
What is built into the app has its licenses in [THIRD-PARTY.txt](THIRD-PARTY.txt).

## Contributors

- **Mert Kurhan:** the idea, the direction and the decisions
- **Claude**, the AI by Anthropic: the code, the tests and the guides, working with Mert

## License

Copyright 2026 Mert Kurhan.

It is under the [Apache License 2.0](../LICENSE): you may use, change and share it, also in products that you sell, if you keep the
license and the [notice](../NOTICE) with it. It comes without any warranty. The license does not cover the name Veronica
Lovelace.
