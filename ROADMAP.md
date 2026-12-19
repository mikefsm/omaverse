# Roadmap

Where Omaverse is going, written down so that work put off is not work
forgotten. The order is the order it is meant to be built in.

## The workflow it serves

A book is outlined whole before any of it is preached. Each sermon then goes
back over the outline of its passage, works through an interlinear, diagrams
the Greek or Hebrew, and translates from the diagram. The sermon is written
last. Old Testament passages are often worked twice, once in Hebrew and once in
the Greek of the Septuagint.

So the library is a book, then its passages:

```
Genesis/
  Genesis.md                  the outline of the whole book
  18.1-33/
    passage.toml              which verses these are, and what they are called
    Greek interlinear.toml
    Greek diagram.toml
    Hebrew interlinear.toml
    Hebrew diagram.toml
    Notes.md
    Sermon.md
```

A sermon's passage does not have to match a section of the outline. What ties
them together is the verses each one covers.

## 1. Books and passages — done

- A book is a folder with its outline in it; **New book** makes one.
- **Work on this passage**, from a section of the outline, starts a passage
  folder for those verses.
- The Library lists each book's outline, then its passages in the order they
  fall in the book, each with its pieces.
- An interlinear, and the diagram made from it, are named for their language,
  so a passage can hold a Hebrew pair and a Greek pair side by side.
- Notes and the sermon are ordinary Markdown documents kept with the passage.

## 2. Translation beside the diagram

- The diagram on the left, the passage verse by verse on the right, each verse
  with a translation and notes beneath it.
- The verses are taken from the interlinear, so nothing is typed twice.
- One translation per language, as with the interlinear and the diagram.
- The verses gathered into one running translation of the passage, to read, to
  print, and to quote in the sermon.

## 3. Writing the sermon

- A live word count, and the speaking time it comes to against a target length.
- The outline section, the translation or the notes alongside while writing.
  They are for the writer and never print.
- A saved print style — typeface, size, margins, line spacing — so a PDF comes
  out ready and nothing is reformatted by hand afterwards.
- Footnotes in the printed sermon.

## 4. The preaching plan

- Each passage already records its sermon's series, tags, and the dates and
  places it was preached (**Sermon details…**); the plan is built on those.
- For each book, the list of sermons: title, passage, date.
- Each entry opens its passage and shows what exists for it so far.
- A calendar across every book, looking six months to a year ahead, and back
  over what has already been preached.

## 5. Later

- **Reading statistics.** The reader keeps every lookup and grade in
  `events.tsv` and every sitting in the plan; nothing is made of them yet.
  How much of a text can be read, which forms keep being looked up, and how
  the reading has gone over time.
- **Paragraphs in the reader**, and a bookmark within a chapter.
- **A better Septuagint, when there is one.** Greek Old Testament sheets are
  filled in from Rahlfs with the CATSS morphology, which is non-commercial and
  has no punctuation. STEPBible has a tagged Greek Old Testament announced
  under CC BY; when it is published it should take over.
- **Daniel in Theodotion, and the A texts of Joshua and Judges**, which Rahlfs
  prints beside the ones used.
- **Seeding a diagram from syntax trees.** The Macula Hebrew and Greek data
  (Clear Bible, CC BY 4.0) carries a syntax tree for every sentence.
- **Show every answer at once**, for checking a finished sheet against the key.
- **A sermon's own title**, separate from the passage's name.

- **Feedback from Claude.** Send the manuscript with a standing set of
  instructions and read the answer beside it. Needs an API key.
- **Lectern.** A link from each sermon in the plan to its recording and
  analysis in Lectern, once it has been preached.
- **Colour.** Notion's text colours, for titles and for marked phrases in the
  text, with a decision about how they are written in Markdown.
- **Books in canonical order** in the Library, rather than alphabetical.
- **A seventh level and beyond.** Nesting stops at six because headings do.
