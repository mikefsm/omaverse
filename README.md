# Omaverse

A small scripture outlining app for omarchy. Collapsible outline tree on the
left, free-text body for the selected node on the right, plain Markdown on disk.

Built because Notion's nested toggle lists are the right shape for outlining a
book of scripture, and the rest of Notion is not needed for it.

## File format

Outlines are ordinary Markdown. Headings carry the structure: the number of
hashes is the depth. Everything else is the body of the section above it.

```markdown
---
title: Jude
---

# Greeting and occasion

Placeholder opening sentence.

## Those who crept in

Placeholder sentence belonging to the nested section.

- an ordinary list bullet
- another one

# The charge
```

Nothing here is a private convention. `-` and `*` are list bullets and mean
nothing to omaverse; the title lives in frontmatter so all six heading levels
stay yours; body text is flush left, so pasted text needs no re-indenting.

Reading is forgiving — a missing blank line after a heading, or a jump from `#`
straight to `###`, are both accepted. Writing is canonical: one blank line after
every heading, and a blank line around each body.

Anything before the first heading is kept as a preamble rather than silently
dropped, and `[^id]:` definitions at the foot of the file are notes.

## Testing against a real compositor

`tools/vpointer` is a small development tool, not part of the app. It drives a
pointer through the wlr-virtual-pointer protocol, and unlike `wlrctl` it can
hold a button down -- press, move, release -- which is the only way to exercise
a drag. It speaks to whatever `WAYLAND_DISPLAY` names, so pointing it at a
nested test compositor keeps it away from the real desktop.

```sh
cargo build --release --manifest-path tools/vpointer/Cargo.toml
WAYLAND_DISPLAY=wayland-0 tools/vpointer/target/release/vpointer \
    --size 941x1030 move 350 141 down left move 350 57 up left
```

## Install

### On Arch and omarchy

```sh
git clone https://github.com/mikefsm/omaverse.git
cd omaverse/packaging && makepkg -si
```

That is a real package: `pacman` owns the files, `pacman -R omaverse` removes
them cleanly, and the test suite has to pass before it will install.
`PKGBUILD` builds the latest tagged release; `PKGBUILD-git` beside it tracks the
latest commit instead — rename it to `PKGBUILD` in a directory of its own.

Both install the binary, the desktop entry, the icon and the AppStream metadata
system-wide, so Omaverse appears in the launcher and opens `.md` files on
double-click.

Omaverse is not on the AUR yet: registration for new AUR accounts is paused
while the Arch team deal with automated sign-ups. The command above needs no AUR
account and installs exactly what the AUR package would.

### From the source tree

Needs Rust, GTK 4.12+, libadwaita 1.5+ and enchant, and on Linux the
development files of D-Bus and OpenSSL, which reach the keyring and Anthropic.

```sh
./install.sh
```

That builds, then puts the binary in `~/.local/bin`, a desktop entry in
`~/.local/share/applications`, an icon in `~/.local/share/icons` and metadata in
`~/.local/share/metainfo`, so Omaverse appears in the omarchy launcher and opens
`.md` files on double-click. The desktop entry is named for the application id so
the window picks up its icon under Wayland.

To run without installing:

```sh
cargo build --release
./target/release/omaverse path/to/romans.md
```

### Books and passages

A book is outlined whole, then worked a passage at a time. **New book** in the +
menu makes a folder for the book with its outline in it. From any section of
that outline, **Work on this passage…** in the document menu starts a passage:
the verses and the name are read from the section's title, as in `The Flood —
6:9-22`, and both can be changed, because a sermon does not always keep to one
section.

A passage is a folder beside the outline, holding everything made for those
verses:

```
Genesis/
  Genesis.md
  18.1-33/
    passage.toml
    Greek interlinear.toml
    Greek diagram.toml
    Hebrew interlinear.toml
    Hebrew diagram.toml
    Notes.md
    Sermon.md
