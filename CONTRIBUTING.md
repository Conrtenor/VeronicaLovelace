# Contributing

Thank you for looking at this. Bugs, and requests that Veronica got wrong, help the most. Please say what you asked for, in which
app, and what it did instead. **Look through a log before you share it:** it holds what you asked for and the text of messages.

## Changing something

1. Write a test that fails, then the code. Tests need no screen, no model and no network
2. If it changes what the model is asked, run the benchmarks below, before and after. Changes that help one app often hurt another
3. Before you send it, in `veronica/`: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

A request that ends in "I could not do it" is fine. One that changes the wrong thing is not.

What you send in is under the same license as the rest, the [Apache License 2.0](LICENSE).

## Folders

```
veronica/               Veronica, the assistant: all that makes the app. Commands are run from here
  crates/
    enchant-core/       everything that decides, the same on every system
      action.rs         the list of things the assistant can do
      hearing.rs        what your words mean at that moment: a request, "stop", "yes" or nothing at all
      view.rs           the shared view of the screen that everything reads from
      models/           talking to the local models
        splitter.rs     splits a request into steps
        matcher.rs      first: takes what you name word for word, without a model
        picker.rs       else: a model picks something from the shared view
        planner.rs      the plan for a long task. A model writes it, and code corrects it
        looker.rs       names buttons that have no name, and finds things in a picture
        sorter.rs       is it a question or something to do? Decided by its words, without a model
        page.rs         the whole page as text, also what is below the edge of the window
        answerer.rs     what the reader is asked, and the check of what it says
        reader.rs       talks to the reader, which is a program of its own
        topics.rs       what pages are usually called: delivery is behind "Shipping"
        sites.rs        websites by name, and where their messages and other places are. A list written by hand
        spots.rs        places like "messages" or "orders": what they are called, and where a link to them leads
        order.rs        "the first one", "the second video": counted on the page, not guessed
        messages.rs     who gets what, and where chat, field and "Send" are. No model decides that
        scrolling.rs    what "scroll slowly up in the chat until you see the cake" asks for
        beyond.rs       what is out of sight, which part of a window scrolls, and which thing you mean
        typos.rs        how far a word is from the one that was meant: "burk" and "burak"
      safety/           permissions and stopping
      task/             carrying out a request, and the log
        agent.rs        one step: finds the thing, asks if it has to, and acts. The only place that acts
        long/           tasks over several pages
          sight.rs      a window as rows, headings and things to use
          finding.rs    finds the line you mean in the lists of an app
          doing.rs      finds the way, fills in the form and presses the button
          doubt.rs      a last look before something is changed: is this what you said?
    enchant-mac/        the Mac app
      live.rs           the app itself: always there, reads ahead, starts the model
      icon/             the icon of the app. Veronica.icon opens in Icon Composer, scripts/make-icon.sh makes the other two of it
      reader/           the reader: a small Swift program around the model that is part of macOS
      ears/             the ears: a small Swift program around the speech recognition that is part of macOS
      body/             seeing the screen, and the hands: apps, mouse, keyboard
      ui/               what you see of Veronica: its pointer, the pill to type in, the menu and its questions
      tools/            commands for testing and measuring
  bench/                requests with their right answers, to measure the models
  scripts/              get the model, start it, build the app
  models/               downloaded models, not in git
  dist/                 the finished app, not in git
  docs/
    what-it-can-do.md   the guide for people who use it
    measurements.md     everything that was tried, from the first screen test on
    first-plan.md       the plan it began with
    pictures/
```

### Where new things go

1. Does it decide something? `enchant-core`. Does it touch the system? `enchant-mac`.
2. `enchant-core` never depends on Mac code. That is what lets it move to the OS later.
3. Everything that acts goes through `safety/`. There is no second way in.
4. Each model gets its own folder under `models/`, so one can be swapped without touching the rest.
5. A folder is made when it has something to hold, not before.

## Running it

```bash
cd veronica
scripts/make-certificate.sh  # once: makes the certificate the app is signed with
scripts/get-model.sh         # once: gets the models (4.9 GB) from Hugging Face. It asks first, and checks the files
scripts/make-app.sh          # builds dist/Veronica.app, which starts the model by itself and works from any folder
scripts/serve-model.sh       # only the model, for the commands below
cargo test --workspace       # all tests
cargo run --release -p enchant-core --example bench -- all        # how often it picks right
cargo run --release -p enchant-core --example bench -- menus all  # the same for one menu
cargo run --release -p enchant-core --example bench -- all-menus all  # the same for all menus of an app
cargo run --release -p enchant-core --example bench_split -- all  # how often it splits right
cargo run --release -p enchant-core --example bench_questions     # how often it answers right
```

Without typing into Veronica, click into an app within 3 seconds:

```bash
sleep 3; open -n -g dist/Veronica.app --args do "Open the Edit menu"
```
