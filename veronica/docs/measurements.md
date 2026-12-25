# Early check

The names of people in here are invented. "Enchant" is what Veronica was called until 24 December.

Everything that makes the app moved into `app/` on 24 December, and that became `veronica/` on 25 December. Paths and commits in older
sections are from before that.

Mage-VL-Cowork 4B (Q8) on llama.cpp 1.2.0, M4 Pro with 24 GB. The first parts used
made-up pictures. The last part used the real screen.

## Picture size decides whether clicks land (2026-12-22)

The same picture with labelled buttons, resized. The model was asked to click one of them.

| Picture size | Clicks on target |
|---|---|
| 1512x982, this Mac's screen in points | 0 of 6 |
| 1504x992, divides evenly into the model's tiles | 0 of 5 |
| 1024x1024 | 0 of 5 |
| **1920x1080, what it was trained on** | **4 of 6** |

One miss at 1920x1080 was a button named "Apple": it went for the Apple menu instead. The
other was a reply that could not be read. At the smaller sizes the clicks were pulled toward
the top left.

A made-up mail window, five requests: 1 of 5 at 1512x982, 5 of 5 at 1920x1080.

So Enchant always sends 1920x1080. These are small tests on simple pictures. They show the
size matters, not how good the model is.

## Speed

One step took 12 to 20 seconds with two 1920x1080 pictures in the request: about 9 seconds
reading (16 the first time) and 3 to 6 writing. That is slower than the 6 seconds in
Microsoft's demo. Reading is the part to work on first.

It also asks for a new screenshot at the start of nearly every task, although it already has
one. That costs one extra step.

## On the real screen (2026-12-22)

Stopped after 6 of the 10 questions, because we changed the approach. macOS 27.0.1, screen
1800x1169 points. Enchant only pointed, it did not click.

| App | Request | Landed on it |
|---|---|---|
| Finder | Open the Letters folder | yes |
| Finder | Click the search button | no, just past it |
| TextEdit | Click the Bold button | no, chose the TextEdit menu |
| TextEdit | Open the Format menu | no, between View and Window |
| Safari | Add the green lamp to the basket | yes |
| Safari | Tick the Gift wrap box | yes |

**3 of 6, at about 23 seconds each:** 14 to 17 reading two pictures and 7 to 9 writing. An
earlier run also showed that macOS ignores the setting to stretch the picture, so clicks were
mapped wrongly. That was fixed before these six.

**What this decided:** all three misses are controls that macOS can name and locate itself.
Picking from that list comes first. Looking at pictures becomes the fallback.

## Picking from the list, on the real screen (2026-12-22)

`enchant pick` reads the names and positions of what is in the front app, then asks the same
model without a picture. It only pointed, it did not click.

| | From pictures | From the list |
|---|---|---|
| The same six requests, right | 3 of 6 | **6 of 6**, after the fixes below |
| Time for each | about 23 s | **about 0.45 s** |
| Reading the window | | 20 to 50 ms |

What went wrong on the way:

- **It clicked the words next to a checkbox.** "Gift wrap" was listed twice, as the box and as
  its words, and the words matched the request better. Labels now belong to their control.
- **Then it aimed between the box and its words.** Safari reports one area for both. It now aims
  at the part the words do not cover. The first of these was at first scored as right by mistake.
- **Safari's page was missing on the first read**, every time a page was new. Safari prepares a
  page for reading only after something asks. The watcher has to keep asking.
- **It guessed when the right thing was not there**, such as "show sidebar" for "Tick the Gift
  wrap box". A second question of about 0.1 seconds now asks whether the pick really fits.

27 requests on the lists read from the real apps. Only the exact control counts as right:

| | Without the check | With it |
|---|---|---|
| 15 that can be done | 14 right, 1 wrong | 12 right, 0 wrong, 3 go to the picture |
| 12 that cannot be done | 8 wrong clicks, 4 say "done" | 1 wrong click, 4 say "done", 7 go to the picture |

Not solved:

- **It says "done" when nothing was done**, for 4 of the 12. "Done" is not checked yet.
- Apps such as Claude show only their menus and window buttons this way. They need a separate
  switch, or the picture.
- Words far from their switch, as in System Settings, are still two separate things.

## A smaller model that finds things (2026-12-22)

Four pictures of single test windows (Finder, TextEdit and two web pages, one of them full of
icons without words), taken with `enchant sample`, which also saves the true positions. A click
counts as right only if it lands inside the right control. Small test: 23 requests on windows of
normal size, not on a full screen.

Pointing at things in the picture, 23 requests:

| | Right | Time each |
|---|---|---|
| Mage-VL-Cowork, asked only for the position | 13 | 0.40 s, and 7.5 s for a new picture |
| **MAI-UI-2B**, asked only for the position | **20** | **0.14 s**, and 0.5 to 2 s for a new picture |
| MAI-UI-2B, thinking first | 20 | 2.4 s |

MAI-UI-2B can also say whether something is there at all: 21 of 23 yes, and 10 of 10 no for
things that are missing. That takes 0.05 s.

Picking from the list, the same 27 requests as above, with the check:

| | 15 that can be done | 12 that cannot |
|---|---|---|
| Mage-VL-Cowork | 12 right, 3 unsure | 1 wrong click, 4 false "done", 7 unsure |
| **MAI-UI-2B** | 8 right, 7 unsure | **12 unsure** |

**Everything together with only MAI-UI-2B** (list first, then the picture, or hold back):
21 of 23 right, 1 wrong click, 1 held back. All 10 impossible requests held back. About 0.2 s
from the list and 0.4 s from the picture.

Finding every control in a picture, 90 controls: the Rocuronium detector together with the Mac's
own text reader found 86, in about 0.1 s. But only 46 have words, and picking from that list got
5 of 23. So it cannot replace pointing. It could later help to aim, or to make training examples.

What this means: MAI-UI-2B does both jobs, in less than half the space of Mage-VL-Cowork.

## MAI-UI-2B built in (2026-12-22)

`enchant pick` now uses only MAI-UI-2B: the list first, then a picture of the front window, or it
holds back.

- **A mistake found on the way:** the two questions about a picture began differently, so it was
  read twice, at 1.9 s each. Now both begin with the picture. After the first reading, asking
  whether something is there takes 0.06 s and finding it 0.14 s.
- **The wording matters:** MAI-UI's own instructions, put before the picture, made it say "yes,
  it is there" to 5 of 10 missing things. With short words of our own it refused all 10 and found
  20 of 23.
- **A picture at three quarters of the size** is read in 0.9 s, but only 17 of 23 were right. So
  it stays at full size. A picture it has not read before still costs about 2 s. The watcher can
  hide that by sending it early.

If the place found in a picture lies on something from the list, Enchant aims at its exact middle.

The pointer: a trip takes 0.12 to 0.26 s (it was 0.7), drawn 120 times a second.

## Acting for real (2026-12-22)

`enchant do` now carries out a request. On a test page that logs everything it clicked a button,
ticked a box, filled in a name, replaced old search words and added to a note: 5 of 5 right, 0.4 to
0.6 s each, including the pointer's flight. It opened a folder in Finder.

- **Stop:** Control+Escape stopped it 20 of 20 times, in 4 ms (7.5 ms at worst). It also closes an
  open question.
- **Asking:** "Send it" and "Delete the order" waited for an answer and did nothing without one.
  The question floats on top but leaves the keyboard alone.

**A benchmark for picking** (`bench/pick.txt`, 12 screens, 111 requests, 6 of the screens never used
for tuning: 48 requests):

| | tuning | held back | wrong actions | middle time |
|---|---|---|---|---|
| before | 38 of 63 | 24 of 48 | 2 | 179 ms |
| now | 60 of 63 | 42 of 48 | 2 | 144 ms |

What changed, and why:

- **It names only the thing.** Saying the verb first made it say "click" nearly always, and then
  folders and fields were out of reach. What to do now follows from what the thing is.
- **A few examples** taught it the format, and that "none" is an answer.
- **Being sure is a number now.** The old yes or no check refused half of the right picks. Now it
  acts from 70% (40% for typing), and otherwise looks at the picture.
- **The check knows what a button is next to,** such as "Red lamp, $19". It is short, so it takes
  about 40 ms, and it does not push the list out of the model's memory.
- **Text ends at a quote mark.** Before, the model added remarks after the text to type.
- **Files and folders are called that,** not "image", so they no longer need a picture.

## Several steps (2026-12-22)

One request can now have several steps, also across apps. All of these ran for real, in test windows:

| Request | Time |
|---|---|
| Click Add lamp, tick gift wrap and type Ada Lovelace into the name field | 2.5 s |
| Search for lamps and click the green one (the results take 0.7 s to load) | 1.9 to 2.0 s, 8 of 8 right |
| Open the Letters folder, open Dear Sam and write How are you? (Finder, then TextEdit) | 2.3 s |
| Open TextEdit and write Best wishes | 0.8 s |
| Scroll down | 0.03 s |

- **Splitting:** 27 of 28 requests right (12 of 12 in the part held back at first; two rules were
  changed after seeing a miss there), 0.12 s. A split is only believed if it adds nothing and
  leaves nothing out. Otherwise the request stays whole.
- **Stop** in the middle of four steps: nothing happened after it, at three different moments.
- **Picking:** 104 of 111 right (62 of 63, held back 42 of 48) and **no wrong action**. There were 2.
  - Of several buttons with the same name, it takes the one beside your words.
  - If a button is for something you did not mention, it has to be 90% sure.
  - "Type" and "write" only go into fields. Your own words in a search field need no check.

Mistakes found on the way:

- **Safari says at first that its page is one window height too low.** So the whole page looked
  invisible, and the model picked from half a list. It happens when a page is read for the first
  time. Now a large scroll area outside of its window means: ask again, 20 ms later.
- **A page that is still loading** sent it to the picture, which takes 4.6 s. Now it waits up to
  1.2 s for the page first.
- **Apps scroll a moment after they are told to,** so a scroll that worked was called a failure.
- **Return can press a button.** So Return and Space ask first if the button is a serious one.

## Faster (2026-12-22)

The same requests again, for real, in test windows:

| Request | Before | Now |
|---|---|---|
| Click Add lamp, tick gift wrap and type Ada Lovelace into the name field | 2.5 s | 0.6 s |
| Open the Letters folder, open Dear Sam and write How are you? | 2.3 s | 1.1 s |
| Search for lamps and click the green one | 1.9 to 2.0 s | 1.9 s, with 34 tabs open |
| One click by name ("Tick gift wrap") | 0.4 to 0.6 s | 0.13 s |

- **Names need no model.** If you name exactly one thing on the screen, word for word, it is used at
  once. That is 29 of the 112 benchmark requests. Everything else still
  asks the model. The permission rules are the same for both: "Click Send" and "Click Delete order"
  still asked first.