```

The Library lists a book's outline, then its passages in the order they fall in
the book. The + beside a passage adds to it: an interlinear, the notes, the
sermon. An interlinear started there is saved under its language without asking
where, and the diagram made from it goes beside it, so an Old Testament passage
can hold a Hebrew pair and a Greek pair. Notes and the sermon are ordinary
Markdown, written like any outline.

Right-click a passage and choose **Move to Trash…** to remove it. The whole
folder goes, with everything made for those verses, after a dialog that lists
what that is; it can be put back from the file manager.

`passage.toml` is what makes a folder a passage. It says which verses these are
and what they are called, and it is where what is known about the sermon is
kept: its series, any tags, and each date and place it was or will be preached.
**Sermon details…**, on a passage's + or its right-click menu, edits them, and a
date can be typed or picked from a calendar. They are kept with the passage, not
written into the manuscript, so with the sermon open they are shown in a line
above its text, which follows every change to them and opens them when clicked.
They also show when the pointer rests on the passage, and the Library's search
finds a sermon by any of them. **Related** finds a passage's pieces from
any section of the outline that covers the same verses.

What comes next is in `ROADMAP.md`.

### Where your documents live

On first run Omaverse creates `~/Documents/Omaverse` and scans it, recursively,
with each subfolder becoming a group in the sidebar. To keep them somewhere else
— a Dropbox folder, say — use **Library folder…** in the document menu, or edit
`~/.config/omaverse/config.toml`.

### Fonts

Greek and Hebrew are set in SBL BibLit, published by the Society of Biblical
Literature. It is in the AUR and covers Greek, Hebrew and transliteration in one
family:

```sh
yay -S ttf-sbl-biblit hunspell-en_us
```

Neither is required. Without the font Omaverse falls back to the system serif,
which renders pointed Hebrew and polytonic Greek less well but does not fail;
without a dictionary nothing is spell checked and nothing breaks.

## Status

Working: library sidebar with folder groups and recents, new/open via file
chooser, the whole book as one continuous document with headings styled by
depth, an outline pane that navigates and folds it, keyboard restructuring,
delete with confirmation, autosave, atomic writes.

Every section is a toggle, in the manner of a Notion toggle list. Each heading
carries a disclosure triangle just left of its title -- fainter when the toggle
is empty -- and closing one hides its contents in place. Nothing is lost: the
lifted text is parked with a mark and spliced back whenever the file is read or
saved. The outline pane folds the same sections with the same state.

### Toggles

Over an outline are how many sections it has and its title; what heads the
file is kept out of sight until the caret is put in it. **Collapse all** closes
every section or opens them all, and the words are counted under the page.

The document answers to the keys a Notion toggle list does:

| Key | In a title |
| --- | --- |
| `Enter` at the end | A new toggle: nested inside when this one is open and holds something, directly below it when it is closed or empty |
| `Enter` in the middle | Splits the title in two |
| `Enter` at the start | An empty toggle opens above |
| `Enter` on an empty title | The toggle turns back into ordinary text |
| `Backspace` at the start | The toggle turns back into ordinary text, keeping its words |
| `Tab` / `Shift+Tab` | Nest it in the toggle above / lift it out a level |
| `Ctrl+Enter` | Open or close the toggle |
| `Ctrl+Alt+T` | Open every toggle, or close them all |

In the text, `> ` at the start of a line turns that line into a toggle, and so
does `Ctrl+Shift+7` from anywhere on it. Clicking a triangle opens or closes its
toggle.

Two things differ from Notion, both because the file is plain Markdown with
headings for structure. Nesting stops at six levels, which is as far as `######`
goes. And text under a heading belongs to that heading, so a toggle nested with
`Enter` lands after its parent's own text rather than before it, and a line
turned back into text joins the section above.

Bold, italic and inline code render as you write: `**bold**`, `*italic*`,
`_italic_` and `` `code` ``. The markers stay visible on the line the cursor is
on, so what you are editing is never hidden from you, and a `*` opening a prose
list is left alone rather than read as emphasis.

Misspelled words are underlined in the prose. `F7`, or a right-click, offers
corrections and an **Add to dictionary** button — which matters more than it
sounds, because a general dictionary does not know most biblical names and
without it the marking is just noise.

Spelling is checked through enchant rather than libspelling, deliberately:
libspelling requires GtkSourceView, which would mean swapping the document's
widget and buffer for GtkSourceView's own, and those bring their own undo
implementation and their own gutter. A misspelling is just another tag, which
this already knows how to do.

### Reorganising

Sections can also be dragged in the outline: dropped on a row's edge a section
becomes a sibling, dropped in its middle it becomes a child, and it carries its
text and everything nested under it.

Restructuring works from either side — the same keys apply to the selected row
in the outline and to the section the cursor is in while writing, because
needing to leave the text to reorganise it is exactly when you don't want to.

The outline pane is where sections get moved: `Tab`/`Shift+Tab` to change depth,
`Alt+↑`/`Alt+↓` between siblings, and dragging for anything further. Cut and paste
carry a whole section — heading, text and everything nested under it — in an
internal clipboard, so cutting a section never clobbers what you copied.

