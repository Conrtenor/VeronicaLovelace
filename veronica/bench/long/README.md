# Long tasks

48 tasks that need several pages, in three made-up apps (`world.html`: sets a and b, `home.html`: set d, `travel.html`: set e). Each is checked by what
really changed, also that nothing else did. `agent.js` is the prototype of what is in `crates/enchant-core/src/task/long`. All paths here begin in `veronica/`. Nothing here
touches the screen: `sim.js` reads the pages and presses their buttons itself.

    scripts/serve-model.sh &
    swiftc -O bench/long/apple/main.swift -o bench/long/apple/apple
    cd bench/long && PLAN=./agent.js node sim.js mai a       # or b, d, e; SHOW=1 tells every step

With `PLAN=./rust.js` the same tasks are carried out by Veronica's own code. That needs
`cargo build --release -p enchant-core --example long` and the reader, whose place is in `READER` (else the one in `dist/Veronica.app`).

Later sets, one made-up app and 12 tasks each: `school` (f), `garage` (g), `library` (h), `bakery` (k), `estate` (l), `vet` (m), `parcels` (n),
`theatre` (o), `museum` (p), `paper` (q), `boats` (r), `camping` (s), `farm` (t), and with 8 tasks `hotel` (i) and `club` (j). The tasks of k to t were written before Veronica ran on the app, and the first result
is the one that counts for apps it has never seen. After that the app is only good for finding out whether something got worse.