- **Requests that are easy to split** ("Click X, tick Y and type Z") need no model either.
- **The model guesses the rest of a name** instead of spelling it out (llama.cpp's `ngram-simple`).
  The answers are the same, in 85 ms instead of 148 ms. All 112 requests: 105 right, 7 missed,
  **0 wrong**.
- **The click comes when the pointer looks arrived,** at 85% of its flight.
- **Tabs that are not in front** are only read when the request may be about them. Of 62 things on a
  test page, 34 were tabs.
- **It looks further down the page.** Up to 5 pages, then it goes back to the exact spot. A button
  about three screens down took 1.5 s. If every action needs your yes, it does not scroll around.
- **Switches that are right already are left alone.** "Turn on wifi" used to click a switch that was
  on, which turns it off.
- **Passwords stay out of the log.** If a request mentions one, or a password field was involved,
  the log keeps no words, only times.
- **Repeats:** 18 of 18 right. **Stop:** 20 of 20, 5 ms in the middle, 12 ms at worst.

The search needs about 1.2 s for the page to load and settle.

A mistake found on the way: the Stop test suddenly said 205 ms. The program that presses the keys
waits 0.2 s before it quits, and the test had measured that, too. Stop itself had not changed.

## Pictures in two looks (2026-12-22)

A picture of a whole window took the model 4.3 to 4.6 s. Now it first looks at a small picture of the
whole window for the rough place, and then at a sharp close-up of that place.

| | Whole window, full size | Small, then a close-up |
|---|---|---|
| Time, first picture | 4.44 s | 1.51 s |
| Found, on a page not used for tuning | 12 of 15 | 13 of 15 |
| Refused what is not there | 8 of 10 | 9 of 10 |

- Something that is not there at all now takes 2 to 3 s to refuse. It took 5.9 s.
- If the list knows the thing the picture points at, but did not choose it, the picture must be 60%
  sure. Without that, "make everything on this page bigger" clicked "New Tab".
- A spot without a name still always asks first.

A mistake found on the way: `sips --cropOffset 0 0` cuts from the middle, not from the corner. The
first measurements of the close-up were wrong because of that. Enchant cuts by itself and has a test.

## Commands in closed menus (2026-12-22)

An app tells what is in its menus without opening them, in 20 to 50 ms for all of them. Enchant used to
open the "View" menu for "Zoom in" and call that done. Now it uses the command.

| Request | Before | Now |
|---|---|---|
| Zoom in (Safari) | only opened a menu | 0.33 s |
| Undo (TextEdit) | not found, 3.6 s | 0.29 s |
| Go to the home page (nothing to do with menus) | opened the Apple menu | finds the house icon, and asks |

- **A command you name needs no model.** Short names work too: "undo" is "Undo Typing".
- **Otherwise the model picks from that menu**, and gets a question of its own about it. Benchmark
  `bench/menus.txt`: 32 of 34 right on the half used for tuning. On the other half 53 of 60 right,
  4 missed, 3 wrong. The last three menus were written after everything was set: 29 of 31 right,
  1 missed, 1 wrong ("Hide 1 Photo" for "get rid of this photo").
- **Shut Down, Restart, Force Quit, Move to Trash, Clear and Revert** now ask first, also in Turkish.
- **What is greyed out is up to a second out of date** (955 ms at most). Enchant waits up to 1.2 s for
  the command you named, and then says that it is greyed out.
- **Typing replaces what is selected**, as with a keyboard. It used to go on at the end.
- **A request is never typed as text.** "Read it out loud" had been written into the letter.
- **A field really gets the cursor.** The font size field in TextEdit said yes and did not take it, and
  Enchant tried 5 times. Now it notices and clicks. Without any reaction it gives up after 2 tries.
- Stop: 20 of 20, 6 ms in the middle, 18 ms at worst.

Mistakes found on the way:

- With a slow app, half a menu was read, and the model picked "Show Sidebar" for "Zoom in" from that
  half. Now a menu that was not read completely is not used.
- A limit for how sure the model must be looked perfect on the tuning half, and then 4 of 29 were wrong
  on the other half. The question was the problem: it did not say which menu the command is in.
- "Done" in the output is no proof. Undo and Redo are now checked by the text that is in the letter.

## All menus, and half the memory (2026-12-22)

If nothing on the screen fits, Enchant now looks through all commands in the menus of the app, then
further down the page, and then at a picture.

| Request | Before | Now, first time | Again |
|---|---|---|---|
| Make everything on this page bigger (Safari) | not found, 0.8 s | 2.0 to 2.8 s | 0.6 s |
| Read it out loud (TextEdit) | not found, 4.0 s | 1.8 s | |
| Edit this playlist (a pencil without a name) | clicked the title | finds it and asks, 3.9 s | |
| Three steps, one of them right already | 1.18 s | 0.56 s | |

- Benchmark `bench/all-menus.txt`, half of it things that no menu can do: 31 of 38 right on the half
  used for tuning, 26 of 32 on the other, 1 wrong on each.
- **Shorter lists.** Reading all of Safari's menus took 5.6 s and 4,943 of the 5,120 tokens there was
  room for. Commands now have no kind and no number, and recent files and services are left out: 1.8 s.
- **The model needs 5.7 GB and stays there.** It had grown to 9.8 GB, and to 15.6 GB in a test. The
  cause was a cache of old conversations in llama.cpp, 8 GB by default. Without it the answers are the
  same, and a little faster. Storing numbers with less precision saves more, but gave 2 wrong picks.
- **Words only cover the room they need.** The title of the test page is 280 points of words in a box
  1,620 points wide. The pencil at the other end was taken for the title.
- **No waiting for a reaction to nothing.** If a switch is right already, the next step begins at once.
- Stop: 20 of 20, 5 ms in the middle, 7 ms at worst.
- **Very full screens** get shorter names. 250 long Turkish names would have needed 6,589 tokens.

Tried and thrown away: examples of its own for the menu search. As many right, one more wrong.

## Always on, with a bar (2026-12-22)

Option+Space opens a bar without leaving the app you are in. While you type, Enchant reads the screen
and all menus. After one second it looks again, because apps are up to a second late with what is greyed
out. Times are from pressing Return to done, in Safari unless it says otherwise.

| Request | Without the bar | With the bar |
|---|---|---|
| The very first one: make everything on this page bigger | 2.0 to 2.8 s | 0.79 s |
| Three steps on one page | 0.76 s | 0.75 s |
| Open a folder, a file in it, and write a line (Finder, TextEdit) | 1.30 s | 1.26 s |

- **The second look:** the same request right after another action took 1.5 s with one look, and 0.81 s
  with two.
- **Waking up:** 2.05 s, of which 0.73 s to load the model and 1.3 s to learn what is the same in every
  question. A request typed meanwhile waits for it, and Stop works on that one too.
- **While nothing happens:** 0% of the processor, 34 MB, and the model's 5.7 GB.
- **Leaving:** the model ended with Enchant after quitting, a kill, and a hard kill.
- **Stop:** 20 of 20, 5 ms in the middle, 7.5 ms at worst. The Stop button ended a search 0.27 s after
  Return. The bar tells at once.
- A question does not take you out of your app.
- All menus are read once for each search instead of twice, which saves over 100 ms.

Not tried for real: clicking the modes in the menu, because "Never ask" is for the person to choose.

## Buttons without a name (2026-12-22)

Many apps have buttons that macOS knows, but that say nothing about themselves. Until now Enchant had to
look for them in a picture of the window. Now the model reads the pictures of those buttons, eight in a
row, while you type. It calls them things like "pencil: edit", and they join the list. It remembers each
one by its exact pixels, so it reads a button once, and a name is never out of date.

| Requests about icons | Right | Wrong | Time for one |
|---|---|---|---|
| In a picture of the window, 35 requests on two test pages | 21 | 9 | 1.5 s |
| By name on the list, the same 35 | 23 | 5 | 0.1 s, and once 0.1 s for each icon |
| By name, as the app does it, 70 requests used for tuning | 57 | 10 | 0.1 s |
| By name, as the app does it, 48 held back | 37 | 6 | 0.1 s |

- **For real, through the bar:** the first request on a page with 15 such buttons was decided 0.43 s after
  Return with 2 s of typing, 0.34 s with 3 s, and 1.2 s with 1 s.
- **What the names say:** the picture and the action together got 67 of 83 requests right. Only a short
  name got 32 of 48.
- **Only the drawing counts:** without the empty part of the button 58 of 70 were right for small icons
  in large buttons, and 49 with it.
- **No difference beyond chance:** other questions, more room around the drawing, rows of four.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 9.6 ms at worst.

It still asks before it uses such a button, and says that it only knows what it looks like. If it looks
like deleting or sending, there is no "Allow for This Task".

Not tried for real: the click after a yes, because only the person may say yes.

Known problem: symbols for shuffle and repeat are often misread.

## Boxes that are buttons (2026-12-22)

Many web pages draw a button as a plain box. Safari lists those as empty groups and tells which ones can
be pressed. Enchant now treats small ones like any other button, with a name if they have one. They are
pressed directly, without the mouse.

- **For real:** on a page with 15 icons in plain boxes it knew the 10 that can be pressed. Three requests
  were decided 0.33 to 0.40 s after Return, instead of about 2 s with a picture. It asked before each.
- The other 5 only react through the page around them. Safari does not say so, and they still need a
  picture.
- A button whose only name is a symbol from an icon font counts as one without a name. Boxes with nothing
  drawn on them are left out. Both are only covered by automatic tests.
- **"Delete this"** used to give up because "Edit › Delete" was greyed out. Now it looks at the screen
  before it gives up, and found the trash can on the test page. If the bar was open for over 1.2 s, it does not wait
  for the menus to catch up either.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 6.7 ms at worst.

## Apps that keep quiet (2026-12-22)

VS Code, Slack, Notion and many others are made with Electron. Such an app does not tell what is in its
window until someone asks it to, and then waits 2 s on purpose. Enchant only saw three buttons in VS Code:
close, minimise and full screen. Now it asks when the bar opens, so the wait passes while you type.

Tried in a separate, empty copy of VS Code:

| What | Time after Return |
|---|---|
| Asleep, 2 s or more of typing | 0.24 to 0.45 s |
| Asleep, 1 s of typing | 0.73 s |
| Asleep, one word typed fast | 1.4 to 1.6 s |
| Asleep, without the bar (`enchant do`) | 2.4 s |

- **Side effect found and removed:** asked twice, VS Code thinks that a screen reader is on and turns off
  word wrap. Enchant now asks once, and takes it back 5 s after the last request and when it quits. In 5
  rounds VS Code never changed. A new window opened while it is awake does, until it rests.
- It leaves apps alone that another program woke up.
- Only a crash of Enchant leaves the app awake, until that app is restarted.
- Closing the bar now also ends the reading that began when it opened.
- **Not tried:** other apps made with Electron, and browsers like Chrome. None of those were opened.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 14.0 ms at worst.

## When only a picture helps (2026-12-22)

Measured on a page whose icons macOS does not know, with 2 s of typing.

| Until it has decided, after Return | Before | Now |
|---|---|---|
| "edit this playlist" (it looks in the Edit menu first) | 3.5 s | 2.3 to 2.4 s |
| "show my notifications" | 2.3 s | 2.3 s |
| Something that is not there | | 2.0 s, and 3.0 s on a long page |

- **Cause:** looking into one menu pushed the list of all menus out of the model's memory. Reading that again
  took 1.2 s. One menu now goes where the screen's list is, and the second question takes 0.06 s.
- **Reading the picture while you type was measured and not built.** It saves 0.72 s, but only for requests
  that need a picture. A request that comes while the model reads one waits up to 0.76 s longer, and most
  requests need none.
- **Safety:** Enchant does not touch the windows in which macOS asks for a permission or a password, in any
  mode. Before, it could have pressed "OK" there without asking. Only covered by automatic tests.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 13.5 ms at worst.

## Buttons with a line around them (2026-12-22)

Enchant cuts the picture of a button down to what is drawn on it. A thin line around the button counted as
part of the drawing, so the icon stayed tiny and the model guessed. The line is now left out.

| Requests for buttons without a name | Right before | Right now | Wrong before | Wrong now |
|---|---|---|---|---|
| Two sets known from earlier rounds, 96 requests | 79 | 82 | 10 | 6 |
| 46 other drawings and new requests, 70 in all | 46 | 48 | 11 | 10 |

The last set was written before the change, but its mistakes led to this fix, so it is not a blind test of it.

- **Bare numbers:** plain text without a letter, like the number of a song, is only picked if you say a
  number. On the music page, three wrong clicks became none. The picture then finds the right button.
- **Tried and left out:** a table with what 38 common symbols mean. On the new set it got 47 instead of 46
  right, which is chance.
- **Still weak:** shuffle, repeat, and what the sun, the moon and the globe stand for.
- **Known problem:** the first request on a page with 46 such buttons waited 3 s for their names. After that
  0.4 s.
- **Safety:** in System Settings, Enchant asks before it flips a switch, except for everyday ones like Wi-Fi
  and Bluetooth. A switch with only the name of an app may give that app your camera or your files. Only
  covered by automatic tests: System Settings was not opened.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 8.1 ms at worst.

## Three lost seconds after Return (2026-12-22)

About one request in six began 3 s late, and all times measured through the bar before this left that out:
the clock only started once the bar had given the keyboard back. It starts at Return now.

| Zooming a page through the bar | Late by 3 s | The others, middle | The others, worst |
|---|---|---|---|
| Before | 17 of 96 | about 345 ms | about 610 ms |
| Now | 0 of 52 | about 280 ms | 298 ms |

- **Cause:** the bar hid its text field first, and gave the keyboard back after that. Without a text field
  macOS turns on a stand-in, at the same moment as the app in front does. If the two collide, macOS waits 3 s.
- **Fix:** the bar gives the keyboard back first.
- **Ideas that were wrong:** ending the text editing by hand (6 of 24 late), and turning off the accent pop-up
  for Enchant (2 of 24 late).
- **Not covered by an automatic test:** it needs a real window and a real keyboard. The keys were pressed by a
  test program, not by a person.

**Many buttons without a name:** Enchant now reads all of them before it picks, not only the first 24. With the
right one missing, it clicked a wrong one in 39 of 110 cases. A row it is reading when you press Return is no
longer thrown away.

| First request after a start, Return right after opening | Before | Now |
|---|---|---|
| 15 such buttons | 2.9 s | 2.1 s |
| 46 such buttons | 8.4 s | 5.6 to 5.9 s |
| 46 such buttons, 2 s of typing | 3.6 s | 3.6 to 3.9 s |

- **Tried and left out:** shorter names are 10% faster at best and not better. Two rows at once are no faster.
  Without numbers in front of the names, the model loses its way.
- **Known problem:** once in 59 times, no button got a name and the request took 7 s. It did not happen again
  in 22 tries. The log now says why.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 8.3 ms at worst.

## Names that last, and windows with a restless title (2026-12-22)

**Names of icons are kept in a file.** Before, Enchant had to read every button without a name again each time
it was started. The file has no pictures, only a number for each drawing and its name.

| First request after a start, Return right after opening | Never seen before | Seen before |
|---|---|---|
| 46 buttons without a name | 5.6 to 5.9 s | 1.1 s |
| 15 buttons without a name | about 2.1 s | 0.8 s |

- Names from another model or another question do not count, a broken file does no harm, and after 5,000 icons
  it starts again.
- A wrong name stays, too. Enchant still asks before it clicks such a button.

**Windows are found by their place.** The rare failure from the section above came back, and this time the log
had the reason: "the window was not found". Enchant looked for it by its title, and titles change: with every
song, or every new message. Its place and size now count more than its title.

| A page that changes its title 11 times a second | Pictures of icons that failed | Slowest request |
|---|---|---|
| By title | 7 of 15 | 3.1 s, without the first one |
| By place | 0 of 10 | 1.4 s |

- **Not proven:** the two failures themselves happened on a page with a steady title, and did not come back
  while being watched. The new way covers any mismatch of titles, whatever caused it.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 9.2 ms at worst. No
  request was 3 s late, in 16.

## A running clock, and a picture that points to the wrong button (2026-12-22)

"Skip this song" took 4.4 s on a music page whose buttons have no names. It also chose the wrong button.

| "Skip this song" | Before | Now |
|---|---|---|
| Music page | 4.4 s, "previous" | 1.3 s, "next" |
| Same page with a running time | clicked the text "Nothing yet" | 1.6 s, "next" |

**The wrong button.** When nothing on the list fits, Enchant looked at a picture. In 9 of 9 tries that pointed to
"previous" or "shuffle", and still it was up to 96% sure: that number only says that there is something like it
somewhere. Now it asks about the list once more, with only the icons on it, and needs to be 80% sure. If the picture
then points to an icon that has a name, Enchant says that it did not find it.

| 42 requests that the whole list could not answer | Right | Wrong | Time |
|---|---|---|---|
| Picture | 2 | 8 | 1.65 s |
| List of only the icons, 80% sure | 4 | 1 | 0.1 to 0.2 s |

- **Not much room:** "next" got 81% for "skip this song". The 80% was chosen on these same requests.
- In lists that lack the right icon, it picked a wrong one in 4 of 71. It asks before it clicks any icon.
- Asking yes or no about each icon by itself does not work. The model says yes to nearly everything.

**The clock.** When nothing on the list fits, Enchant checks whether the screen has changed, and if so it asks again.
Any change counted, also the running time of a song or the title of another tab. Now numbers, other tabs and things
that moved a little do not count.

**Fewer clicks on plain texts.** With nothing better on the list, the model sometimes picked a heading or a text.
A heading now only counts if you say a word of it, and a text you did not name needs to be 80% sure, not 70%.

| Requests | Before: right, wrong | Now: right, wrong |
|---|---|---|
| Screens used to choose the rules, 33 | 24, 3 | 24, 2 |
| New screens, 65 | 48, 10 | 48, 7 |
| Music page and others, 70 | 58, 6 | 59, 5 |

- The gain is small, and not all of it may last. 85% looked best at first, but on new screens it lost 4 right ones to
  stop one wrong one.
- **Still wrong:** "keep playing the same songs" clicks the tab that is already open, because its title has "music" in
  it. "Play the last song again" is not found, or it suggests "repeat".
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus. Stop: 20 of 20, 8.1 ms at worst. No
  request was late, in 16.

## Names of buttons that slipped by one (2026-12-22)

Four new pages with nameless buttons (video, mail, photo, music) showed that Enchant mostly picks well, but reads the
pictures on the buttons badly. With names written by a person, 43 of 54 requests were right. With its own, 17.

**The cause.** The model read eight buttons at once and lost count, so some got the name of the one beside them: the
bin was called "download" or the heart "shuffle". Now it reads one button at a time. That is also faster, because
short answers are enough.

| | Eight at once | One at a time |
|---|---|---|
| Names that fit, of 145 buttons | 100 to 112, depending on the order | 118 |
| Names of the button beside it | 4 to 12 | cannot happen |
| Time for each button | 104 ms | 72 ms |
| Requests on 13 pages: right, not found, wrong | 73, 40, 71 | 88, 30, 63 |

The buttons are Google's (35), Apple's (41), Microsoft's (54) and 15 that I drew. Reading 46 new buttons took 3.3 s in
Enchant. It remembers them after that.

- **Still the weakest part.** A third of these requests goes wrong. Circular arrows are all "refresh", and
  "shuffle" is "move" or "swap". Enchant asks before it clicks any button without a name, and says what it takes it for.
- **Worse on one page:** on the music page I drew, "skip this song" now suggests "shuffle", and "pause the music" is
  not found. The buttons beside them used to help there. Over all pages, one at a time is better.
- **Tried and left out:** comparing buttons with macOS's own symbols (102 right instead of 88, but only on Apple's
  symbols, and those mostly have a name already), numbers or lines between the buttons, larger pictures, and a fixed list
  of names to choose from (29 or 87 right).