`Ctrl+M` is the common case of "this actually belongs with the one above": it
drops the heading and its text joins the section above, adopting its children.
`Ctrl+Shift+Enter` in the document is the inverse: it splits at the cursor.
To impose structure on a book you have just pasted in whole, type `> ` at the
start of the line that should become a title. Moving *text* rather than sections needs nothing
special — it is one continuous buffer, so ordinary select, cut and paste work
across section boundaries.

### Files changing underneath you

These outlines live in Dropbox, so another machine can rewrite one while it is
open here. Saving therefore refuses to write whenever the file on disk is not
the one omaverse last left — that check lives in the save itself, not in a
timer, because autosave runs more often than any watch interval and a timer
always loses the race.

When that happens you are asked which version wins, and the one you set aside is
written to `~/.local/state/omaverse/conflicts/` rather than discarded. If the
file changes while you have no unsaved edits, it just reloads.

### Undo and redo

`Ctrl+Z` takes the last change back and `Ctrl+Shift+Z` (or `Ctrl+Y`) puts it
back, and the two arrows at the left of the header bar do the same. They work in
whichever view is showing: an outline's text and structure, a sheet's words and
what is written under them, and a diagram's strokes and words. In a sheet, what
is typed or chosen in one field of one word is one step. A file's history lasts
while it is open.

An outline keeps its history itself, as the whole document at each step, so
that nothing done to the page can lose it: not a toggle shut, nor a section
moved. A run of typing is one step, ended by a pause; a section indented,
moved or removed is a step of its own. Stepping back opens the place the
change was in, if it was shut, and leaves every other toggle as it was.

On a Mac, `Cmd` does what `Ctrl` does here and for the other shortcuts.

### Interlinears

`Ctrl+I` (when the caret is not in a page of text, where it is italic), or
**New interlinear** in the + menu. Name the passage, choose Hebrew
or Greek, and paste the text straight into the dialog: it is split into words
there and then, because the words have to exist before there is anything to
annotate.

A sheet opens into its own view — it is not prose and has no sections to fold.
Each word is a column with its annotations beneath it, and Hebrew lays out right
to left. Sheets are `.toml` beside the outlines, and the file extension is what
says which is which.

A bar over the sheet chooses between **Sheet** and **Word by word**, shows or
hides the rows under each word — *Gloss*, *Parsing*, *Dictionary form*, *Note* —
and, under **Add a row…**, takes rows of your own naming. A row that is shown
and not yet written is a dashed line where it will go. At the right is how many
words are done, a word being done when it has a gloss and a parsing. The top of
the window says where you are: the book, the passage, and what is open.

#### Word by word

A sheet sets the passage as a printed interlinear does: the words running on
line after line, each with what you have written about it close beneath. That is
for reading. For working a passage out, press **Word by word**: one word is
shown, large, under its verse with the word marked in it.

Under it are its gloss, its parsing and its dictionary form. The parsing is
chosen, not typed: pick a part of speech and you are asked what that part of
speech has — a noun its case, number and gender; a Greek verb its tense, voice
and mood, and then a person and number, or for a participle a case, number and
gender; a Hebrew verb its stem and form. What you choose is written out as you
go (`verb aor act ind 3sg`, `qal perfect 3ms`), and the box can still be typed in
for anything the choices do not reach. **+ Another part** keeps what is chosen
and starts on another part of the same word, for a prefix or a suffix, and
**Start this word over** clears what was chosen. Under the choices the parsing
is said as written and in words, with what is still to choose.

Where the sheet was filled in from a text, the eye beside a field shows the
answer. The dictionary form is looked up, not worked out, so it is filled in
for you and kept out of sight until its eye is pressed.

`Enter` or **Next** goes on to the next word — once the parsing agrees with
the text's. If it does not, you are told so and what to look at again (*the
case*, *the tense and voice*) without being told the answer; `Enter` again
goes on anyway. What the text says beyond the choices, as that an aorist is a
second aorist or a verb deponent, is not held against you. `Page Up` and
`Page Down` move either way without checking, and **Next unfinished** skips to the next word still lacking a
gloss or a parsing. Everything is kept as it is entered. Press **Sheet**
to go back to the whole passage.

#### Filling a sheet from the text

A new interlinear does not have to be pasted. Give it a passage and a language
and leave the box empty, and the words are looked up:

- **Hebrew Old Testament and Greek New Testament**, from the STEPBible data
  published by Tyndale House, Cambridge (CC BY 4.0,
  <https://STEPBible.github.io/STEPBible-Data>). The Greek follows the
  Nestle-Aland text.
- **The Septuagint**, for a Greek sheet on an Old Testament passage: Rahlfs'
  1935 text with the morphology made by the CATSS project at the University of
  Pennsylvania, as gathered and glossed in
  <https://github.com/eliranwong/LXX-Rahlfs-1935> (CC BY-NC-SA 4.0). This one is
  for study and not for commerce, and its terms ask everyone who takes a copy to
  send CCAT a signed user declaration:
  <http://ccat.sas.upenn.edu/gopher/text/religion/biblical/lxxmorph/0-user-declaration.txt>.
  It has no punctuation, its glosses are dictionary glosses, not readings of the
  word in its place, and where Rahlfs prints a book twice the form he leads with
  is used (Joshua and Judges B, Daniel in the Old Greek).

The part of the Bible a passage is in is fetched the first time it is asked for,
with `curl`, and kept in `~/.local/share/omaverse/texts/`. None of it is shipped
with Omaverse: the makers of the first ask that copies not be posted elsewhere,
and the terms of the second forbid passing it on.

A passage is asked for as an English Bible numbers it, whatever the text. The
Septuagint numbers its verses, and in the Psalms and Jeremiah its chapters, its
own way; Psalm 23 is found in its Psalm 22 and marked as 23. Each verse's first
word carries its number.

The data also says what each word is: its dictionary form, its parsing and a
gloss. None of that is filled in. A sheet is where a passage is worked out, so
the rows beneath each word start empty, and the answers are kept out of sight.
In a word's editor each field that has an answer has an eye beside it; pressing
it shows the answer for that field of that word, and pressing it again hides it.
Parsing codes are spelled out — `qal wayyiqtol 3ms`, `verb aor act ptcp nom sg
masc` — so there is no table to keep to hand.

### Diagrams

**Diagram this**, on a sheet, opens a canvas with the sheet's words waiting in a
tray along the bottom. Pick a line type from the column at the left and click
where it goes; drag a word onto a stroke and it is written along it. A word
once placed stays in the tray, struck through, so the passage can still be read
there.

The line types are named under their buttons, and pointing at one says what it
is for. They are in three rows, by where they come from:

- **In both** — the base line, the line between subject and verb, the line
  before a direct object, the predicate's sloping line, stilts, the straight
  broken line, and a plain slant.
- **Greek, after Schreiner** (*Interpreting the Pauline Epistles*, ch. 5) — two
  subjects and two objects, the appositive's equal sign, the diagonal for a
  modifier, the vertical for an adverbial participle or infinitive, the dashed
  vertical for a genitive absolute, the subordinate clause, the dashed line from
  a relative clause to its antecedent, the double line for a subject accusative,
  and the lines for a vocative and a coordinating conjunction.
- **Hebrew, after Marshall** (his notes on Kantenwein's *Diagrammatical
  Analysis*) — the jagged broken line, the predicate and indirect object in
  Hebrew order, the step for a prepositional phrase and for a construct chain,
  the x for something left unstated, and the marks for a preposition or suffix
  that cannot be separated from its word.

A type made of several strokes — stilts, a fork, a step — is put down whole and
moves as one by its first stroke; each stroke of it can still be moved, resized,
detached or removed on its own. The signs (=, ‖, x, [prep], [sfx]) are put down
as labels.

Pointing at a word, on the canvas or still waiting below it, shows its gloss,
its parsing, and its dictionary form and verse. What you wrote under the word on
the sheet is shown; where you wrote nothing, what the sheet's text says of the
word is shown in its place. A diagram keeps its own copy of this, so after
working on the sheet press the refresh button in the toolbar to bring the diagram
up to date — a diagram made before this was added needs that once.

Above the waiting words a bar says how many have been placed and how many are
left.

A stroke is moved by its middle and resized by either end. A stroke put down
against another takes hold of it and moves with it afterwards.

Drag across empty canvas to draw a box, and everything it touches — strokes and
words — is selected together; `Ctrl+A` selects all there is. Drag any one of
them and they all move. What is joined within the selection stays joined; what
was held by something left behind lets go of it. **Remove**, `Delete` and
**Detach** act on the whole selection, and `Esc` or a click on empty canvas
drops it.

Click a stroke or a word with the other mouse button (two fingers on a
trackpad) for **Detach**, which lets go of whatever it is attached to and leaves
it where it is, and **Remove**. Zoom is in the top corner of the canvas; pinching, or
the wheel with `Ctrl` or `Cmd` held, zooms too.

| While dragging | |
|---|---|
| `Shift`, on a stroke's end | The end moves one way only, across or up and down, so a line is made longer without being tilted |
| `Ctrl`, on letting go | Puts the thing down without it taking hold of what is next to it |

### Home

The program opens on a page of what there is to do, under the day's date:

- **Today's reading**, in two halves. On the left the original-language plan,
  on the right the English one. Each has what is next as its heading, the
  sitting's passages as tiles (*Read*, *Up next*, *To read*; click one to
  open it), a button to read what is next, and how far through the plan you
  are. A plan that has not been made says so, with a button to make it.