- **The open tab** is only clicked if you say a word of its title. "Keep playing the same songs" now clicks the title of
  the page instead, which is just as wrong but does nothing.
- **The Delete key asks first,** except in a text field. In Mail it removes a message, and with Command it moves a file to
  the Trash. "Move to Trash" in a menu asked already.
- **Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus, 24 of 33 and 48 of 65 with texts. Stop: 20 of
  20, 8.5 ms at worst. No request was late, in 16. `bench/menus.txt` is at 30 of 34 and 50 of 60, 2 and 3 lower than when
  it was made. That happened in an earlier round.

## What buttons are for, and words you did not say (2026-12-22)

**Buttons without a name.** The model mostly sees well what is on a button, but often not what it is for: a clock was
"refresh", letters were "copy". Now it describes the picture ("two arrows crossing each other"), and a list in
`models/uses.txt` says what such pictures are usually for ("shuffle, random order"). The list takes no model time.

| Requests: right, not found, wrong | Before | Now |
|---|---|---|
| 13 known pages, used to make the list | 88, 30, 64 | 110, 18, 57 |
| 9 new pages, 91 buttons no test had used | 43, 27, 33 | 54, 18, 34 |

- The new pages are the fair number. They have more of Microsoft's and Google's buttons, and WhatsApp's own. The requests
  were written before the list, by the same person who then wrote the list, so it may still flatter a little.
- After that the list got more lines, some of them for pictures on those pages: 59, 15, 32.
- "Pause the music", "mix up the songs", "mix them up" and "turn it down" now find the right button in Enchant.
- **Not fewer wrong ones.** On the new pages 34 of 127 requests still pick something wrong, 15 of them for things that
  are not there. Stricter limits lose about as many right ones. Enchant asks before it clicks a button without a name.
- **Slower the first time:** 0.1 s for each new button, not 0.07 s. A page with 46 new ones took 4.9 s once, then 0.1 s.

**Made-up text.** Asked to "write a review", Enchant typed "I love this film night!" in a comment field, although there was
a button with exactly that name. And "write a comment" typed "comment" in Safari's address field. Three rules now:

- A request that is the full name of one button or link presses it, without the model.
- It only types words that you said. So it cannot think up a text for you, also if you want that ("write a greeting").
- "Write" does not go into a search or address field, unless you say so.

New benchmark `bench/write.txt`: 8 of 12 right and 4 wrong before, 10 right and 1 wrong now. That one has a capital
letter that was not in the request. The rules were made with these requests.

**A picture that was missing.** In 2 of about 200 tries since the last fix, macOS said that the window was not there, and
Enchant went on without the names of buttons. It did not happen again in 21 tries, so the cause is not known. Enchant now
looks five times more within a quarter of a second, and writes in the log what macOS did have.

**Nothing else changed:** 63 of 64 on the screen, 31 of 38 in all menus, 24 of 33 and 48 of 65 with texts. Stop: 20 of 20,
9.2 ms at worst. No request was late, in 16.

## Fewer wrong clicks: when the model hesitates (2026-12-22)

After the model picks something, it is asked whether that is right. It says yes too easily: "Delete" for "unsubscribe from
this" got 80%. But its answer itself was a hesitant one, 14%, and Enchant did not look at that. Now both count, on
average. It costs 2 to 4 ms.

| Requests: right, not found, wrong | Before | Now |
|---|---|---|
| 22 pages with nameless buttons, 364 requests | 238, 61, 65 | 239, 82, 43 |
| Only the nameless buttons on the list, the same 364 | 275, 31, 58 | 277, 40, 47 |
| `texts.txt`, 98 requests | 72, 17, 9 | 72, 20, 6 |
| `absent.txt`, 108 new requests, limits chosen before | 87, 7, 14 | 88, 9, 11 |

- "Right" includes finding nothing when it is not there.
- `absent.txt` is new, and the fair one of these. In it 60 requests ask for something that is not on the screen: 8 of them
  picked something before, 5 now. Of the 48 others, 35 were right before and 33 now.
- Four answers in that file were first written without their state ("Month" and not "Month, off"), and were corrected after
  the first run. The numbers here are with the corrected ones. The file is not a fair test for the next change.
- Commands in menus keep their old limits. Many start with the same words, so hesitating says little there. Their
  benchmarks and `pick.txt` did not change.
- Typing has its own limit. `write.txt`: 10 right before, 9 now ("write call Sam tomorrow" is not found any more).
- In Enchant, "skip this song" now finds the right button. "Keep playing the same songs" no longer clicks the title of the
  page, but the right button is not found either. "Play the one before" is still not found. Five requests for things that
  are not there gave "not found", after 2.3 to 2.7 s. Most of that is the picture.
- Stop: 20 of 20, 11.1 ms at worst. No request was late, in 16.

## "Not found" in half the time (2026-12-22)

When neither the list nor the menus have what you ask for, Enchant looks at a small picture of the window and then at a
close-up. Before, the small picture only told where to look closer. Now it is first asked whether something like it is
there at all. If that gets less than 10%, there is no close-up.

| Time until "not found", from Return | Before | Now |
|---|---|---|
| First request on a screen | 2.3 to 2.7 s | 1.3 to 1.8 s |
| Later ones, if the screen looks the same | 2.3 to 2.7 s | 0.6 to 1.0 s |
| Something that only the picture can find | about 2.1 s | about 2.2 s |

- **Why later ones are so fast:** the close-up used to push the small picture out of the model's memory. Without a
  close-up it stays there, and the next question about it takes 0.1 s instead of 0.8 s.
- **Not always:** if the small picture is in doubt, the close-up still follows ("show the slowest animal", 2.1 s).

**When only the picture knows.** Five new pages that are drawn, so that the list does not know what is on them: a game,
pictures of pets, a map, notes on a board and a drum machine. The limit was chosen with the first two and with older pages.

| | First two pages | The three others |
|---|---|---|
| Found, before and now | 15 of 16 | 19 of 24 |
| Refused what is not there, before | 15 of 16 | 14 of 24 |
| Refused what is not there, now | 15 of 16 | 18 of 24 |
| Of those, without a close-up | 13 | 14 |

- 3 of the 24 were wrong places, before and now. Enchant always asks before it clicks a spot without a name.
- With small icons the first look is less certain: 20 of 139 that were there got less than 10%. The close-up would have
  said yes to 7 of them. Those pages have a name for each icon, so there the picture cannot choose them anyway. In an app
  that tells macOS nothing about its icons, some would now be missed.

**"Answer Ben" clicked the window it was in.** The Window menu lists all windows, also the one in front, and that was
called "Mail from Ben". That entry is not offered any more, because it does nothing. It now says "not found". The right
button is there ("curved arrow left: undo or reply") but the model is not sure enough of it.

Stop: 20 of 20, 8.5 ms at worst. No request was late, in 16.

## "Answer Ben" is a button called Reply (2026-12-22)

People say what they want, and buttons say what they do. Picking from a list, the model looks for the words of the
request, so it did not see that "answer Ben" means the reply button. But if it is only asked what such a button is
usually called, it says "reply", "print" for "put this on paper" and "pause" for "hold on". That takes 0.03 s.

So if the list gives nothing, Enchant now asks for that word. If exactly one button without a name is for that, it takes
that one. It asks before it clicks, as for all buttons without a name.

| Requests: right, not found, wrong / wrong for things that are not there | Before | Now |
|---|---|---|
| 22 known pages, 364 requests (`icons.txt`) | 175, 44, 42 / 21 | 192, 29, 40 / 25 |
| 15 of them in new words, 208 requests (`icons-new-words.txt`) | 74, 46, 39 / 9 | 87, 36, 36 / 10 |

- These are the list, the word and the list of only the icons together, calculated from the answers of the model. Menus and
  pictures are not in it.
- The new words were written before any result was seen, by the same person who made the pages. On them, the first version
  got 87 right and 51 wrong. After that came a stricter comparison ("backups" was the same as "back") and the rule about
  tabs below. So 46 wrong is no longer a fair number, 51 is.
- **No fewer wrong ones.** The gain is only in what it did not find before.
- Tried and left out: a limit on how sure the word is (it stopped 6 right ones for 1 wrong one on the new words), a stricter
  limit for picks that the word does not support, and the word in menus. There "make everything bigger" became "zoom out",
  and menus do not ask first.
- "Back or previous" as the name of the left arrow found two more, but changed four other answers for the worse.

**The open tab.** "Keep playing the same songs" clicked the tab "Evening songs", which was open already. The open tab now
only counts if you say its whole name, and not just one word of it.

**Faster.** Photographing the buttons takes 0.1 s, and Enchant did that twice if the list gave nothing. Now it keeps the
photo until it does something. "Skip this song" and the like take 0.8 s, and took 1.3 s.

**Nothing else changed:** 63 of 64 on the screen, and the same for menus, texts and typing. Stop: 20 of 20, 7.7 ms at
worst. No request was late, in 16. "Trim the picture" is still not found, because the crop button got a wrong name.

## Icons that come with macOS need no model (2026-12-22)

Of 236 buttons without a name on the test pages, the model read 204 right. The others it mostly saw wrong: crop was four
squares, a pin was a microphone, and "back 10 seconds" was a clock. Better words do not help against that.

But macOS brings thousands of icons along, with names, and many apps use them as they are. So Enchant now draws 286 of them
once, in the background, and compares shapes. If a button has the same shape as one of them, it has that name. If not, the
model reads it as before.

| | Before | Now |
|---|---|---|
| Buttons read right, of 236 | 204 | 213 |
| of those on the pages with icons of macOS, 41 | 34 | 41 |
| Buttons that need no model | 0 | 76 |
| 364 known requests: right, not found, wrong / wrong for things that are not there | 192, 29, 40 / 25 | 203, 24, 34 / 23 |
| 208 requests in new words, mostly on pages with other icons | 87, 36, 36 / 10 | 89, 36, 34 / 10 |

- The first two rows with requests are calculated like in the last section, without menus and pictures.
- **Right or silent.** In five sizes and thicknesses, 1,368 of 1,430 were recognised, and none was mistaken for another. Of
  icons that nothing was tuned on, 34 in VS Code's set and 22 in WhatsApp's were recognised, and one was wrong: a triangle
  pointing left was a speaker. The speaker without waves is no longer on the list, so this number is no longer a fair one.
- Shapes without detail are not on the list, like a filled square. With a number in it, it looks 95 % the same.
- **Faster.** A shape takes 0.4 ms, and the model 100 ms. Ten new icons took 0.16 s, and nine on a page with other icons
  0.8 to 1.2 s. After the first time, both are known.
- In real use, "trim the picture", "go back 10 seconds", "play it faster" and "show the subtitles" now find the button on
  those pages. On the pages with web icons they do not: crop is still a grid there.
- "Keep it in a small window" minimised the window, although there was a button for a small picture.
- Tried and left out: a cleaned up picture for the model (196 right), letting it choose from the list of names (51 right),
  the nearest symbol as a second opinion (it is wrong more often than the model), and Apple's Vision for comparing.
- **Next:** the same for the icons of websites. With VS Code's own set on the list, 92 of 93 buttons of it were recognised.

Stop: 20 of 20, 9.6 ms at worst. No request was late, in 16.

## Choosing in lists, and ticking boxes

24 everyday requests on four test pages (a task list, a table booking, settings, mail), often with several steps. They and
their results were written down before the first run. Each page says itself what really happened. In the first run 11 were
right, but an older test page disturbed four of them. The largest gap: Enchant opened lists like "Language: English" and
never chose anything in them.