- **Reading streaks**: for each plan, how many days running its reading has
  been finished and the most that has ever been, with the last seven days as
  a row of circles, today's dashed while it is still to read.
- **Coming up**: the sermons and studies that have a day ahead of them. The
  soonest has a card of its own, with how far off it is and how many words
  are still to write; the rest are a list, each with its words and a bar, or
  *Ready* when it has come to its length. *All sermons* opens the Sermons
  page.
- **Carry on**: the documents last worked on, each named by its passage with
  what it is and when it was last changed underneath.
- **The year**: for each plan a square for every day of the last year, the
  deeper the more that was read on it. Rest the pointer on a day to see what.
  For the English plan a day is counted when it was finished; a day only
  partly read is not kept anywhere, and is not shown.

Everything on it is opened by clicking it, or with Tab and Enter. In a narrow
window the parts go one above another. Its colours are the theme's own.

Above the Library is a list of the pages that are not documents (*Home*,
*Reading plan*, *Read*, *Bible*, *Sermons*), with the one that is showing
marked.

### Reading

*Reading plan* and *Read*, above the Library, are for reading a text through, which is a
different thing from working a passage for a sermon.

**Read** opens the Greek New Testament, the Hebrew Bible or the Septuagint at
the chapter you left it at. Every word is coloured by how well you know its
*form* — not the dictionary word but that inflected spelling of it, since
knowing a verb's present is not knowing its aorist passive. Red is not known,
then orange, yellow and green, and a form you read without thinking has no
colour at all, so the page grows plainer as you go.

Click a word for its dictionary form, parsing, gloss and how often it occurs,
and grade it there from 0 to 5. The grade is the form's, wherever it occurs.
Nothing is graded for you: meeting a word marks it *seen* and no more.

The bar over the page has the text, the book and the chapter, whether one
verse is shown or the whole passage, and the size of the type. The word in
hand is set out beside the page with a ladder of the six grades; under the page
is how many of its words stand at each, and, on a passage of your plan, **Mark
… read**.

| Key | Does |
| --- | --- |
| `0`–`5` | Grade the word in hand and go to the next |
| `Tab`, `→` | The next word |
| `Shift+Tab`, `←` | The word before |
| `Esc` | Let go of the word |

Reading a passage from the plan, grading or passing the last word asks whether
the reading is done; saying so ticks it off and goes back to the plan. So does
**Reading done**, at any time.

*Whole verse* grades every word of the verse at once, for a verse that is
familiar. *Verse* shows one verse at a time. The rarity menu leaves common
words uncoloured, so only the rarer ones stand out.

**Reading plan** is a list of passages and your place in it. Making one is
choosing a text, putting its books in order (tick off any you have read, move
them with the arrows; the Greek New Testament starts from an easier-first
order), and saying about how many verses a passage should have. That writes
the schedule out, one passage to a line, and the list is yours to edit before
you begin and at any time after — or to replace wholesale with your own.

A sitting is the new passages and, before them, those of the two sittings
before, so everything is read three times. The plan follows your progress and
not the calendar: a pace only says how long the rest will take, nothing is
ever overdue, and changing the pace does not move your place. *Take back the
last sitting* undoes a finish; *Move my place to* jumps to a passage.

The texts are the same ones interlinears are filled from. The Greek New
Testament and the Hebrew Bible are fetched in the background the first time
the program is opened, about 100 MB; the Septuagint is asked about once,
since its terms are for study and not commerce. Offline, it tries again the
next time, and the reader has a button to fetch a text that is missing.
Reading is kept in `.omaverse` in your Library folder, so it travels with
your documents: `plan.toml`, `known.tsv` (a grade for each form), and
`events.tsv`, a line for every lookup and grade, kept for the statistics
that are to come.

### The Bible in English

**Bible**, above the Library, is for reading the Bible in
English: not working a passage, and not the Greek and Hebrew reading page,
which is its own thing.

Three translations are offered, all in the public domain: the Berean Standard
Bible, the King James Version and the American Standard Version. Each is
fetched once from eBible.org, about 3 MB, and read from this machine after
that. The page opens where you left it. Choose a book and chapter, step with
the arrows (`Alt+←`, `Alt+→`), or type a reference in *Go to* (`Ctrl+L`):
`jn 3:16`, `ps 23`, `1 cor 13`.