- **It chooses in lists.** It opens the list, reads what is in there, and the model picks from only that. Then it checks
  that the list shows the choice, because one of 15 presses got lost. If nothing fits, it closes the list and says so.
  "Set the language to German" takes 1.1 s, of which macOS needs 0.4 s to fade the list out. It also works in TextEdit.
- Of 51 requests for a choice, 45 are right (`bench/choices.txt`). Of a list with more than 30 entries the model only reads
  those with a word of yours: 0.1 s instead of 0.5 s with 71 fonts.
- **The check now hears what would really happen.** It was asked about "click Share statistics, on" for "stop sharing
  statistics", and said no. Now it is "turn off Share statistics", and for lists "open the list … and choose there".
  Requests about boxes: 10 → 19 of 28 right, 3 → 1 wrong (`bench/boxes.txt`). About lists, 19 of 19 right ones are opened,
  before it was 9 (`bench/lists.txt`). The other benchmarks stayed the same.
- **Ticking a box asks less.** "Buy milk" on a list of tasks buys nothing. Boxes only ask if they are about to share,
  publish, allow, install or delete something. Buttons ask as before, and so do choices in lists: the list closes, it asks,
  and after a yes it opens again.
- "Mark … as done" and "tick off …" tick the box. "Add a task to …" also presses the button "Add" beside the field.

Now 18 or 19 of the 24 are right. These requests were used to find the mistakes, so with others it will be less. Request 23
is 70 to 88 % sure, and the limit is 70.

- **A mistake that reached a window of the person.** At first a list could be opened on a guess. "Open the second one", meant
  for a mail, then took the second of Safari's tab groups, and the window showed the tabs of the person. Now it must be 80 %
  sure of a list, as sure as it was of all right ones. That request is in the benchmark.
- Not solved: "Make it for six people at 7" leaves out the time, a new message gets no address and subject (both are solved
  below), "archive the one about books" would have to open the mail first, and "I have not watered the plants yet, untick that" picks the button that
  deletes it, which asks first. "Reply" asks first on purpose.

## Several details in one sentence

"Book for four at 8 under the name Ada" is about three things on the screen, and Enchant did only one of them. Now one
question to the model fills in the whole form: which things are meant, and what goes into them. It takes 0.2 s in the
middle and 0.6 s at most. The model keeps this lesson in a memory place of its own, the seventh, so nothing else gets slower.

- The model proposes, and rules decide. What is typed has to be in your words, each word is for one thing only, and of a row
  of options one can be on. What the model is less sure of is checked, and each check only hears the part of the request it
  is about.
- **It says what it found no place for**: "I found no place for "with a cat". The rest is done: …". Then it also presses no
  button, because that would send the form without it. Buttons come last, only if you named them, and "Send" still asks.
- **It goes on after a click.** "Write a new message to anna@example.com with the subject Lunch" opened an empty message. Now
  address and subject are filled in, too.
- Of 34 requests with several details 30 are right (`bench/details.txt`), 17 of 19 and 13 of 15 held back. Of 341 requests
  for one thing, none would do several. The other benchmarks stayed the same.
- For real, 20 new requests on six test pages, written down before the first run: 8 right with the first version, 14 now. Of
  the 24 from the section above, 21 are right, before it was 18 or 19. Such a request takes 1.1 to 1.9 s.
- All of these requests, also the held back ones, were used to find mistakes and to choose limits. With new ones it will
  be less.
- For a while the test script counted all requests on the reminder page as wrong, because two things in it had the same
  name. The numbers here are counted again without that mistake.
- Tried and left out: splitting the request by its words first (19 of 39), asking in the conversation that also picks single
  things (more wrong ones), and showing the model Safari's tabs (it found fewer details).
- Not solved (the garage, the shopping list and the report are, below): "for one night … with a cat" does not tick "Pets
  welcome", "call the garage" is typed as "garage", "buy bread
  and butter on the shopping list" and "this one is for work" find nothing on the real page, and "send the report by Friday"
  loses both. "Make it for eight" takes 8 pm and not eight people, which can be meant, too.

Stop: 40 of 40, 13.3 ms at worst, and 8 of 8 while it filled in a form, with nothing done afterwards. No request was late,
in 16.

## Forms on screens it has never seen (2026-12-22)

The requests above were used to find mistakes, so they say little about new screens. For an honest number there are two new
files. `bench/details-blind.txt` has 24 requests on four screens, and only its totals were ever looked at.
`bench/details-2.txt` has 38 on eight screens, for finding mistakes.

| | before | now |
|---|---|---|
| blind | 13 of 24 | 17 of 24 |
| second file | about half | 30 of 38 |
| first file | 30 of 34 | 30 of 34 |
| 20 real requests | 14 | 17 |
| 24 real requests from round 21 | 21 | 21 |

None of the 373 requests for one thing does several. The other benchmarks stayed the same. The totals of the blind file were
looked at after each change, so a little of its gain may be luck.

- **A second, short question** about what is left over. The model overlooks things in long sentences. The screen is still in
  its memory, so that takes 0.1 to 0.2 s, and it only happens if something is left.
- **Little words say where something belongs**: "from Monday" is for "From day", "20 km" for "Distance in km", "at 5" for
  "Time", "no onions" turns "Without onions" on. An entry of a list with exactly your words needs no question.
- **Titles are complete.** The model makes "garage" of "call the garage". Now the words around it belong to the title, unless
  they are for something else. Days and numbers never do.
- **The buttons of the browser are left out.** The same form got 5 of 6 as an app and 1 of 6 in Safari. "Share", "New Tab"
  and the like only distracted. As web pages, 75 of the 96 requests are right now, before it was 69.
- **Faster**: the pointer flies in 0.06 to 0.19 s instead of 0.09 to 0.22 s, and it already sets off for the next thing while
  a list still closes. The same ten requests take 1.36 s on average, before it was 1.61 s. Of what is left, 0.3 s per list is
  the time Safari takes to close it.
- Tried and left out: a fifth example in the lesson (it only moved the mistakes), and shorter answers from the model, like
  "#3 = 20" (13 of 24 blind) or only names (16 of 24). They were hardly faster.
- Not solved: "with a cat" does not tick "Pets welcome", but it says so. "This one is for work" does not find the list with
  "Work" in it, because that only shows when the list is open. "Make it for eight" takes 8 pm.

Stop: 60 of 60, 9.3 ms at worst, and 8 of 8 while it filled in a form. No request was late, in 16.

## Lists that pages draw themselves (2026-12-22)

Many web pages do not use the lists that the browser brings along, but draw their own. Enchant could not choose in any of
them. There are four new test pages. The requests for each were written before the first run.

| | before | first run | now |
|---|---|---|---|
| 16 requests: a sofa shop, a flight search, a job form | 0 | | 16, in each of the last 3 runs |
| 8 requests: four more ways to build a list, like popular toolkits do | | 1 | 8 |
| 20 real requests from round 22 | 17 | | 19 |
| 24 real requests from round 21 | 21 | | 20 and 21 |

The mistakes in the first two rows were found and fixed with these same requests, so new pages will do worse than that. The
"1 of 8" shows by how much: that page came after the first 16 were right.

- **One idea for all of them**: what appears on the page after a click on a list is what there is to choose. That needs no
  knowledge of how the page was made.
- **Names**: "Delivery Every week" is the list "Delivery" with "Every week" in it, and words with a ▾ behind them are a list.
- **A list that stays closed gets the space key**, because some only open for the mouse or a key. The mouse is not needed.
- **Fields that offer something while you type** (country, team) get a click on what fits, because many forget the text
  otherwise.
- **It looks into closed lists before it gives up.** "This one is for work" finds "Work", and "I will pick it up myself"
  finds "Pick up in the shop". An entry with exactly your words is taken at once. Otherwise there is one question about all
  of them. The list that you named comes first.
- **"For eight" is how many people**, if there is a list for that. A list that shows a number takes only numbers, so "with a
  view" is no longer a number of rooms, and "for two nights" neither.
- **A verb alone**, like "search", presses the only button that starts with it.
- **A rare mistake of macOS**: while any app starts or quits, it says about 2% of the time that a running app is not there
  (20,894 of 927,350 questions; none without that). Enchant then said "Safari was closed". Now it keeps hold of the app.
- Tried and left out: ticking a box you did not name because of the second question. It ticked "Pets welcome" for "a cat" once
  more, and a wrong box once more.
- Speed: one choice takes about 0.5 s, and 17 of the real requests take 1.12 s on average, before it was 1.24 s.
- Not solved: "for one night" and "with our dog" are said to have no place. Once, a text did not arrive in its field, and
  Enchant said so. That was 1 of 657 texts. It did not happen again in 30 tries, and neither other apps that start nor one
  that comes to the front cause it. A list without any name of its own is only known by what is chosen in it.

The other benchmarks and the form files stayed the same. Stop: 20 of 20, 8.8 ms at worst, and 16 of 16 in the middle of forms
and lists. No request was late, in 16.

## Controls that pages build themselves (2026-12-22)

Rows with their own buttons, counters with − and +, sliders and calendars. There are five new test pages: a cabin, a movie
list, notes, a team table and a shopping basket. The requests for each were written before the first run.

| | before | first run | now |
|---|---|---|---|
| 24 requests: cabin, movies, notes, team | 11 | | 24 |
| 12 requests: the shopping basket | | 4 | 11 |
| 16 and 8 requests of the last round | 16 and 8 | | 16 and 8 |
| 20 real requests from round 22 | 19 | | 19 |
| 24 real requests from round 21 | 20 and 21 | | 21 |

The basket came after the 24 were right, so its 4 of 12 shows what to expect from a new page. Its mistakes were then found
and fixed with these same requests. For one of the 24 ("Invite mia@example.com as an editor") I had expected that it sends the
invitation. It asks first, and that is what it should do, so I changed what counts as right.

- **Rows**: "Pin the note about the garden" only looks at the row with those words. If the button there starts with your verb,
  no model is needed.
- **Amounts**: "three of the green tea", "one more adult", "no tip" and "a 15 percent tip" are each for one counter or slider. If
  your words say which one, it is set at once, in about 0.05 s instead of 2 to 3 s.
- **Sliders and counters are set, not clicked.** Before, a click on a slider counted as done with a wrong number.
- **Calendars**: it reads which month is open, turns the pages and takes the day. It knows "tomorrow", "next Friday", "the 12th"
  and "2/3/2027".
- **Lists in a table** have the name of their column, and a list in a row is only used if you named that row. Before, "Make Ben
  an editor" could change someone else.
- Speed: the 11 requests that worked before take 0.39 s on average instead of 0.66 s. All 24 take 0.45 s instead of 1.30 s.
- Not solved: "in the evening, after 5 pm" takes "12 pm to 5 pm" instead of "5 pm to 9 pm". Calendars that are always open,
  arrows without a name, and dates in other languages were not tried.

The other benchmarks stayed the same (one more right with boxes). Stop: 40 of 40, 10.2 ms at worst, and 21 of 21 in the middle
of forms, lists, counters and calendars. No request was late, in 16.

## Days and times (2026-12-22)

Calendars that are always open, the browser's own fields for a date or a time, fields where you type a date, rows of days, time
slots, and words like "after 5 pm". There are six new test pages: a dentist, a car rental, a form for an event, a cinema, a museum
and a swim club. The requests for each were written before the first run.

| | before | first run | now |
|---|---|---|---|
| 24 requests: dentist, car, event, cinema | 3 | | 24 |
| 12 requests: the museum | | 4 | 12 |
| 12 requests: the swim club, after the museum was fixed | | 6 | 12 |
| 24 and 12 requests of the last round | 24 and 11 | | 24 and 12 |
| 16 and 8 requests from round 24 | 16 and 8 | | 16 and 8 |
| 20 real requests from round 22 | 19 | | 19 |
| 24 real requests from round 21 | 21 | | 21 |

So on a page it has never seen, expect about half of such requests to work at first. Once a page was used to find mistakes, its
number only says that those are gone.

- **Days and times need no model.** The app finds them in your words and puts each in its place, in the way the field wants it.
  Only the rest goes to the model. A date or a time in a field takes about 0.1 s.
- **The browser's own date fields** take no text and no value. Each part of them goes up or down in steps, which takes 1 ms a step.
  Pages often only hear of it if the last step is a key, so it is one.
- **Buttons for days come before fields for something special.** On the swim club's page, "What is on on Sunday?" first wrote
  Sunday into "Date of birth" and called that done. Now a birthday is never next week, and a field that says what it is for only
  counts if you named it or if there is no better place.
- **Another day than yours is never clicked in a calendar.** For "on the 30th" the model once took the 29th.
- **Most of a month can be over.** Then the calendar has no 1st, and it could not find any day in there.
- **Counters** whose "+" moves a little as the number gets wider stopped after one step. They go on now.
- **Tabs**: if nothing on the page fits, a second question also has the browser's other tabs. It could then still choose something
  on the page. Now it can only choose a tab.
- Not solved: fields for a week, a month, or a day and a time in one; "every Friday" (the model decides); the names of the parts
  of a date field in other languages; Chrome's date fields; a day or a time in one row of a table.
- Speed: the 24 requests take 0.41 s on average, and half of them less than 0.32 s. On a calendar that does not tell that a day
  was chosen, 0.6 s are spent waiting for something to change.

The benchmarks are the same as in the last round. Stop: 40 of 40, 12.1 ms at worst, and nothing changed after 12 stops while a
date was being set. No request was late, in 16. One of my own pages was wrong as well: its reset confused Safari, so a right
choice in a list counted as wrong. A click by a person would have done the same. I fixed the page.

## Ordinary pages (2026-12-22)

Eleven new test pages of the kind people use every day: a shoe shop, account settings, orders, a support form, recipes, a team, a
video course, homes to rent, a dinner order, photo albums and a library. The 88 requests are said the way people talk ("we are
six", "one more salad", "nothing older than 2010"). They came in three sets, and each set was written before its first run.

| | first run | now | asks you first, and rightly so |
|---|---|---|---|
| Set A, 32 requests | 20 | 30 | 1 more |
| Set B, 32 requests, after A was fixed | 21 | 28 | 2 more |
| Set C, 24 requests, after B was fixed | 14 | 21 | 1 more |

So on an ordinary page that it has never seen, about 60 % of such requests work at first (63, 66 and 58 %). **That did not get better from A to
C**: the fixes help on the pages they were made for and on the older ones, but a new page still brings new wordings.

- **A time is never an amount.** "A tiramisu for 8 pm" ordered eight of them. Now it is one, for 20:00.
- **Safari's own list of tab groups stays closed unless you name it.** In a test, "this one is for work" opened it and showed one of
  the person's tab groups in the test window. The group itself was not changed, and the window was put back. The same had happened
  once before, with another request. Then only the limit was raised. Now it is a rule, for all that belongs to the browser.
- **Counters**: "One more" and "One less" are understood. "1" is narrower than "0", and Enchant took it for another thing, so it
  stopped after one step.
- **A little more or less** ("a bit louder", "make the pictures smaller", "one size smaller") needs no number and no model.
- **At least and at most**: "between 600 and 900", "not more than 1200", "nothing older than 2010".
- **Cards** with their button above the title belong to that title now. A word that is all over the page does not tell which card.
- **A button that is named at the end** ("... and check availability") is pressed if the model forgot it.
- **Date fields** failed about once in ten times, because Safari was sometimes slower than the next step. Now 40 of 40, as fast as before.
- Not solved: questions ("How long does delivery take?", "Who has not answered yet?"); "I'm done with this lesson"; "the letters
  should be big" makes the text of the browser bigger; what a page opens below the edge of the window is not seen; "not spicy at
  all" needs the picture, takes 3 s and does not always work.

**The model.** The older and twice as big Mage-VL-Cowork was asked the same 63 questions about these pages. It named the right thing
in 38 of them, MAI-UI-2B in 52, in half the time. So MAI-UI-2B stays.

**A correction.** My test runner only looked at the page and not at what Enchant said. Of 1,276 requests that counted as right in all
rounds, 17 had ended with "I found no place for ...". One was in the final numbers of round 25 (23 of 24 instead of 24; it was fixed in
round 26) and one in the four requests before sending something. Now both have to be right.

The older requests are where they were: 24 of 24, 12 of 12 and 12 of 12 from the last round, 24 and 12 from round 25, 16 and 8
from round 24, 19 of 20 from round 22, 21 of 24 from round 21, and nothing was sent without a question. The benchmarks differ by
one at most. Stop: 40 of 40, 9.6 ms at worst, and nothing changed after 12 stops in the middle of something. No request was late, in 16.

## Two agents: one works, one reads (2026-12-23)

"The single model doesn't have to do everything." So questions now go to a second agent. The *worker* controls the Mac as before. The
*reader* gets the page as text, answers in the bar and has no hands. Which one is asked is decided by the words of the request, in no
time and without a model; when in doubt it is a command. If the page has no answer, Enchant may open one thing that is about it, a link
or a tab, and only if that needs no permission. Then it reads once more.

**The reader** is the language model that is part of macOS 26, in a small program of its own. Nothing had to be downloaded. The worker's
model steps in if that one refuses or is not there.

| Questions about pages | right | made up an answer | missed one |
|---|---|---|---|
| 72 that were used to choose the model and the rules | 69 | 1 | 0 |
| 60 new ones | 50 at first, 54 after general fixes | 1 | 2 |
| 37 more new ones | 33 at first, and still | 1 | 0 |
| The first 72 with only the worker's model | 62 | | |

So of questions it had never seen, 83 of 97 were right (86 %). The middle one takes 0.8 to 0.9 s in the benchmark. In the app it is
slower: 1.8 s in the middle of nine answers, the slowest 4.4 s on the long page before it was read in two steps. Four answers that needed
something opened first took 2.2 s in the middle. After a pause the reader is slower than with one question right after the other.

- **Numbers are checked.** A number in an answer has to be on the page or in the question, or follow from them (2 tickets of €12 are €24).
  Otherwise the other model is asked, and if that does not help there is no answer.
- **Long pages** are read in two steps: first only what is about the question. A page of 90 parts went from 4.4 s to 1.8 s.
- **What leads to an answer** is mostly known by name: delivery is behind "Shipping". A table of eleven such topics comes first and the
  model second. On the 63 questions the table was made for: 51 right and 2 wrong, before 41 and 6. On 33 others about pages written
  before the table: 31 right and 1 wrong, before 17 and 6. The same person wrote both, so a stranger's pages will do worse.
- **Stop** works while it reads: 4 of 4, about 15 ms after the key.
- **The shortcut** is Control+Option+Space now. ChatGPT opens with Option+Space, and macOS gives that to both.

**The older requests** still do what they did. On the ordinary pages: 30 of 32, 29 of 32 and 19 of 24, and 1, 2 and 1 more are asked first,
rightly so. Of two older sets 17 of 20 and 16 of 16. Six of the misses were also run with the version from before, and it did
exactly the same. Of 240 older requests 7 count as questions now. "Who has not answered yet?" used to change someone's role to
"Viewer" and now changes nothing. One got worse: "What did others share with me?" used to click "Shared with me", and now finds no
answer, because that is a box to choose and not a link.

**Tried and left out.** Reading the rules or the page in advance: not faster. A leaner way to ask the reader: 56 of 60 but 29 of 37, and
slower. Showing the page twice: 2 more right of 169, but 0.2 s slower.

**Weak spots.** Counting ("how many said no?"), sums of several values, and what lies next to each other in a table. "How many books can I
borrow?" was answered with the three that are on loan, although the page gives no limit: the check cannot notice that.

**A mistake of mine.** While tests ran, the person tried Enchant about 15 times and got "I may only work in: Music test ...". My test copy had
taken the shortcut. Now a copy for tests always uses Control+Shift+Space. In the real app, "open instagram" ended with a technical message
because no window was open; it says that in plain words now. Not solved: opening a website by its name, and `text ozan "hey"`.

## Websites by name, and messages (2026-12-23)

Two things the person had tried without success: "open instagram" and `text ozan "hey"`. Both work without a model, by rules.

**Websites.** The addresses come from a list written by hand (about 30 sites) or from an address that is typed, never from a page. An
installed app with that name comes first, then a link or a tab that is on the screen, then the website. It takes 0.1 s until the browser has
the address.

**Messages.** Find the chat, see that it is theirs, write, ask, look once more, send. It asks in every permission mode and every time.

| On three chat pages made for this | Result |
|---|---|
| "ozan", though others wrote about ozan | the right chat, asks after 0.5 s |
| "lambalar krali" for "Lambalar Kralı" | the right chat, 0.5 s |
| "tom baker", who is only found by searching | the right chat, 0.9 s |
| "kerem", and there are two | names both, does nothing |
| Turkish page, "ozan", and there are two | names both, does nothing |
| A message of 80 letters | complete in the field |
| Nobody with that name | says so after 4 s, nothing written |
| A chat with something half written | left as it was |
| `text ozan "hey" on instagram` from another page | goes to the messages first, asks after 0.6 s |

In all of these nothing was sent, because the question was never answered: only a person may do that.

**Not tested.** Sending after a real yes. In the unit tests a pretend person says yes, and on the test pages the click and the Return
key do send. The real Instagram and WhatsApp were not tried either: that would need messages to real people.

**The older requests** do exactly what they did: 30 of 32, 29 of 32, 19 of 24, 17 of 20 and 16 of 16. The benchmarks are the same as well: 63
of 64 and 15 of 16. 469 core and 82 Mac tests pass.

**Only in English.** "ozan kaya ya yaz ..." is not understood as a message yet. Names and pages may be Turkish.

**Found on the way.**
- macOS turns "hey" into "Hey" a moment after typing. The check after the yes would have refused to send that. Capital letters, quotes,
  dashes and dots do not count as a different text any more, but another word does.
- With "Ozan Demir" open and an "Ozan" in the list, the open chat was taken. Now exactly this name comes first.
- On the first page of Instagram a name leads to pictures. Now it goes to the messages before it looks for anybody.
- After opening a website, the next step looked at the page from before. Now it waits for the new one.
- Of 4,917 lines from older tests, no request is taken for a message or a website by mistake.

**A mistake of mine.** One test said "on whatsapp", and WhatsApp is installed on this Mac, so the app was started. Enchant refused to work in
it. Copies for tests do not start apps any more.

## The screen first, and getting around websites (2026-12-23)

With Instagram on the screen, "open messages" opened the Messages app. The log of that morning shows why this and six more requests failed:

| What was said | What happened | Why | Now |
|---|---|---|---|
| "go to messages" | opened the Messages app | an app with that name always won, before the screen was read | the screen comes first |
| "open my dms" | not found | only the exact words on the page counted, and the link says "Direct messaging - 0 new notifications" | 39 places with their usual names, and with the address a link leads to |
| "go to messages in instagram" | not found | "in instagram" was only understood for messages with a text | works for every request |
| "text burak in instagram" | not found | there was no text | opens the chat |
| "open instagram and text burak" | not found | the page was still loading, and it looked for a button called "Text burak" | goes to the messages right away, and waits for the page |
| `text ozan "gm"` | "The screen changed." | the search field moves when the cursor gets there | looks for the field again |
| "text burak goodmorning" | "The chat with burak did not open." | it did open. After that, Safari leaves the whole chat out of its list of the page, with the field in it | also looks at what has the cursor and at three places of the page, and reads what was left out |

**Checked without the screen.** 509 core and 86 Mac tests pass. 24 requests with two or three steps, like "search for red lamps on amazon and
open the first one", are all split correctly. Of 4,818 lines from older tests, 20 are understood in a new way, all of them places like
"open the calendar". The benchmarks are the same as before: 63 of 64, 15 of 16 and 12 of 12, 69 of 72. The addresses of the public pages
in the list exist. Those behind a login could only be seen to ask for one.

**Found on the way.** The word "open" alone would have ended the program with the first version of this. Now a test tries every part of twelve
requests.

**Tried on the screen.** 25 of 25 requests work on copies of Instagram, YouTube and Amazon in a window made for this, in 0.06 to 1.4 s. The
older 124 requests on other pages give the same results as before: 30 of 32, 29 of 32, 19 of 24, 17 of 20 and 16 of 16.

What went wrong at first, and now has a test:

| What was said | What happened | Now |
|---|---|---|
| "open messages" right after a window opened | opened the Messages app, because an app has no page yet when it is first asked | looks a second time |
| "search for red lamps on amazon" on the Turkish page | did not find the search field, "Ara" | knows it in some more languages |
| "open my profile" | opened somebody else's | only the picture beside the other places of the site, or "not found" |
| "text buraktan7" | found nobody | also finds user names in search results |
| "open the first one", "play the third video" | the model guessed, and was wrong | counted on the page. Menus do not count |

**On the real Instagram,** as the person allowed: only its page, with all names and texts blanked out before they were read, only a search for
"burak", and nothing was written. "text burak" opens the right chat from the inbox (5 of 5, 1.4 s) and from the search results (once, 1.3 s).

One try there opened the wrong chat: a group without a name, where the list of who is in it begins with the same letters. Enchant took that
for the name, and then said that it was done. Now a list of user names is no name, and if the name above an open chat is not the right one, it
says that it could not check it. Before a message is sent it already said so, and asked.

**Not tested yet.** Sending on a real account. Chrome, Edge and Brave. Websites in other languages than English and Turkish.

## Sending, and typing mistakes (2026-12-23, evening)

The log had not one question before sending in it, so until then no message had ever got that far. Why:

| What was said | What happened | Why | Now |
|---|---|---|---|
| "text burk" | searched for "burk" | only the exact name counted | the closest name on the screen comes before the search |
| "message lambalar krali" | searched, though the chat was on the screen | the same | opens "lambaalr krali" |
| "send the message" | clicked on chats and old messages | there was no procedure for it, and a model guessed | sends what is written in the open chat, after a question |
| `text him, "hi"` | wrote "hi" and said it was done | "him" was not understood as a person | means the open chat, and asks |
| `write "hi"` | not found, or slow | a model looked for the place | goes into the open chat, if its field is empty |
| "message ozan" | stopped in a second list | that list shows who wrote each message, not who the chat is with | every row of it leads to the chat |
| "message lambaalr krali" | "could not check that it is with" them | the name is inside a link with a name of its own | reads what is inside |

How many mistakes are allowed depends on the length: none up to three letters, one up to seven, two from eight. The first letter has to be
right, or swapped with the second. If several names are equally close, Enchant names them and stops. The question before sending always says
whom the message is for and, after a mistake, what was written.

**Checked without the screen.** 526 core and 86 Mac tests pass. Of 6,682 lines from older tests one is understood in a new way: "click Send".
The benchmarks are the same as before: 63 of 64, 15 of 16 and 12 of 12.

**Tried on the screen, on a copy of Instagram.** 12 of 12, in 0.02 to 3.5 s, with nine messages sent to the right person. For this a separate
test copy answered the question with yes by itself, only in the window made for this. That code is not in the app. The 25 requests from this
morning all work, and of the older 124 the same 13 fail as before.

**Found on the way.** "Send it" would have pressed Return in a contact form, because such a form has a big text field too. Letters and forms are
now left alone. The test tool typed into the person's own Enchant if that was running as well. Now it only types into its own copy.

**Not tested yet.** Sending on a real account, and WhatsApp apart from its way of writing names. Voice.

## Scrolling, and things that are out of sight (2026-12-23, night)

**Why it could not scroll.** Enchant moved the scroll bar of the largest part of a window. On Instagram the chat and the list of chats
scroll on their own and have no such bar, so nothing moved, and it still said "Done". It also only knew "scroll down" and "scroll up".

**How it scrolls now.** It turns the wheel over the right part, but only for that one window: your own pointer stays where it is. It looks at a
few things on the page to see how far they really moved, stops when the page ends, and never says "Done" if nothing moved.

| What was said | What happened | Now |
|---|---|---|
| "scroll up" in an open chat | nothing, but "Done" | the chat scrolls, or the list if you say so |
| "scroll slowly down", "a little", "two pages" | not understood | a screen in 4 s, a quarter of a screen, two screens |
| "scroll until you see the reviews" | not understood | goes there, also in a feed that loads more on the way |
| "add the oak lamp to the cart", further down | the model took one that you could see, or nothing | brings that lamp up and clicks its button |
| "open the chat with jale ek", far down the list | searched, or not found | brings her up in the list |
| "open jale", with five people of that name | took the first | names them and asks |
| "select paper 07" in a long Finder list | not found | also reads the rows that are out of sight |

**Checked without the screen.** 575 core and 89 Mac tests pass. Of 6,682 lines from older tests only those about scrolling are understood in a
new way. The benchmarks are the same as before: 63 of 64 and 41 of 48, 15 of 16 and 12 of 12.

**Tried on the screen, in windows made for this.** 24 of 24 orders on a shop, a chat and a feed, each checked by where the page really was
afterwards. A short scroll takes about a second, and jumping to something that is known 0.3 s. The mouse did not move in any of them.
Stop ends "keep scrolling" at once. It also works in the Finder and in TextEdit. The 25 requests on copies of websites and the 12 about messages
all work, and of the older 124 the same 13 fail as before.

**Found on the way.** At the end of a list it tried eight places for 6 s before it said so; now it is one. "Go back, scroll up" was read as one
order. "Scroll down and click Next page" could lose its second half.

**Not tested yet.** The real Instagram in Safari, and Chrome, Slack and other apps that are not made with Apple's own parts. The wheel for one
window uses a function of macOS that Apple does not document. If it is missing one day, Enchant says that there is nothing to scroll.
Very slow scrolling to something far away takes its time: 25 s over five screens.

## fn+Enter opens the bar (2026-12-23, night)

The bar opens with fn+Enter now, and still with Control+Option+Space for keyboards without an fn key. With fn held, Return arrives as the Enter
of a number pad, so Enchant asks macOS for both forms, each only together with fn. Measured with pressed keys in a window of its own: both forms
open the bar and close it again, and Return and the number pad alone still go to the app in front. With a new text in the bar, fn+Enter sends it.
A text that is left from the last time is not sent that way, because pressing it twice would repeat a request by accident.

**Not tested yet.** The keys were pressed by a program, not by a finger on a real keyboard.

## A tenth of the memory while it waits (2026-12-23)

| Memory of the model | Before | Now |
|---|---|---|
| While you do not use Enchant (after one minute) | 4.6 GB | 0.2 GB |
| While it works | 4.6 GB | 2.5 GB, up to 2.8 GB with pictures |

- **One room for all.** Each of the seven conversations had room of its own, 3.9 GB together and mostly empty. Now they share 1.8 GB.
  7 places with a very full screen in each still fit. With a third less room, two of them pushed each other out (2.4 s to read again).
- **It sleeps after a minute.** Enchant wakes it as soon as the bar opens, while the screen is read and you type. That takes 0.55 s.
  Its lessons come back from files (0.36 GB in `~/Library/Caches/Enchant`) in milliseconds. Learning them again took over a second.
- **The answers are the same.** All 288 requests of the four benchmarks end as before, also right after waking. In the menus three
  answers moved by 0.01 in how sure they were.
- These numbers are what Activity Monitor shows. While awake, the model file itself (1.8 GB) is in memory as well, before and now.

## Voice (2026-12-23)

The recognition is Apple's `DictationTranscriber` (macOS 26), on this Mac. The other engine, `SpeechTranscriber`, takes no list of
names and wrote "Hey and Chant". All tests used sound files, not the microphone and not a real person.

| Test | Result |
|---|---|
| 10 sentences by 3 English voices | 29 of 30 right |
| "Stop" by 10 English voices at 5 speeds | 50 of 50, 0.16 s after the word in the middle, 0.52 s at worst |
| 5 sentences each with a loud fan or music behind them, one voice each | 20 of 20 |
| Commands, "Hey Enchant", a spoken stop and other talk on test pages | 6 of 6 |
| "No", "yes", "I said yes to them yesterday", and "yes" after 12 s, when asked before sending | 4 of 4 |
| From the end of the sentence until it is done | 0.8 to 2.4 s, of which 0.7 s wait whether you go on |

- **Cost:** 6 MB for the ears, and up to 27 MB in macOS while you speak. Listening to a quiet room takes 0.4% of one core. The
  microphone itself is not in these numbers.
- **Each sentence gets a recogniser of its own.** One that goes on turned short sentences into dots.
- **Names have to be known before the sentence.** They come from the screen a moment later, so it hears the sentence again from its
  beginning. Instagram's rows begin with "user-profile-picture", which hid the names at first.
- **Not tested:** a real microphone, a real person, and whether a "yes" from this Mac's own speakers is filtered out.

**Turkish.** The recognition only knows English here. Names in an English mouth work ("Burak" 3 of 3). With an artificial, strong
Turkish accent only 8 of 24 sentences were right, 2 of 16 with a Turkish name, and "stop" became "skip". Respelling the names did
not help. Sentences glued together from two voices are no test: it even dropped "Peter".

### A recogniser for many languages (2026-12-23)

Qwen3-ASR 0.6B (Q8, 1.0 GB on disk) on `llama-server`, against Apple's English one. The same sound files and the same names for both.
All voices are artificial. The voices with other accents read English with the rules of their own language, which is harsher than
most people sound.

| Test | Apple, English | Qwen |
|---|---|---|
| 24 sentences, strong Turkish accent | 10 | 15 |
| 56 sentences, seven accents (French, Italian, German, Spanish, Turkish, Polish, Romanian) | 21 | 24 |
| Of these 80: the 37 with a Turkish name | 5 | 11 |
| Of these 80: the 43 without | 26 | 28 |

- **Cost:** 0.8 to 0.9 GB while loaded. An answer takes 0.08 s in the middle and 0.35 s at worst, after the sentence has ended.
- **Left to choose the language itself**, it took accented English for Polish, Arabic or Russian: 1 of 24 right. It has to be told.
- **It can make things up.** Sometimes it reads out the list of names, or the instruction, instead of what was said.
- **Turkish sentences:** 4 of 10 exactly right, most others off by a letter or two. "Dur" became "Düş".
- **Not built in.** It helps with names, but not enough for 0.8 GB and made-up text. A real voice has to decide this.

### Any language (2026-12-23)

Six commands ("Scroll down a little", "Close this window", "Turn on dark mode", "Open Safari", "Stop", "Write hello to Burak") in 16
languages, each read by an artificial voice of that language: 96 sentences. "Nearly right" means at least 80% of the letters.

| Step | Result |
|---|---|
| Hearing: Qwen3-ASR 0.6B finds the language itself | language right 69, words nearly right 63 |
| Hearing: Qwen3-ASR 0.6B is told the language | words nearly right 75 |
| Understanding the right words: Apple's model on the Mac | 89, 0.43 s |
| Understanding the right words: the model that works the screen | 83, 0.05 s |
| Understanding what Qwen heard: Apple's model / the screen model | 74 / 67 |

- **The language has to be narrowed down.** Free to choose, it wrote Italian in Arabic letters. The person's own languages are enough.
- **"Stop" is no job for a model.** "Dur", "Para", "Pare" and "Fermati" were misunderstood. These words belong in a fixed list.
- **Mistakes can be the opposite:** "open Safari" in Hindi became "Close Safari". So it has to show what it understood.
- **Messages must not be translated.** "Escribe hola a Burak" has to send "hola".
- **Names by sound** (any alphabet to plain letters, letters that sound alike count as the same) are a help, not an answer: half a name can
  fit another name better, and "Open the door" sounds like "Dora". Only where a name belongs, and it has to ask if unsure.

### Several languages side by side (2026-12-23)

**How others did it.** Google Assistant (2018) runs one recogniser per language at the same time and ranks the results by the language
that was detected, how sure each recogniser is, and what is known about the person. Amazon describes the same. Apple's dictation
research uses which dictation languages are installed to tell the language. For foreign names, Google turned their sounds into English ones.

- Google: https://research.google/blog/teaching-the-google-assistant-to-be-multilingual/
- Amazon: https://arxiv.org/abs/2007.03900
- Apple, language: https://arxiv.org/abs/2001.11019 and names: https://arxiv.org/abs/2409.15353
- Google, foreign names: https://arxiv.org/abs/1906.09292

**The same with Apple's `DictationTranscriber`:** English, Turkish, German, Spanish and Italian hear every sentence, and the one that is
most sure of its words wins. Artificial voices, 30 English sentences and 24 in the other four languages.

| Test | Result |
|---|---|
| Words nearly right, all 54 | 46 (48 if it knows the language beforehand) |
| Of these, the 30 English ones | 28 (29) |
| The 24 others: Apple side by side / Qwen on its own | 18 / 8 |
| English and one other language: language right | 32 to 35 of 36 |
| Time for a whole sentence, 1 / 2 / 5 languages | 0.25 / 0.26 / 0.32 s in the middle |

**Names** (37 English sentences with a Turkish name, eight accents, 40 similar names on the list):

| Way | Right | Wrong |
|---|---|---|
| English only | 7 | 3 |
| Any of English and Turkish caught a name from the list | 21 | 2 |
| Any of the five caught one | 23 | 1 |

- In 3 of 90 sentences without a name it heard one ("Ali", "Can"). So a name only counts where the command needs a person.
- Giving Apple's recogniser the sounds of the names, as Google did, changed nothing: 8 of 37 against 9 (16 names on the list).
- How much the text looks like its language is no help for short commands. How sure the recogniser is works best.
- The four languages take about 2.5 GB on disk together.

### Built: any language (2026-12-23, night)

All of this is with computer voices, five languages at once unless it says otherwise.

Which language it was (the first sentence, so it cannot know from before):

| Sentences | Right |
|---|---|
| English with foreign accents, 80 | 70, and 77 if only English and Turkish are on |
| Turkish, German, Spanish and Italian of the first test, with some English, 54 | 50 |
| New short ones in all five, 71 | 68 |

These settings were chosen on the same sentences, so expect a little less.

Understanding, without the errors of the recogniser:

| Way | Commands in 16 languages (110) | Messages word for word (28) |
|---|---|---|
| Apple's language model | 95 | 17 |
| The worker alone | 104 | 22 |
| Apple's translator alone | 99 | – |
| Translator and worker, 0.2 s | 108 | 28 |

With what was built in the end, on these and new ones together: 131 of 135 commands, 37 of 40 messages, 9 of 12 texts to type or to
search for. The translator never mixed up opposites like on and off.

Live, spoken into a test copy, only in my own test window: 10 of 10 in English as before, and 17 of 19 in other languages. In one,
the recogniser missed the name in "Escribe hola a Burak", and Enchant typed "hola" instead of asking who. Another one, "Leg es in den
Warenkorb", did nothing once and worked the other 6 times. The reason was not found. The listening program got it right 44 times out of
44. The older checks are as before: 25 of 25, 24 of 24 and 12 of 12.

What it costs: while it waits, Enchant and its two helpers need 43 MB and less than 1% of the processor. While you speak in five
languages, macOS itself uses about 0.75 GB more, and gives it back within 20 seconds. The translator of macOS keeps about 0.3 GB once
it was used.

**Not tested:** a real microphone, a real person, loudspeakers playing meanwhile, a real download from the menu (only the question, and
Cancel).

## Long tasks: a prototype (2026-12-24, night)

36 tasks that need several pages ("Move the team lunch to the day after the dentist appointment"), checked by what really changed.
Everything below is a prototype in a simulator of my own test pages (`bench/long`). It is not in Enchant yet.

| Way | Right |
|---|---|
| Enchant today, in the test window | 0 of the first 10 of set a |
| One model that decides every step (MAI-UI-2B) | 1 of the 5 it got to |
| The same with Mage-VL-Cowork 4B, or with Apple's model | 0 of 1, and 0 of 3 |
| A plan first, and code for the rest | **31 of 36**, 1 to 5 s each |

- **When it was first tried on tasks it was not made with, it did 4 of 12 and then 3 of 12.** All 36 were used to improve it since,
  so 31 says little about new ones. A new set comes next.
- **The small model plans well and steers badly.** It writes "each files larger than 100 MB / do delete it" in 0.2 s. Left alone, it
  forgets what it did and goes round in circles. So it plans once, and code does the loops, the numbers, the dates and the memory.
- **Models make things up.** Apple's wrote a phone number that did not exist. Now a text may only have words that you said or that it read.
- **Rules that came from dangerous mistakes:** delete, send and buy are only pressed if you asked for that; a message goes to the
  person you named; an empty message is not sent; if the plan lost some of your words, nothing is done.

**Later that night, with a third app (`travel.html`, set e):** 4 of 12 at the first try, so no better on unknown apps than before.
After work on it 47 of all 48. The 48 are all known by now, and only a first try on a new app says how good it is.

**The same in Enchant's own code** (`task/long`, not yet used by the app): 47 of the 48 known tasks in the simulator, 0.2 to 6 s each,
with the same miss as the prototype.

## Long tasks (24 December 2026)

Seven small sets with 12 tasks each (`bench/long`), such as "Move Clara's lesson to the time she asks for in her letter". Everything
ran in real windows, but only in my own test pages, with a test copy that says yes by itself there and pretends it is 4 January 2027.

| | First try, app never seen | After work on it |
|---|---|---|
| Four older sets (a, b, d, e) | set b 4, d 3, e 4 of 12 | 48 of 48 |
| Music school (f) | 3 of 12 | 11 of 12 |
| Car workshop (g) | 2 of 12 | 9 of 12 |
| Library (h) | 6 of 12 | 12 of 12 |
| Hotel (i) | 2 of 8 | 8 of 8 |
| Sports club (j) | 0 of 8 (*) | 8 of 8 |
| Two apps, first set | 4 of 8 | 8 of 8 |
| Two apps, second set, with lists | 2 of 10 | 10 of 10 |
| Two apps, third set, hotel and TextEdit | 0 of 4 | 4 of 4 |
| Two apps, fourth set, club and TextEdit | 0 of 4 (*) | 4 of 4 |

(*) My club page had a bug in two buttons at the first try, which may have spoiled up to three of these twelve tasks.

The first tries of b, d and e ran in the simulator, all other numbers are from real windows. The first column is what to expect in an app that nobody tuned for: between none and one task in two. The second shows that the machinery works
when the small model understands the page. Rules alone do not close that gap. A task takes 4 to 23 seconds.

Wrong changes matter more than misses. At the first try, 3 tasks in the school and 3 in the workshop changed something that nobody
asked for, like calling off a lesson, and one stopped halfway and said it was done. After the new rules for forms and buttons, none of
the 84 tasks changed the wrong thing. One still writes an unclear message, which you see before it is sent.

A 4B model that was already on the disk was worse in the same engine (1 and 2 of 12) and slower.

Tasks across two apps work since 24 December, such as "Look in TextEdit which book Mira wants, then lend it to her in WebTest".
Only what was found out goes along, not files or pictures. At the first try, two of the eight wrote a wrong or incomplete text, and one
did half and said it was done.

The second set has lists, such as "Order everything in WebTest that is on the list in TextEdit". At the first try it made one dangerous
mistake: "write the name of the customer" became "pay", and an invoice was marked as paid. Since then a plan may only pay, delete, buy,
send or cancel something if your own words say so. Otherwise it stops and asks you to say it in another way.

## A bigger model as the planner, and less memory (24 December)

Qwen3.5-9B (6.2 GB, 4 bits) wrote the plans, and MAI-UI-2B did the rest as always. The 40 requests for plans and the two new apps, a
bakery and a property manager, were written before either model saw them. All in the simulator.

| | MAI-UI-2B plans | Qwen3.5-9B plans |
|---|---|---|
| Good plans | 34 of 40 | **38 of 40** |
| Time for a plan, middle | **0.2 s** | 1.9 s |
| Bakery, first try | 3 of 12 | 4 of 12 |
| Property manager, first try | 6 of 12 | 5 of 12 |
| Seven older apps | **77 of 84** | 67 of 84 |

Its plans are better, but no more tasks get done in a new app: 9 of 24 with both. What goes wrong there is reading the page and finding the
right line, not the plan. The older apps were tuned with the small model, so that row is not a fair comparison.
Letting the 9B do everything got 1 of 24, but that is no verdict on it: often it wrote its thoughts into the answer, because the questions
are made for the small model. It is not used in Enchant.

**Memory.** What the model remembers is now kept in a compact form (`-ctk q8_0 -ctv q8_0`):

| | before | now |
|---|---|---|
| Awake | 2.5 GB | 1.6 GB |
| Asleep, after a minute without work | 0.2 GB | 0.16 GB |
| Waking up | 0.5 s | 0.45 s |
| Whole tasks, nine apps | 86 of 108 | 86 of 108 |
| Two sets alone, twice each | 40.7 s | 39.9 s |
| Everyday picks, seven tests together | 388 of 473 | 386 of 473 |
| Eight tests with 598 requests, also for things that are not there | 491 right, 34 wrong | 490 right, 34 wrong |
| Icons in pictures | 67 of 96 | 69 of 96 |

The model's file (1.8 GB) is not in these numbers. macOS keeps it in memory while there is room and drops it when something else needs it.
Tried and not used: smaller versions of the model (6 bits: 83 of 108, 4 bits: 69 of 108), and room for 12,288 instead of 16,384 tokens
(0.2 GB less, but three very full screens at once end in an error).

Live, at daa7bd1: everyday 25 of 25, messages 12 of 12, music school 11 of 12, library 12 of 12, scrolling 23 of 24 (24 before). Before
the last fix, at d376a75: a b d e 48 of 48, workshop 9 of 12, hotel 8 of 8, club 8 of 8, two apps 10 of 10 (set Y only).
Close calls can go the other way with the compact form. Two did: a form was filled in and not saved, 3 times in 13, which a rule in code
now prevents. And while it looks for a pink lamp that does not exist it now opens a card, "Glass offer", before it says that it found none.

## Apps it has never seen (24 December)

Two more made-up apps, a vet's practice and a parcel service. The 12 tasks of each were written before Enchant ran on it. The **first try** is
the number that counts: afterwards I looked at what went wrong and changed the code.

| | first try | changed something wrong | now |
|---|---|---|---|
| Bakery | 3 of 12 | 2 | 11 of 12, live 12 of 12 |
| Property manager | 6 of 12 | 2 | 11 of 12, live 11 of 12 |
| Vet's practice | 4 of 12 | 4 | 10 of 12, live 10 of 12 |
| Parcel service | 2 of 12 | 4 | 3 of 12, still open |

That is 15 of 48 on the first try. What was learned from two apps did not help much in the next two, so more small rules are not the way.
Most of what goes wrong is finding the line that is meant, above all in tables where the link is a number and the name is in the next cell.

New: the page that a line opened is about it, whatever its title. Letters about an order go to the person it belongs to, and never to "them".
Nothing is cancelled or deleted on a page that does not speak of it. A day or a time that you name is written by code. A number goes into one
field. "Not paid" is checked on the page with its "not". Older apps in the simulator: workshop 8 to 10, library 11 to 12, the others as before.
Part of that is the simulator: it called plain text fields "text", which the real app does not.

Live, at eec8add: vet's practice and bakery (10 of 12 each). At 030b971, after a fix: the two that failed in the bakery, property manager 11,
workshop 10 (9 before), library 12, everyday 25 of 25, messages 12 of 12. Not run again live: the other older apps, two apps at once, scrolling.
Two runs of the same code can differ by one or two tasks.

## One way to find the line that is meant (24 December)

About seven narrow rules decided which line of a list you mean. Now there is one: it looks through the lists of the app, and takes the line that
says most of your words. Rare words count more, a name or a number has to be there, "truck 3" is not "job 3", and the head of a column counts too.
If two lines fit as well, or only the name fits and the rest is said elsewhere, it takes none. One of the old rules is gone, the others only come
after it.

**A correction.** The simulator tore tables apart, one line for each cell, and the real app does not. With that repaired, the code of the last
section gets 5 of 12 in the parcel service and not 2, and 2 wrong changes and not 4. On the real screen parcels now gives the same result as in
the simulator.

A theatre was the fifth app. Its 12 tasks were written, and the code was saved (78eb863), before Enchant ran on it.

| | first try | changed something wrong | now, simulator | now, live |
|---|---|---|---|---|
| Parcel service | 5 of 12 (corrected) | 2 | 11 | 11 |
| Theatre | 5 of 12 | 3 | 12 | 12 |

All five unseen apps together: **23 of 60** on the first try. The new way did not make that number much better: 5 is as good as before. What went
wrong in the theatre was something else. "Plan a rehearsal" changed an old one, because it did not know that "plan a" makes a new one. The plan
of the model left out which rehearsal. And a line with two people got one letter, addressed to a day. One of the seven was right, but wrote the
day as 2027-01-22. All of these are changed now, so the 12 of 12 says nothing about the next app.

Found live and not in the simulator: a heading that is a link, like the title of a card in a shop or in the news, was only read as text and could
not be opened. Now it can.

Simulator, all twelve apps with 12 tasks: 135 of 144, with 2 wrong changes (workshop: a letter without the day; property manager: the wrong time
of day). Live, at c573a50 to c24d66a: parcels 11 of 12 (one commit earlier, 5d266c6), theatre 11, and 12 with the one that failed run again, vet's
practice 10, music school 11, two older sets and travel 36 of 36, hotel 8 of 8, club 8 of 8, two apps at once 12 of 12, everyday 25 of 25,
messages 12 of 12, scrolling 23 of 24. Not run again live: workshop, library, bakery, property manager, one older set, and sets W and Y of two apps.

## A last look before a change (24 December)

In apps that Enchant did not know, 2 to 4 of 12 tasks changed something wrong. That is worse than not doing it. So now code looks once more
before a button is pressed that changes something, and asks you if one of these is true:

- a name that you said is nowhere on the page, nor on the line that led there;
- a word that you said is on another line of the app, but not here;
- you asked for "a ..." and it would replace what is there already.

It only compares words and asks no model. It asks in every mode, also in the one that allows everything. Letters are shown before they are sent
anyway.

**Does it find them?** The check was put into the code of 78eb863, which had not seen the theatre: it asks before both wrong changes there. The
third was a letter. With the code of 030b971 the same. With 21c761e it found none of the 7 in three apps: most were letters, two did only a part of
what was asked ("every", and one was left out), and one was a new entry without the name. It does not find a fact that was read wrong in a letter
either.

**Does it ask too often?** In the first run it asked in 5 of 144 tasks, each time without need. After that was changed, in 1 of 156, and there it
was right to ask. It was tuned on these apps. Live it never asked in 11 apps.

**The sixth unseen app, a museum.** Its tasks were written and saved (642bbfc) before Enchant ran on it. First try **8 of 12, nothing changed
wrong**, the best so far. All six together: 31 of 72. One app is not enough to say that it is better now.

What was wrong there, and is changed:
- "Give Jonas's tour on 9 January to Edith" led to the question when that tour is, though nobody asked. The step then had the time in it.
- A card whose name is a link did not belong together with the lines under it. In the real app this was so since c573a50.
- "The loan of the bridge" went to the bridge, and not to the list of loans.
- It said "done" when the app had not taken a form. Now it says so.
- "Everyone who" was only the first.

Now: simulator 147 of 156 in thirteen apps, 2 wrong changes (workshop: a letter without the day, property manager: wrong time). Live at c1e1c90:
museum 11 of 12, parcels 11, vet's practice 10, everyday 25 of 25, messages 12 of 12, scrolling 23 of 24. Live at c2829e9: theatre 12, bakery 12,
property manager 11, workshop 10, hotel 8 of 8, club 8 of 8. Not run again live: the three oldest apps, music school, library, two apps at once.

**A mishap in a test.** The page of the museum was missing in the folder of the live window. The window still had a made-up page from another
test, and a link there led to the real help pages of that website. Enchant opened links there, and closed a question about the language. Nobody was
signed in, and nothing was typed or sent. The window can now only load its own pages (tried with a link and with a script), and the test stops if a
page is missing. It showed one more fault: "Cancel the tour" pressed the "Cancel" of that question and said "done". That is changed too.

## The app in its own folder (24 December)

Everything that makes the app is in `app/` now; the guides and `docs/` stay outside. A fresh copy of the repository was built by following the
README, on the same Mac, which had the tools, the certificate and the Rust packages already. The build used no internet. Without a model it says
how to get it.

The built app had the name of the user who built it in it 329 times, from the paths of the source. `make-app.sh` now leaves that out: 0 times.

Live at f6ca185: everyday 25 of 25, messages 12 of 12, museum 11 of 12, library 12, the first made-up app (set a) 12, two apps at once 8 of 8 and
4 of 4. Simulator: museum and bakery 12 of 12 each. The task that failed live in the museum worked in the simulator; the next section tells why.

## Fewer clicks for the same work (24 December)

**A value is not in the list.** "Change the number of people for the Lions Club to 18" went through all lists and did not take the line of the
club, because no line says "number". After that the model had to guess: right in the simulator, wrong live. Now the name decides if you change
something that no list speaks of. Museum live: 12 of 12, before 11.

**Where the time goes.** Measured live in ten tasks: about half is waiting for the page after a click, a quarter of a second each time, of which the
test pages themselves take 0.15 s. The rest is mostly the click with its pointer and the model. Reading the window is less than a tenth.
Over a third of all clicks went to a list that was seen just before.

So Enchant now remembers the lists of an app for 20 seconds while it looks for something. Before it uses anything there, it opens the page and
compares it. If the page is different, it takes the thing only if there is exactly one like it, else it stops. After every button, every text it
writes and every question to you, it forgets all of it.

| 36 tasks live (museum, vet's practice, theatre) | Before | After |
|---|---|---|
| All together | 364 s | 290 s |
| Half of them take less than | 8.3 s | 6.6 s |
| 9 of 10 take less than | 15.2 s | 12.1 s |
| The slowest question | 43.8 s | 21.0 s |
| Right | 34 | 34 |

It was one run each. Simulator, 13 apps: 1347 instead of 1707 clicks, 149 of 156 right with the same 7 failures, 2 wrong changes as before. Also live
after it: everyday 25 of 25, messages 12 of 12, two apps at once 8 of 8, set b 12 of 12. The model needs 1.8 GB while it works, as before.

## Shorter waits, and what it needs (24 December)

A click on a page that is open already waited 1.2 seconds for something to change. Nearly every task has one. Now it waits 0.4 seconds there. The
36 tasks from above (one run): 276 s, 290 before and 364 at first. Half of them take less than 5.9 s. Right: 34, as before.

The program is 5.7 MB instead of 8.3, because the compiler looks at all of it at once. That takes half a minute more to build.

**What it needs**, measured in the app itself:

| | Memory | Processor |
|---|---|---|
| Waiting, Enchant and its two helpers | 42 MB | nothing that could be measured in 30 s |
| Waiting, the model | 0.17 GB | 0.04 s in 30 s |
| Working, the model | 1.6 GB, 1.9 GB after it looked at pictures | |

While it works, macOS also keeps the model's file in memory (1.8 GB), and drops it when something else needs the room.

**Tried and not used:** smaller steps for the model (`-ub 256`, `-ub 128`) and less room for pictures (`--image-max-tokens 640`). The log says that this
saves up to 0.6 GB. Measured, it was 40 MB until the first picture, and nothing after that. The answers were the same.

Live at 5192017: everyday 25 of 25, messages 12 of 12, scrolling 23 of 24, sets d and e 12 of 12 each.

## The last round before the release (24 December)

Three things that were wrong:

- "Remove all members that are named in TextEdit from the club" stopped working when nothing was deleted any more on a page that does not speak of
  it: "club" was only in the name of the app, "Racket Club". That name counts now. The names of the other parts of the app do not, so "remove Ida
  from the waiting list" does not remove her on the page of members.
- A button with the name of another part of the app, "Timetable" on the page of a lesson, only leads there. Pressing it was once taken for having
  done something.
- The guide said that "Never ask" only asks before a message. It also asks before a change that does not look like what you said.

**Long tasks live**, the last run of each set on this day: 165 of 172 in 15 sets, and 26 of 26 with two apps at once. Everyday 25 of 25,
messages 12 of 12, scrolling 23 of 24. Of the 7, two changed or sent something wrong (g11: a letter without the day, which you see before it is sent;
l1: a wrong time). All others said that they could not do it or gave a wrong answer. These apps are the ones it was tuned on. **In an app it has
never seen, count on 4 in 10.** Simulator: 148 of 156.

**Next to OpenAI's Skydive** (from reports about it, not tried here): it sends live video of the screen to a large model on OpenAI's computers.
Enchant reads the names of the buttons and keeps everything on the Mac, with a model of 2 GB. Skydive does not work in terminals. Enchant asks before it
types in one, unless you chose "Never ask".

## A new name: Veronica (24 December)

The assistant is called Veronica Lovelace now.

**How well is "Hey Veronica" heard?** 24 computer voices, two recordings each, through the recognition of macOS: "Hey Veronica, open Safari" and
"Hey Veronica".

| Recordings by | English only | Five languages at once |
|---|---|---|
| 12 English voices | 22 of 24 | 23 of 24 |
| 3 German voices | 2 of 6 | 6 of 6 |
| 2 Italian voices | 1 of 4 | 4 of 4 |
| 1 Turkish voice | 0 of 2 | 2 of 2 |
| 4 Spanish voices | 0 of 8 | 5 of 8 |
| 2 French voices, and French was not on | 0 of 4 | 0 of 4 |

- **The name alone does not call it any more,** because people have this name: "Veronica, open the door" is not for a computer. This is why
  some Spanish recordings do not count, where "Hey" got lost. Once the bar is open, the name alone is enough.
- **A person called Veronica stays a person:** `text Veronica "hi"` writes to her, and "scroll until you see Veronica" looks for her.
- **Speaking of Veronica does not call it.** In "I told Veronica to go to the bottom" Spanish sometimes heard "Ey Veronica" for a moment, and the
  bar opened. Now a guess in the middle of a sentence only counts in English or the language you used last, and nobody is called if one
  language hears more before the name than a greeting. That costs one of the English recordings above.
- On test pages: called, called with a pause, "Veronica, stop", and three ways to speak of somebody else: 21 of 21 in three rounds. The rest is as
  before: everyday 25 of 25, messages 12 of 12, two apps at once 8 of 8.
- No real person has said it yet.

## The first try at home (24 December)

Two things went wrong: "quit Safari" closed the window of the app in front, and "go into my DMs" on Instagram took 4 to 8 seconds
and then opened something else. The log showed why:

- There was no order to quit an app. The model took the nearest thing, a "Close window" button, and was 90% sure of it.
  Now quit, close, hide and minimise are orders of their own. A button or menu command that would end the app in front is refused if
  you named another one.
- The recognition of macOS writes "DMs" as "DM 's" almost every time. That is put right now, and the names of open apps are given to it
  before you speak.
- For words that are no order ("Hey Annika"), it opened lists and scrolled to find something. Now it says that it did not understand, or asks.

| Request | Before | Now |
|---|---|---|
| "Go into my DM 's", on the real Instagram | 8.0 s, wrong button | 0.4 s, inbox open |
| "Quit Calculator", with another app in front | closed the app in front | 0.1 s, Calculator quits |
| "Close Instagram", its tab is behind another | - | 0.7 s, only that tab closes |
| "Close Foobar", which does not exist | wanted to force the app in front to quit | nothing is touched |

**All tests after that:** everyday 25 of 25, messages 12 of 12, scrolling 23 of 24, voice 7 of 7 and 7 of 8 (one sentence was not heard at all; three
more tries of it worked). Real websites were Instagram, YouTube and Wikipedia, in a window of its own, without writing to anybody. Long
tasks in the simulator: 123 of 132. Three of the 9 wrong ones changed or sent something wrong: g7 (a new job with a field left empty; the version
before does the same), g11 and l1.

**Still wrong:** "open" with something that is not there ("open my AC" on Wikipedia) can still lead to another page. Words without sense take about
4 seconds until it says so. All voices were computer voices.

## A parallel double check (24 December): tried and not used

**The idea:** when the small model is not sure (less than 90%), ask it the same thing three more times at once, each time arranged in another
way, and take what most of them say. Two new apps with 24 tasks, a newspaper and a boat rental, were written before anything was tried.
All in the simulator.

| | Without | With |
|---|---|---|
| Two new apps (q, r) | 15 of 24 | 15 of 24, in all four variants |
| Twelve known apps and sets | 138 of 144 | 137 of 144 |
| Set g | 9 or 10 of 12 | 10 or 11 of 12 |
| Set g alone, time | 18 s | 17 s if it checks choices only, 24 s with forms |

The variants: only choices, also forms, also sentences, and with the page in another order as well. The first three had the examples in another order.

- **The copies make the same mistakes.** For "publish this article" all four leave the state "in review" as it is. Asking again does not
  bring in anything new, because it is the same model.
- **Where they differ, the majority is often just another guess.** It put "Who knows transport?" right (Writers, not Articles), and it made
  e6 wrong, which was right before.
- **As a reason to ask you, it is too nervous:** the four differed somewhere in 47 of 147 things to do, and far fewer went wrong.
- **Many mistakes are not made by the model at all.** What went wrong in the new apps: a verb that means a value in a list ("publish"), "all"
  where every line has its own button (only the first was pressed), "the article" after it was forgotten which one, a question sent
  back as its own answer, and "the cheapest for 8 people".

## Five problems fixed, and messages by voice (24 December)

**By voice, "text Lea hey" now writes the text and waits.** "Send it" sends it, 0.03 seconds after the words were understood. On my own test page,
with a computer voice: 6 of 6. "Okay", "I will send it tomorrow" and "no, do not send it" send nothing. Other questions are in the bar, answered by voice:
4 of 4 (yes, no, stop, and no answer). Two faults were found on the way and fixed:

- "No, do **not send it**" was taken for a yes once: the question came up in the middle of the sentence, and only its end was heard. Now a
  sentence whose beginning was not heard never counts as a yes.
- A name that was misheard led to clicks on other buttons of the page. Now it says that it does not find that person.

**The five problems** of the two apps from the section above, all in the simulator:

| | Before | Now |
|---|---|---|
| The newspaper and the boats (q, r) | 15 of 24, 2 changed something wrong | 22 of 24, none |
| 13 older apps and sets | 148 of 156 | 148 of 156 |
| A new app, never seen before: the campsite (s) | **5 of 12 at first, 2 changed something wrong** | 10 of 12 |
| Another new one after that: the farm shop (t) | **10 of 12 at first, 2 sent something wrong** | 11 of 12, 1 sent something wrong |

"At first" is what counts for apps that Veronica does not know. The campsite showed that some of the fixes were too narrow:

- **"All" with two lines of the same name** pressed the button of the wrong person. Now it keeps the whole line in mind, and not only its name.
- **A remark that says "which tent has the hole"** was written down word for word, and later the stay was moved to that tent. Now it finds the
  answer first, and a remark never changes another field.
- **It knew pages only by their name.** After Yusuf's booking it did not open Yusuf's address any more. That was behind several older mistakes.
- **"The boat he asks for"** was looked up in the list of boats. It is in his message.

**Still wrong** (13 of 204): "who arrives first" is compared by the model and can be wrong. "Give the family the Meadow pitch" is not understood as a
choice in a list. "Tell everyone who gets apples that they are organic" missed one of two people and wrote "You are organic". A message is always
shown to you before it is sent.

**On the real screen,** in windows of my own: messages 12 of 12, texts by voice 6 of 6, questions in the bar 4 of 4, everyday 25 of 25, voice 7 of 7
and 8 of 8, scrolling 23 of 24, the campsite 10 of 12 and the farm shop 11 of 12. All voices were computer voices.

## A better model for hearing (24 December)

At home the microphone was the worst part: "Get and and look on orange shirt". The earlier checks had missed that, because they used
clean computer voices. With the echo and the noise of a room the recognition of macOS gets much worse, also if it gets
the whole recording at once. So three models were tried on 66 recordings of 38 sentences in English, Turkish and a mix of both, each of them clean, with the noise
of a desk, and with a lot of noise:

- **Whisper large-v3-turbo:** no better than macOS with noise, and 1.7 seconds for each sentence. Not used.
- **Qwen3-ASR 0.6B:** mixes up too much with noise. Not used.
- **Qwen3-ASR 1.7B:** the best one, in about a quarter of a second. It makes things up if it understands nothing, but then it is not sure either.

Now macOS writes along while you speak, and Qwen hears the sentence again once you pause. It counts if it is at least 90% sure. macOS
is better at telling which language it was, so that decides between the languages.

**44 recordings of 24 new sentences, with new English voices,** that were not used for choosing anything but the rule for the language. Exactly right, and right but for a small slip:

| | macOS alone | Both |
|---|---|---|
| Clean | 33, 42 | 39, 39 |
| Noise of a desk | 31, 42 | 38, 40 |
| A lot of noise | 23, 35 | 30, 33 |

**The 66 recordings from before:**

| | macOS alone | Both |
|---|---|---|
| Clean | 42, 53 | 49, 56 |
| Noise of a desk | 39, 50 | 48, 54 |
| A lot of noise | 20, 29 | 32, 38 |

So more is exactly right everywhere, but on the new sentences it is not better if small slips count as right. English gains the most. Turkish was
the same as before on the new sentences, and Turkish with English words in it is still the weakest ("Bu maili reply'la").

**On the real screen,** in windows of my own: orders with the noise of a desk, half of them in Turkish, 10 of 10 (one of them asked for a chat that
does not exist, and it said so), texts by voice 6 of 6, questions in the bar 4 of 4, voice 7 of 7 and 8 of 8, typed messages 12 of 12, everyday
25 of 25. Two faults were found on the way and fixed: an English text was taken for German, and "Hana Demir yazan sohbete gir" (go into
the chat that says Hana Demir) was typed.

**Memory:** 2.7 GB while it hears, 2.1 GB of that is the file of the model. It wakes up when the bar opens and sleeps after two minutes.

All voices were computer voices, and the noise was added by a program. No real person was recorded.

## Staying on, and answers out loud

Whole conversations by voice in windows of my own, with "Hey Veronica" said only once. Computer voices, English and Turkish mixed, speech of
Veronica at volume 0.

| | Right |
|---|---|
| Orders one after the other: chats, texts, scrolling, a question, "stop listening" | 27 of 27 |
| Everyday orders without its name on three websites | 15 of 16 |
| Talk in the room ("Can you close the door?", "Bana bir çay getir") | 12 of 12 ignored |
| Its own sentences played back to it while it talks | 2 of 2 ignored |

Before orders without its name had to be about something on this Mac, "Can you close the door?" made it click through the whole website, looking
for a door. The check for that takes about 40 to 70 ms. The one that is still wrong: "Open my cart" was heard as "Open my card".

Again, before one last small change to what counts while it talks: texts by voice 6 of 6, questions 4 of 4, voice 8 of 8 and 7 of 7, typed messages 12 of 12, everyday 25 of 25.

Faults found and fixed on the way: "send it" was ignored while it was still reading the text to you, and for a second after that. "A little more"
without anything before it was guessed, and put a lamp into the cart. A page that it reads out could have given it an order with "Hey Veronica".

Not tested: a real loudspeaker and a real microphone in one room, and real people.

## The red arrow

A new look: an arrow of red glass that lives in the menu bar, comes out to work and goes back. The bar for typing became a small black pill,
answers and questions stand in a bubble next to the arrow, and bars in the menu bar show that it listens.

The light on the arrow is worked out once at the start, for 48 angles. It takes 0.09 to 0.32 s to its next click, a tenth of a second longer
than the old one at most, so that you see the swing. Filmed on the real screen: it lands on the button with its tip, and back on its own
place in the menu bar. When the sign that it listens appears or goes, macOS shifts the icon for about a tenth of a second.

All of it again on the real screen, in windows of my own: whole conversations 27 of 27, orders without its name 15 of 16 ("cart" was heard as
"card" again), talk in the room 12 of 12 ignored, its own sentences 2 of 2 ignored, texts by voice 6 of 6, questions 4 of 4, voice 7 of 7 and
8 of 8, typed messages 12 of 12, everyday 25 of 25. While it only listens it needs 0.3 to 0.5 % of one core.

Not tested: more than one screen, a Mac with a full menu bar where the arrow has no place, and the bubble of a yes or no question on film.

## The first beta

The app and all that belongs to it moved into `veronica/`. The icon is made of layers of glass now (`Veronica.icon`), because macOS shows
apps in six styles, and the flat picture turned into a pale grey tile in the "Clear" one. Looked at in all six and from 16 points on.

After the move: all 1036 tests pass, the app builds from its new folder, and the icon that macOS shows for it is the new one. The code that
decides and acts did not change, so the tests on the real screen above were not repeated.

**A last look at the code before publishing.** Read again: everything that listens, shows, asks and stops. 500,859 odd sentences, made of
the ones in `bench/` with numbers, dates, quotes and letters of other alphabets mixed in, went through every function that reads text: none
of them crashed or was slow. Reading found six mistakes, all in rare moments, and trying it once more found the last one. They are repaired:

- After "Hey Veronica" and words that turned out to be noise, it went on taking everything in the room as an order
- A spoken "no" to a question next to the pointer could press "Download" in the window for a new language, if both were there
- With another screen plugged in while it runs, its pointer was drawn at the wrong height
- A question could still appear right after "stop"
- If the program that listens crashed, the sign in the menu bar went on
- The menu bar went on saying what it did last
- Whoever gave the next order while it still said "Done." got the names on the new page wrong, because it only looked at the screen for
  sentences that began in silence: "Lee Brand" instead of "Lea Brandt", three times out of three