The text is set in paragraphs, with its headings and its poetry in lines.
*Verse a line* begins each verse on a line of its own instead, and *Numbers*
shows or hides verse numbers and the marks of the translators' notes.

*Verse a line*, *Numbers*, *References*, *Study* and the size of the type are
under **View**, and the pane beside the text has three tabs: *References*,
*Notes* and *Original*.

Click a verse and the pane beside the text (*Study*) shows what there is on
it:

- **Notes** you have written on it. A note is on a verse, or on words: drag
  over a word or a phrase and click the pencil beside the colours (or *Write
  a note…* in the pane), and the note is on those words, which are underlined
  twice from then on. Rest the pointer on them and the note comes up beside
  them, or click them to have it in the pane, where it can be changed or
  deleted. With nothing selected the note is on the verse in hand, which then
  carries a small pencil at its number; rest the pointer on the pencil to
  read it. A note on words belongs to the translation it
  was written in; in another it is shown as a note on the verse, with the
  words it was about.
- **Translators' notes**, where the translation has them.
- **Cross references**, the most agreed on first, each with its first verse;
  click one to go there and the arrow at the left of the bar to come back. *References* shows or hides
  them. They are those gathered at OpenBible.info (CC BY), which draw on the
  Treasury of Scripture Knowledge. Nearly every verse has some, so the text
  itself is not marked.
- **The Hebrew or Greek** of the verse, a word to a line with its gloss and
  parsing, from the same texts interlinears are filled from.

To colour words, drag over them and click one of the five colours; the eraser
takes colour off. With nothing selected the colour goes on the verse in hand.
A colour belongs to the words of the translation it was made on; in another
translation the verses it touched are coloured whole.

*Search the Bible* (`Ctrl+F` on this page) finds every verse with the words
you type, in the translation you are reading. Words set apart by spaces must
all be in the verse, in any order; words in quotation marks must stand together
in that order; a star finds every word that begins so, `love*` for *loved* and
*loveth*. Whole words only, and capitals do not matter. What is found takes the
pane: how many verses, how many in each book, and each verse with the words in
bold. Click one to go to it; the list stays, so you can work down it. It can be
narrowed to the Old Testament, the New, or the book that was open. Clicking a
verse in the text gives the pane back to that verse, with a way back to the
search at its head. Translators' notes and headings are not searched.

**Plan…** starts a reading plan. Five are ready-made, each over one year or
two: M'Cheyne's calendar; straight through from Genesis to Revelation; in
about the order of events; the Old Testament, the Psalms and Proverbs, and
the New Testament each day, finishing together; and the Old Testament alone
in the order of the Hebrew Bible, the Law, the Prophets and the Writings,
ending in Chronicles. *One of my own* is one track
or several read side by side, each a list of books (`Psalms`, `Matthew-John`,
`Isaiah 40-66`, `NT`; `Tanakh`, `Torah`, `Prophets` and `Writings` are the
Hebrew Bible and its parts in its own order) and how many chapters of it a day; a track marked
*again* begins again when it is read through, while the plan lasts.

A ready-made plan can also be set *Between two dates*, each chosen from a
calendar: it is then as long as the dates are apart, both days counted, from a
week to ten years, with the text divided evenly over them. M'Cheyne's calendar
is the exception, being a year's readings or two years'. Such a plan still
moves on only as you read, but the line above the page says how many days you
are ahead of its dates or behind them.

The day's readings sit above the page. Click one to read it and *Mark … read*,
under the page, to tick it and go on to the next; when all are ticked the plan moves to
the next day. It follows your reading and not the calendar: nothing is ever
overdue, and a plan left for a week is picked up where it was. *Take back the
last day* and *Move to day* are in the same dialog.

All of it is kept in `.omaverse` in your Library folder, so it travels with
your documents: `bible.toml` (your place and how the page is set),
`bible-marks.toml` (notes and colours) and `bible-plan.toml`, whose list of
readings can be edited by hand.

The ESV and NASB are not offered. Their publishers' terms do not allow a
copy to be kept for reading offline, and the ESV's forbid the text passing
through an AI system, which Omaverse's analysis does.

### Theming

omaverse follows the current omarchy theme. Themes publish a palette at
`~/.local/state/omarchy/current/theme/colors.toml`, and that is mapped onto
libadwaita's named colours, so the window, sidebar, header bar, selection and
accent all match whatever theme is set. Light and dark come from the palette's
own `mode` rather than the desktop preference, which can disagree with the
palette actually loaded. A theme switch is picked up within a few seconds, with
no restart.

Typography is deliberately left alone: the serif body and the outline keep
their faces and sizes and simply inherit the themed foreground.

The sun at the right of the header keeps the program **light**, whatever the
desktop's theme: for a bright room, or a page to be read off a projector.
Pressed again, it goes back to the theme. It is remembered.

### Writing a sermon

A passage's `Sermon.md` does not open as an outline. It opens as a page to
write on: one column of plain Markdown, in a serif face unless *Sermon
typeface* in the menu is set to *Mono*, with nothing beside the text that opens
or closes. This is the way of writing of
[Omawrite](https://github.com/omacom/omawrite), the Markdown writing app that
comes with Omarchy, brought inside so that a sermon is written where its
passage was worked.

The file is shown as it is written. A heading keeps its `#`, greyed back, and
is set bold; a list keeps its bullets; emphasis is drawn, and its markers go
out of sight until the caret comes to them, as does what heads the file. Over
the page are the sermon's title, its series, its day with how many days there
are to go, and its place, with **Edit details**; at the right, how wide the
column is, the size of the type, and **Beside**. The word count is under the
page: the words to be said, headings and frontmatter left out. Give the sermon
a **Length** in its details, in words, and a bar beside the count fills as the
sermon nears it.

| Key | Does |
| --- | --- |
| `Enter` | Ends the paragraph, with a blank line after it; in a list, the next item; on an empty item, ends the list |
| `Shift+Enter` | A new line and nothing more |
| `Backspace` | Just after a paragraph break, takes both lines of it back at once |
| `Tab`, `Shift+Tab` | Nest a list item four spaces deeper, or lift it out |
| `Ctrl+B`, `Ctrl+I`, `Ctrl+U`, `Ctrl+Shift+X` | Bold, italic, underline, strikethrough, on and off |
| `Ctrl+K` | A link |
| `Ctrl+=`, `Ctrl+-`, `Ctrl+0` | Larger, smaller, the usual size |

On a Mac, Command does for Ctrl. Saving, undo, spelling and notes are as
everywhere else.

`Ctrl+B`, `Ctrl+I` and `Ctrl+U` do the same while the text of an outline is
being written. Underlining is kept in the file as `<u>…</u>`, Markdown having
no mark of its own for it.

The button at the right of the header sets the passage **beside** the sermon,
at the left, and puts it away again. The menu above it chooses what: your own
English, which is the glosses of the passage's interlinear read as running
text, verse by verse; the part of the book's outline that is about these
verses, with its bold, italic and underlining drawn; the Greek or Hebrew
itself; or the passage's notes.
What was showing is what shows the next time.

The face is IBM Plex Mono, which is installed with the program (see
`fonts/OFL.txt`).

### Bible studies and other teaching

Not everything taught is a sermon. **New sermon or study…**, under the + at the
top of the Library and as **New…** in the sermon manager, asks what kind it is
— a sermon, a Bible study, or a kind of your own such as Sunday school — what
passage it is on, and what it is called. It gets a folder in the Library and a
page to write on, named for its kind: a study has `Bible study.md` where a
sermon has `Sermon.md`. Interlinears, diagrams and notes can be added to it from
the + beside it, and need not be.

- On a passage with its book named, it is filed under that book. A study on
  verses that also have a sermon sits beside the sermon in a folder of its own
  (`1.1-2.3 Bible study` beside `1.1-2.3`), with its own notes, dates and length.
  The pane beside either offers the other's interlinears and pages.
- On no one passage — a topic, or several texts — it is filed under **Topical**
  by what it is called. The passage may be left empty or name several.

Everything a sermon has, the rest have: the writing page, the length goal, the
details, Claude's analysis (which is told what kind it is reading), and a place
on the home page when its day is coming. The kind can be changed in **Details…**,
which renames the page to match; the folder keeps the name it was given.

The sermon manager lists them all, with a **Kind** column. The list beside the
year shows everything or one kind alone, and a week stands open when it has none
of what is shown — so with sermons alone shown, a week with only a midweek study
is still open. **Add to the calendar** is for what has no place in the Library:
a guest, a funeral, a week not yet chosen.

Something added to the calendar is kept in the manager alone, in
`.omaverse/sermons.toml`, and has no page. Open it and press **Move to Library**
to give it a folder and a page, with its day, place, series, readings and tags
carried over. If the Library already has that passage — you began work on it
afterwards — the two become one. The speaker is not carried: what is in the
Library is yours.

Every folder made before there were kinds is a sermon, and nothing about it
changes.

### Having Claude read a sermon

**Analyse the sermon with Claude** in the document menu, or **Claude's
analysis** in the menu above the pane beside a sermon, shows what Claude made of
it. Nothing is sent until **Analyse** is pressed. Then the sermon goes to
Anthropic's API, with the part of the book's outline that is about its passage,
the passage's `Notes.md`, and its details: reference, title, series, readings,
and the length it is meant to run to. Your translation is not sent.

What comes back is a short summary, then remarks under five heads:
faithfulness to the text, structure and flow, clarity for listeners,
illustration and application, and doctrine. A remark that is about a place has
**Show the place**, which goes to it.

With the remarks come small changes: a sentence or short paragraph rewritten,
or a sentence or two added. Each is a card with the words it is about, the
words offered, and the reason. **Apply** makes the change in the sermon as one
step, which `Ctrl+Z` takes back; **Show** goes to the place; **Dismiss** puts
the card aside. A change is known by the words it quotes, so a card whose
words you have since rewritten says that it no longer applies, and one whose
new words are in the sermon says so, whether Apply put them there or you did.

Every remark and every card has **Discuss**, which opens a conversation with
Claude about that one thing: ask what it meant, or say why you disagree. Each
message goes with the sermon as it then stands, so Claude answers from the
page as it is and not as it was. If the talk comes to better wording, Claude
changes the card to it, and the card's Apply makes the new change; wording
that comes of a remark is added as a card under the same head. One answer is
waited for at a time.

The analysis is kept in the passage's folder as `analysis.json`, with what was
said about it, and is there the next time the sermon is opened. **Analyse
again** replaces all of it.

**Claude settings…** in the document menu holds three things:

- **The API key**, made at platform.claude.com. It is kept in the desktop's
  keyring (the Secret Service on Linux, the Keychain on a Mac), and where
  there is none, in `~/.config/omaverse/anthropic-api-key`, readable by you
  alone. It is never put in the Library, so it is not carried to another
  machine by whatever syncs your documents: each machine is given its own.
  `ANTHROPIC_API_KEY` is used if no key has been saved.
- **The model.** Claude Fable 5.2 unless another is chosen; Opus 5.5 and
  Sonnet 5.5 cost less.
- **The doctrinal standard**: what you hold to, in your own words, such as a
  confession or a statement of faith. Doctrine is read against it. Left empty,
  only what plainly contradicts the creeds is remarked on. It is kept in
  `~/.config/omaverse/config.toml`, and so is set on each machine.

Use of the API is billed by Anthropic to the account the key belongs to.

### Notes

Select some words and press `Ctrl+Shift+A`, or click any underlined phrase. The
note opens with the cursor already in it; `Ctrl+Enter` files it, `Escape`
abandons it.

A note is either your own comment or a quotation. Filling in the source marks it
as a quotation, so the file records whose words they are rather than leaving you
to remember months later. Sources already used in the same outline are offered
back with one click, which keeps the wording consistent without a bibliography
to maintain.

In the file an annotated phrase is `==the words==[^n1]`, with the note itself
written as an ordinary Markdown footnote at the foot of the file:

```markdown
[^n1]: The word is stronger than it looks in English.

[^n2]: > An invented sentence standing in for a quoted paragraph.
    >
    > — A. Author, Some Commentary, p. 52
```

Both render correctly elsewhere: Obsidian shows `==` as a highlight and the
quotation as a blockquote with its attribution. Deleting a note unwraps the
phrase, leaving the text as it was.

### Folding

The triangles are painted on a layer over the text view rather than written
into the text, because a marker character in the buffer would end up in the file.

GtkTextView has no real folding either. An `invisible` tag hides the glyphs but
keeps the line boxes, so a folded section leaves a blank hole exactly as tall as what
it hid. Folding therefore removes the lines from the buffer and parks them with
a `GtkTextMark`, which moves with surrounding edits. Everything that reads the
document -- saving, re-parsing -- goes through `full_text()`, which splices the
parked text back, so a fold can never cost you content.

### Design notes

The text buffer holds the file verbatim and is the single source of truth. The
outline tree is derived from it by parsing, so there are no two copies to keep
in sync, and what is saved is exactly what was typed — appearance comes entirely
from tags that hide the `- ` markers and the leading indentation.

Structural editing lives in `src/edit.rs` as pure functions of
(document, selection) → (document, new selection), and line classification for
rendering lives in `src/docview.rs`, also pure. Both are tested without a
display; the widget handlers only translate a keystroke into a command.

## Licence

MIT. See `LICENSE`.
