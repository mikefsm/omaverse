//! Printing. Each of the three document kinds goes onto paper in its own way:
//! an outline is flowing prose, an interlinear is a grid of words, and a
//! diagram is a drawing that has to fit the sheet.
//!
//! Everything is drawn through cairo and pango, the same pair that draws the
//! diagram on screen, so what prints is what was seen.

use crate::diagram::{self, Diagram};
use crate::docview::{self, Line};
use crate::interlinear::Interlinear;
use gtk4::cairo;
use cairo::{Context, PdfSurface};
use gtk4::pango;
use pango::FontDescription;
use std::path::Path;

/// Three quarters of an inch all round.
const MARGIN: f64 = 54.0;
const BODY_FONT: &str = "SBL BibLit, Source Serif 4, Noto Serif, serif";
const WORD_FONT: &str = "SBL BibLit, SBL Greek, SBL Hebrew, serif";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    Letter,
    A4,
    Legal,
}

impl Paper {
    /// Width and height in points, upright.
    fn upright(self) -> (f64, f64) {
        match self {
            Paper::Letter => (612.0, 792.0),
            Paper::A4 => (595.28, 841.89),
            Paper::Legal => (612.0, 1008.0),
        }
    }

    pub fn all() -> [Paper; 3] {
        [Paper::Letter, Paper::A4, Paper::Legal]
    }

    pub fn label(self) -> &'static str {
        match self {
            Paper::Letter => "US Letter",
            Paper::A4 => "A4",
            Paper::Legal => "US Legal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    pub fn all() -> [Orientation; 2] {
        [Orientation::Portrait, Orientation::Landscape]
    }

    pub fn label(self) -> &'static str {
        match self {
            Orientation::Portrait => "Portrait",
            Orientation::Landscape => "Landscape",
        }
    }
}

/// The sheet being printed on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub width: f64,
    pub height: f64,
}

impl Sheet {
    pub fn new(paper: Paper, orientation: Orientation) -> Sheet {
        let (w, h) = paper.upright();
        match orientation {
            Orientation::Portrait => Sheet { width: w, height: h },
            Orientation::Landscape => Sheet { width: h, height: w },
        }
    }

    fn content_width(&self) -> f64 {
        self.width - MARGIN * 2.0
    }

    fn content_height(&self) -> f64 {
        self.height - MARGIN * 2.0
    }
}

/// How many sheets came out, which is worth telling the user and is the only
/// honest way to check pagination: a PDF's own page objects are compressed.
type Done = Result<usize, cairo::Error>;

fn surface(path: &Path, sheet: Sheet) -> Result<PdfSurface, cairo::Error> {
    PdfSurface::new(sheet.width, sheet.height, path)
}

fn layout(cr: &Context, text: &str, font: &str, size: f64, width: Option<f64>) -> pango::Layout {
    let layout = pangocairo::functions::create_layout(cr);
    let mut desc = FontDescription::from_string(font);
    desc.set_size((size * pango::SCALE as f64) as i32);
    layout.set_font_description(Some(&desc));
    layout.set_text(text);
    if let Some(w) = width {
        layout.set_width((w * pango::SCALE as f64) as i32);
        layout.set_wrap(pango::WrapMode::WordChar);
    }
    layout
}

fn height_of(layout: &pango::Layout) -> f64 {
    layout.pixel_size().1 as f64
}

/// An ordinary Markdown list item, as against prose.
fn is_bullet(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ")
}

/// A dash reads as a dash on screen, where the file is in front of you, but on
/// paper it should look like the list it is.
fn bulleted(line: &str) -> String {
    match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        Some(rest) => format!("\u{2022}\u{2003}{rest}"),
        None => line.to_string(),
    }
}

/// The running foot: which page this is.
fn number_page(cr: &Context, sheet: Sheet, page: usize) {
    let text = format!("{page}");
    let l = layout(cr, &text, BODY_FONT, 8.5, None);
    let w = l.pixel_size().0 as f64;
    cr.set_source_rgb(0.45, 0.45, 0.45);
    cr.move_to((sheet.width - w) / 2.0, sheet.height - MARGIN * 0.62);
    pangocairo::functions::show_layout(cr, &l);
    cr.set_source_rgb(0.0, 0.0, 0.0);
}

// ---- outlines ---------------------------------------------------------------

/// An outline prints as what it is: headings and the prose under them. Folding
/// is a reading convenience and has no bearing on the page, so the caller hands
/// over the whole text.
pub fn export_outline(path: &Path, text: &str, title: &str, sheet: Sheet) -> Done {
    let surface = surface(path, sheet)?;
    let cr = Context::new(&surface)?;
    cr.set_source_rgb(0.0, 0.0, 0.0);

    let kinds = docview::classify(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut y = MARGIN;
    let mut page = 1;
    number_page(&cr, sheet, page);

    if !title.is_empty() {
        let l = layout(&cr, title, BODY_FONT, 20.0, Some(sheet.content_width()));
        cr.move_to(MARGIN, y);
        pangocairo::functions::show_layout(&cr, &l);
        y += height_of(&l) + 16.0;
    }

    // Consecutive body lines are one paragraph in Markdown, so they are joined
    // and re-wrapped to the page instead of keeping the file's hard breaks,
    // which would leave every line short.
    let mut blocks: Vec<(usize, String)> = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        let raw = lines.get(i).copied().unwrap_or("");
        let runs_on = match (kind, blocks.last()) {
            (Line::Body { .. }, Some((last, _))) => {
                matches!(kinds.get(*last), Some(Line::Body { depth, indent })
                    if Some(&Line::Body { depth: *depth, indent: *indent }) == kinds.get(i))
                    && !is_bullet(raw)
                    && !is_bullet(lines.get(*last).copied().unwrap_or(""))
            }
            _ => false,
        };
        if runs_on {
            if let Some((_, text)) = blocks.last_mut() {
                text.push(' ');
                text.push_str(raw.trim());
            }
        } else {
            blocks.push((i, raw.to_string()));
        }
    }

    let bottom = sheet.height - MARGIN;
    for (i, raw) in &blocks {
        let (i, raw) = (*i, raw.as_str());
        let kind = &kinds[i];
        let (text, size, indent, space_before, space_after) = match kind {
            // The frontmatter is bookkeeping, and the title is already set.
            Line::Front => continue,
            // The passage a section is about, set small under its heading.
            Line::Ref => (
                docview::ref_marker(raw).unwrap_or("").to_string(),
                8.5,
                4.0,
                0.0,
                3.0,
            ),
            Line::Blank => {
                y += 5.0;
                continue;
            }
            Line::Heading { depth, marker } => {
                let body = raw.get(*marker..).unwrap_or("").trim();
                let depth = *depth as f64;
                (
                    body.to_string(),
                    16.0 - depth * 1.4,
                    depth * 13.0,
                    if depth == 0.0 { 15.0 } else { 11.0 },
                    3.0,
                )
            }
            Line::Body { depth, indent } => (
                bulleted(raw.trim_start()),
                10.5,
                *depth as f64 * 13.0 + *indent as f64 * 5.0,
                0.0,
                1.5,
            ),
            Line::NoteDef => (raw.trim().to_string(), 9.0, 0.0, 0.0, 1.5),
        };
        if text.is_empty() {
            y += 5.0;
            continue;
        }

        let bold = matches!(kind, Line::Heading { .. });
        let font = if bold {
            format!("{BODY_FONT} Bold")
        } else {
            BODY_FONT.to_string()
        };
        let l = layout(&cr, &text, &font, size, Some(sheet.content_width() - indent));
        let h = height_of(&l);

        // A heading that would sit alone at the foot of a page goes over.
        let needed = if bold { h + 26.0 } else { h };
        if y + space_before + needed > bottom {
            cr.show_page()?;
            page += 1;
            number_page(&cr, sheet, page);
            y = MARGIN;
        } else {
            y += space_before;
        }

        cr.move_to(MARGIN + indent, y);
        pangocairo::functions::show_layout(&cr, &l);
        y += h + space_after;
    }

    cr.show_page()?;
    surface.finish();
    Ok(page)
}

// ---- interlinears -----------------------------------------------------------

/// A sheet prints as it reads on screen: each word with its annotations beneath,
/// running on until the line is full.
pub fn export_interlinear(path: &Path, sheet_doc: &Interlinear, sheet: Sheet) -> Done {
    let surface = surface(path, sheet)?;
    let cr = Context::new(&surface)?;
    cr.set_source_rgb(0.0, 0.0, 0.0);

    let rtl = sheet_doc.language.right_to_left();
    let mut y = MARGIN;
    let mut page = 1;
    number_page(&cr, sheet, page);

    let heading = layout(&cr, &sheet_doc.reference, BODY_FONT, 18.0, None);
    cr.move_to(MARGIN, y);
    pangocairo::functions::show_layout(&cr, &heading);
    y += height_of(&heading) + 18.0;

    // Measure every word first: a column is as wide as its widest part.
    struct Column {
        word: pango::Layout,
        rows: Vec<pango::Layout>,
        width: f64,
        height: f64,
    }
    let mut columns = Vec::new();
    for w in &sheet_doc.words {
        let word = layout(&cr, &w.text, WORD_FONT, 15.0, None);
        let rows: Vec<pango::Layout> = sheet_doc
            .rows
            .iter()
            .map(|r| layout(&cr, w.field(r).unwrap_or(""), BODY_FONT, 8.5, None))
            .collect();
        let width = rows
            .iter()
            .map(|l| l.pixel_size().0 as f64)
            .fold(word.pixel_size().0 as f64, f64::max);
        let height = height_of(&word) + rows.iter().map(height_of).sum::<f64>();
        columns.push(Column { word, rows, width, height });
    }

    const GUTTER: f64 = 12.0;
    let bottom = sheet.height - MARGIN;
    let mut row: Vec<&Column> = Vec::new();
    let mut used = 0.0;

    // Nothing is drawn until a line is full, since a right-to-left line can
    // only be placed once its whole width is known.
    let draw = |row: &Vec<&Column>, y: f64| {
        let mut x = MARGIN;
        let ordered: Vec<&&Column> = if rtl {
            row.iter().rev().collect()
        } else {
            row.iter().collect()
        };
        for column in ordered {
            let mut cy = y;
            let centre = |l: &pango::Layout, x: f64, width: f64| x + (width - l.pixel_size().0 as f64) / 2.0;
            cr.move_to(centre(&column.word, x, column.width), cy);
            pangocairo::functions::show_layout(&cr, &column.word);
            cy += height_of(&column.word);
            for r in &column.rows {
                cr.move_to(centre(r, x, column.width), cy);
                pangocairo::functions::show_layout(&cr, r);
                cy += height_of(r);
            }
            x += column.width + GUTTER;
        }
    };

    for column in &columns {
        let step = column.width + GUTTER;
        if used + step > sheet.content_width() && !row.is_empty() {
            let tall = row.iter().map(|c| c.height).fold(0.0, f64::max);
            if y + tall > bottom {
                cr.show_page()?;
                page += 1;
                number_page(&cr, sheet, page);
                y = MARGIN;
            }
            draw(&row, y);
            y += tall + 16.0;
            row.clear();
            used = 0.0;
        }
        row.push(column);
        used += step;
    }
    if !row.is_empty() {
        let tall = row.iter().map(|c| c.height).fold(0.0, f64::max);
        if y + tall > bottom {
            cr.show_page()?;
            page += 1;
            number_page(&cr, sheet, page);
            y = MARGIN;
        }
        draw(&row, y);
    }

    cr.show_page()?;
    surface.finish();
    Ok(page)
}

// ---- diagrams ---------------------------------------------------------------

/// A diagram prints on one page, scaled to fill it. A sentence diagram that
/// spills onto a second sheet is no use at all.
pub fn export_diagram(path: &Path, d: &Diagram, sheet: Sheet) -> Done {
    let surface = surface(path, sheet)?;
    let cr = Context::new(&surface)?;
    cr.set_source_rgb(0.0, 0.0, 0.0);

    let heading = layout(&cr, &d.reference, BODY_FONT, 14.0, None);
    cr.move_to(MARGIN, MARGIN * 0.55);
    pangocairo::functions::show_layout(&cr, &heading);

    // What the drawing covers, words included.
    let mut bounds: Option<(f64, f64, f64, f64)> = None;
    let mut stretch = |x: f64, y: f64| {
        bounds = Some(match bounds {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    };
    for line in &d.lines {
        stretch(line.x1, line.y1);
        stretch(line.x2, line.y2);
    }
    // Words are measured and drawn in the diagram's own units, so the whole
    // thing scales together and the page shows what the screen showed.
    let mut words = Vec::new();
    for label in &d.labels {
        // In the diagram's units, as on the canvas, and not in points.
        let l = layout(&cr, &label.text, WORD_FONT, 15.0, None);
        let mut font = FontDescription::from_string(WORD_FONT);
        font.set_absolute_size(diagram::WORD_SIZE * pango::SCALE as f64);
        l.set_font_description(Some(&font));
        let (w, h) = l.pixel_size();
        let (ax, ay, angle) = d.anchor_of(label);
        let reach = w as f64 / 2.0 + 2.0;
        stretch(ax - reach, ay - h as f64);
        stretch(ax + reach, ay + 4.0);
        words.push((l, ax, ay, angle, w as f64));
    }

    let Some((x0, y0, x1, y1)) = bounds else {
        cr.show_page()?;
        surface.finish();
        return Ok(1);
    };

    let top = MARGIN;
    let usable_h = sheet.content_height() - 10.0;
    let (dw, dh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    // Fill the page, but never blow a small diagram up past legibility.
    let scale = (sheet.content_width() / dw).min(usable_h / dh).min(2.5);
    cr.translate(
        MARGIN + (sheet.content_width() - dw * scale) / 2.0,
        top + (usable_h - dh * scale) / 2.0,
    );
    cr.scale(scale, scale);
    cr.translate(-x0, -y0);

    cr.set_line_width(1.4 / scale);
    for line in &d.lines {
        match line.stroke {
            diagram::Stroke::Solid => cr.set_dash(&[], 0.0),
            diagram::Stroke::Dotted => cr.set_dash(&[4.0 / scale, 4.0 / scale], 0.0),
        }
        cr.move_to(line.x1, line.y1);
        cr.line_to(line.x2, line.y2);
        cr.stroke()?;
    }
    cr.set_dash(&[], 0.0);
    for (jx, jy) in d.joints() {
        cr.arc(jx, jy, 2.6 / scale, 0.0, std::f64::consts::TAU);
        cr.fill()?;
    }

    for (l, ax, ay, angle, w) in words {
        cr.save()?;
        cr.translate(ax, ay);
        if angle != 0.0 {
            cr.rotate(angle);
        }
        let baseline = l.baseline() as f64 / pango::SCALE as f64;
        cr.move_to(-w / 2.0, -baseline - 2.0);
        pangocairo::functions::show_layout(&cr, &l);
        cr.restore()?;
    }

    cr.show_page()?;
    surface.finish();
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interlinear::Language;

    fn tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("omaverse-pdf-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn paper_turns_on_its_side() {
        let up = Sheet::new(Paper::Letter, Orientation::Portrait);
        let over = Sheet::new(Paper::Letter, Orientation::Landscape);
        assert_eq!((up.width, up.height), (612.0, 792.0));
        assert_eq!((over.width, over.height), (792.0, 612.0));
        assert_eq!(Sheet::new(Paper::A4, Orientation::Portrait).width, 595.28);
    }

    #[test]
    fn an_outline_prints_and_runs_to_more_than_one_page() {
        let mut text = String::from("---\ntitle: Jude\n---\n\n# Greeting\n\n");
        for i in 0..240 {
            text.push_str(&format!("A line of the body, number {i}.\n\n"));
        }
        let path = tmp("outline.pdf");
        let pages =
            export_outline(&path, &text, "Jude", Sheet::new(Paper::Letter, Orientation::Portrait))
                .expect("should write");
        let bytes = std::fs::read(&path).expect("a file");
        assert!(bytes.starts_with(b"%PDF"), "a real PDF");
        assert!(bytes.len() > 2000, "with something on it");
        assert!(pages > 1, "that long a document needs more than one page");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_short_sheet_fits_one_page_and_a_long_one_does_not() {
        let mut short = Interlinear::new("Jude 4", Language::Greek);
        short.append_text("alpha beta gamma");
        let path = tmp("short.pdf");
        let pages = export_interlinear(&path, &short, Sheet::new(Paper::Letter, Orientation::Portrait))
            .expect("should write");
        assert_eq!(pages, 1);
        let _ = std::fs::remove_file(&path);

        let mut long = Interlinear::new("Romans 1", Language::Greek);
        for _ in 0..90 {
            long.append_text("alpha beta gamma delta epsilon zeta eta theta");
        }
        let path = tmp("long.pdf");
        let pages = export_interlinear(&path, &long, Sheet::new(Paper::Letter, Orientation::Portrait))
            .expect("should write");
        assert!(pages > 1, "a chapter does not fit one sheet, got {pages}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_interlinear_prints() {
        let mut doc = Interlinear::new("Jude 4", Language::Greek);
        doc.append_text("alpha beta gamma delta epsilon");
        doc.word_mut("w1").unwrap().set_field("gloss", "first");
        let path = tmp("sheet.pdf");
        export_interlinear(&path, &doc, Sheet::new(Paper::Letter, Orientation::Portrait))
            .expect("should write");
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_hebrew_sheet_prints_without_complaint() {
        let mut doc = Interlinear::new("Genesis 1:1", Language::Hebrew);
        doc.append_text("\u{05D1}\u{05B0}\u{05BC}\u{05E8}\u{05B5}\u{05D0}\u{05E9}\u{05C1}\u{05B4}\u{05D9}\u{05EA} \u{05D1}\u{05B8}\u{05BC}\u{05E8}\u{05B8}\u{05D0}");
        let path = tmp("hebrew.pdf");
        export_interlinear(&path, &doc, Sheet::new(Paper::A4, Orientation::Portrait))
            .expect("should write");
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_diagram_prints_on_one_page() {
        let mut d = Diagram::new("John 1:1");
        let base = d.add_line(crate::diagram::Preset::Base, 300.0, 300.0);
        let divider = d.add_line(crate::diagram::Preset::Divider, 280.0, 300.0);
        d.settle_line(&divider, 12.0);
        let label = d.add_free_label("alpha", 250.0, 300.0);
        d.set_rest(&label, &base, 0.2);

        let path = tmp("diagram.pdf");
        let pages = export_diagram(&path, &d, Sheet::new(Paper::Letter, Orientation::Landscape))
            .expect("should write");
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
        assert_eq!(pages, 1, "a diagram belongs on one sheet");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_empty_diagram_still_prints() {
        let d = Diagram::new("Nothing yet");
        let path = tmp("empty.pdf");
        export_diagram(&path, &d, Sheet::new(Paper::Letter, Orientation::Landscape))
            .expect("should write");
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
        let _ = std::fs::remove_file(&path);
    }
}


// ---- sermons ----------------------------------------------------------------

/// A sermon is printed to be preached from: large, in a plain book face, and
/// near to the edge of the sheet. Three eighths of an inch all round.
const SERMON_MARGIN: f64 = 27.0;
const SERMON_FONT: &str = "Times New Roman, Liberation Serif, Tinos, Times, serif";
const SERMON_BODY: f64 = 16.0;
const SERMON_SMALL: f64 = 8.0;
/// Whether a sermon's notes are gathered after its last words, as end
/// notes, and not set at the foot of the page that calls each.
const NOTES_AT_END: bool = true;
/// The room kept at the foot of the words for the page's number. It stands
/// inside the margin and not in it: a printer cannot print to the edge of
/// its paper, and a number set in the margin is lost.
const SERMON_FOOT: f64 = 14.0;
/// The size of each depth of heading, the first being a single `#`.
const SERMON_HEADS: [f64; 4] = [24.0, 22.0, 20.0, 18.0];

/// A layout whose words are marked up, in the sermon's face.
fn sermon_layout(cr: &Context, markup: &str, size: f64, bold: bool, width: f64) -> pango::Layout {
    let layout = pangocairo::functions::create_layout(cr);
    // A point of type is a point of paper: without this the sizes asked for
    // come out a third again as large, being taken for a screen's.
    pangocairo::functions::context_set_resolution(&layout.context(), 72.0);
    layout.context_changed();
    let mut desc = FontDescription::from_string(SERMON_FONT);
    desc.set_size((size * pango::SCALE as f64) as i32);
    if bold {
        desc.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&desc));
    layout.set_width((width.max(40.0) * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_markup(markup);
    layout
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A footnote's definition, `[^id]: words`, as its name and its words.
fn note_definition(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start().strip_prefix("[^")?;
    let (id, words) = rest.split_once("]:")?;
    (!id.is_empty() && !id.contains(char::is_whitespace)).then(|| (id.to_string(), words.trim().to_string()))
}

/// Turn a line of a sermon into marked-up words: its emphasis drawn and the
/// marks that made it left out, and each footnote's call set as a small
/// raised number. Says, too, where in the words each call falls, counted in
/// bytes of the words alone, and which footnote it calls.
fn sermon_markup(line: &str, numbers: &mut Vec<String>) -> (String, Vec<(usize, usize)>) {
    // `--` is typed for a dash, and is set as one.
    let line = &crate::writer::dashes(line);
    let chars: Vec<char> = line.chars().collect();
    let mut looks: Vec<Vec<&str>> = vec![Vec::new(); chars.len()];
    let mut hidden = vec![false; chars.len()];
    // The footnote called at each place, set after the character there.
    let mut calls: Vec<Option<String>> = vec![None; chars.len() + 1];
    for span in docview::emphasis(line) {
        let tag = match span.kind {
            docview::Emphasis::Strong => "b",
            docview::Emphasis::Em => "i",
            docview::Emphasis::Code => "tt",
            docview::Emphasis::Underline => "u",
        };
        for look in looks.iter_mut().take(span.text.1).skip(span.text.0) {
            look.push(tag);
        }
        for at in (span.whole.0..span.text.0).chain(span.text.1..span.whole.1) {
            hidden[at] = true;
        }
    }
    for anchor in docview::anchors(line) {
        for at in (anchor.span.0..anchor.text.0).chain(anchor.text.1..anchor.span.1) {
            hidden[at] = true;
        }
        calls[anchor.span.1] = Some(anchor.id.clone());
    }
    // A call that stands by itself, with no words marked for it: `[^id]`.
    let mut at = 0;
    while at + 1 < chars.len() {
        if chars[at] == '[' && chars[at + 1] == '^' && !hidden[at] {
            if let Some(close) = (at + 2..chars.len()).find(|n| chars[*n] == ']') {
                let id: String = chars[at + 2..close].iter().collect();
                if !id.is_empty() && !id.contains(char::is_whitespace) {
                    for gone in hidden.iter_mut().take(close + 1).skip(at) {
                        *gone = true;
                    }
                    calls[close + 1] = Some(id);
                    at = close + 1;
                    continue;
                }
            }
        }
        at += 1;
    }

    let mut out = String::new();
    let mut plain = 0;
    let mut refs = Vec::new();
    let mut call = |out: &mut String, plain: &mut usize, id: &Option<String>| {
        let Some(id) = id else { return };
        let number = match numbers.iter().position(|n| n == id) {
            Some(at) => at + 1,
            None => {
                numbers.push(id.clone());
                numbers.len()
            }
        };
        refs.push((*plain, number));
        let said = number.to_string();
        *plain += said.len();
        out.push_str(&format!("<span size='{}' rise='{}'>{said}</span>", 9 * 1024, 6 * 1024));
    };
    let mut at = 0;
    while at < chars.len() {
        call(&mut out, &mut plain, &calls[at]);
        let mut to = at + 1;
        while to < chars.len() && hidden[to] == hidden[at] && looks[to] == looks[at] && calls[to].is_none() {
            to += 1;
        }
        if !hidden[at] {
            let run: String = chars[at..to].iter().collect();
            plain += run.len();
            for tag in &looks[at] {
                out.push_str(&format!("<{tag}>"));
            }
            out.push_str(&escape(&run));
            for tag in looks[at].iter().rev() {
                out.push_str(&format!("</{tag}>"));
            }
        }
        at = to;
    }
    call(&mut out, &mut plain, &calls[chars.len()]);
    (out, refs)
}

/// The page a sermon is being set on: how far down it has got, and the
/// footnotes that are to go at its foot.
struct SermonPage<'a> {
    cr: &'a Context,
    sheet: Sheet,
    y: f64,
    page: usize,
    feet: Vec<pango::Layout>,
    feet_height: f64,
    /// Whether what is being set is a prompt, which stands on a grey ground.
    shaded: bool,
}

impl SermonPage<'_> {
    fn width(&self) -> f64 {
        self.sheet.width - SERMON_MARGIN * 2.0
    }

    /// Where the words must stop, with these footnotes and so much more of
    /// them under.
    fn bottom(&self, more: f64) -> f64 {
        let feet = self.feet_height + more;
        self.sheet.height - SERMON_MARGIN - SERMON_FOOT - if feet > 0.0 { feet + 10.0 } else { 0.0 }
    }

    /// The page's number, small, at the foot of the page on the right, its
    /// foot on the margin.
    fn number(&self) {
        let l = sermon_layout(self.cr, &self.page.to_string(), 9.0, false, 200.0);
        let w = l.pixel_size().0 as f64;
        self.cr.set_source_rgb(0.2, 0.2, 0.2);
        self.cr.move_to(self.sheet.width - SERMON_MARGIN - w, self.sheet.height - SERMON_MARGIN - 10.5);
        pangocairo::functions::show_layout(self.cr, &l);
        self.cr.set_source_rgb(0.0, 0.0, 0.0);
    }

    /// Set the page's footnotes at its foot, under a short rule.
    fn feet(&mut self) {
        if self.feet.is_empty() {
            return;
        }
        let mut y = self.sheet.height - SERMON_MARGIN - SERMON_FOOT - self.feet_height;
        self.cr.set_line_width(0.5);
        self.cr.move_to(SERMON_MARGIN, y - 5.0);
        self.cr.line_to(SERMON_MARGIN + 130.0, y - 5.0);
        let _ = self.cr.stroke();
        for foot in self.feet.drain(..) {
            self.cr.move_to(SERMON_MARGIN, y);
            pangocairo::functions::show_layout(self.cr, &foot);
            y += height_of(&foot) + 2.0;
        }
        self.feet_height = 0.0;
    }

    fn turn(&mut self) -> Result<(), cairo::Error> {
        self.feet();
        self.cr.show_page()?;
        self.page += 1;
        self.number();
        self.y = SERMON_MARGIN;
        Ok(())
    }

    /// Set a paragraph a line at a time, going over to the next page when
    /// the one in hand is full; and with each line, the footnotes it calls.
    /// `keep` is how much room must be left under its first line, so that a
    /// heading is not left alone at the foot of a page.
    fn set(
        &mut self,
        words: &pango::Layout,
        x: f64,
        refs: &[(usize, usize)],
        notes: &[(usize, String)],
        keep: f64,
    ) -> Result<(), cairo::Error> {
        // Notes are gathered at the end of the sermon and not set at the
        // foot of each page, so no line brings any to its page.
        let (refs, notes): (&[(usize, usize)], &[(usize, String)]) = match NOTES_AT_END {
            true => (&[], &[]),
            false => (refs, notes),
        };
        let unit = pango::SCALE as f64;
        let mut lines = words.iter();
        let mut first = true;
        loop {
            let Some(line) = lines.line_readonly() else { break };
            let (_, around) = lines.line_extents();
            let height = around.height() as f64 / unit;
            let (from, to) = (line.start_index() as usize, (line.start_index() + line.length()) as usize);
            // The footnotes called in this line, which must be on its page.
            let called: Vec<pango::Layout> = refs
                .iter()
                .filter(|(at, _)| *at >= from && (*at < to || to == from))
                .filter_map(|(_, number)| notes.iter().find(|(n, _)| n == number))
                .map(|(number, said)| {
                    let (said, _) = sermon_markup(said, &mut Vec::new());
                    sermon_layout(self.cr, &format!("{number}. {said}"), SERMON_SMALL, false, self.width())
                })
                .collect();
            let more: f64 = called.iter().map(|l| height_of(l) + 2.0).sum();
            let wanted = height + if first { keep } else { 0.0 };
            if self.y + wanted > self.bottom(more) && self.y > SERMON_MARGIN {
                self.turn()?;
            }
            self.feet_height += more;
            self.feet.extend(called);
            if self.shaded {
                self.cr.set_source_rgb(0.91, 0.91, 0.91);
                self.cr.rectangle(x - 4.0, self.y, self.sheet.width - SERMON_MARGIN - x + 4.0, height);
                let _ = self.cr.fill();
                self.cr.set_source_rgb(0.0, 0.0, 0.0);
            }
            self.cr.move_to(
                x + around.x() as f64 / unit,
                self.y + (lines.baseline() - around.y()) as f64 / unit,
            );
            pangocairo::functions::show_layout_line(self.cr, &line);
            self.y += height;
            first = false;
            if !lines.next_line() {
                break;
            }
        }
        Ok(())
    }
}

/// A sermon on paper. `about` is what is recorded of it -- its passage, its
/// series, where and when it is preached -- and is set small at the head of
/// the first page, under the sermon's name.
pub fn export_sermon(path: &Path, text: &str, title: &str, about: &[String], sheet: Sheet) -> Done {
    let surface = surface(path, sheet)?;
    let cr = Context::new(&surface)?;
    cr.set_source_rgb(0.0, 0.0, 0.0);
    let mut on = SermonPage { cr: &cr, sheet, y: SERMON_MARGIN, page: 1, feet: Vec::new(), feet_height: 0.0, shaded: false };
    on.number();
    let width = on.width();

    // What is recorded of the sermon, small, before anything else.
    let mut head: Vec<String> = Vec::new();
    if !title.is_empty() {
        head.push(format!("<b>{}</b>", escape(title)));
    }
    head.extend(about.iter().filter(|line| !line.is_empty()).map(|line| escape(line)));
    if !head.is_empty() {
        let l = sermon_layout(&cr, &head.join("\n"), SERMON_SMALL, false, width);
        on.set(&l, SERMON_MARGIN, &[], &[], 0.0)?;
        on.y += 8.0;
    }

    let lines: Vec<&str> = text.lines().collect();
    // The frontmatter is bookkeeping, and footnotes go where they are called.
    let front = match lines.first().is_some_and(|l| l.trim_end() == "---") {
        true => lines.iter().skip(1).position(|l| l.trim_end() == "---").map_or(0, |n| n + 2),
        false => 0,
    };
    let defined: Vec<(String, String)> = lines.iter().filter_map(|l| note_definition(l)).collect();
    // Footnotes are numbered as they are called, so every line is read for
    // its calls before any is set.
    let items = crate::writer::list_items(text);
    let prompted = crate::writer::prompts(text);
    let mut numbers: Vec<String> = Vec::new();
    let marked: Vec<Option<(String, Vec<(usize, usize)>)>> = lines
        .iter()
        .enumerate()
        .map(|(n, raw)| {
            if n < front || raw.trim().is_empty() || note_definition(raw).is_some() {
                return None;
            }
            let hashes = raw.chars().take_while(|c| *c == '#').count();
            let words = match items.get(n).copied().flatten() {
                Some((_, _, end)) => raw.chars().skip(end).collect::<String>(),
                None if (1..=6).contains(&hashes) && raw[hashes..].starts_with([' ', '\t']) => {
                    raw[hashes..].trim().to_string()
                }
                None => match crate::writer::prompt_opens(raw) {
                    Some(at) => raw.chars().skip(at).collect(),
                    None => raw.trim_start().trim_start_matches('>').trim_start().to_string(),
                },
            };
            Some(sermon_markup(&words, &mut numbers))
        })
        .collect();
    let notes: Vec<(usize, String)> = numbers
        .iter()
        .enumerate()
        .filter_map(|(n, id)| Some((n + 1, defined.iter().find(|(d, _)| d == id)?.1.clone())))
        .collect();

    // A bullet or a count, as it is set; and the room each list gives to
    // them, which is that of its longest, so that its words begin in line.
    let marker = |n: usize| -> Option<String> {
        let (_, lead, end) = items.get(n).copied().flatten()?;
        let said: String = lines[n].chars().skip(lead).take(end - lead).collect();
        Some(match said.trim() {
            "-" | "*" | "+" => "\u{2022}".to_string(),
            other => other.to_string(),
        })
    };
    let mut rooms: Vec<f64> = Vec::new();
    for (n, item) in items.iter().enumerate() {
        let (Some((list, _, _)), Some(said)) = (item, marker(n)) else { continue };
        if rooms.len() <= *list {
            rooms.resize(*list + 1, 0.0);
        }
        let wide = sermon_layout(&cr, &escape(&said), SERMON_BODY, false, 400.0).pixel_size().0 as f64;
        rooms[*list] = rooms[*list].max(wide + SERMON_BODY * 0.4);
    }

    // The lists open above the line in hand: how far in each is written,
    // and where on the sheet its words begin.
    let mut open: Vec<(usize, f64)> = Vec::new();
    let mut gap: f64 = 0.0;
    for (n, raw) in lines.iter().enumerate() {
        if n < front || note_definition(raw).is_some() {
            continue;
        }
        if raw.trim().is_empty() {
            gap = 9.0;
            continue;
        }
        let Some((words, refs)) = &marked[n] else { continue };
        let column = raw.chars().take_while(|c| *c == ' ' || *c == '\t').fold(0, |column, c| match c {
            '\t' => column + 4 - column % 4,
            _ => column + 1,
        });
        let hashes = raw.chars().take_while(|c| *c == '#').count();
        let trimmed = raw.trim();
        let rule = trimmed.len() >= 3
            && trimmed.chars().all(|c| c == trimmed.chars().next().unwrap_or(' ') || c == ' ')
            && trimmed.starts_with(['-', '*', '_']);

        if let (Some((list, _, _)), Some(said)) = (items.get(n).copied().flatten(), marker(n)) {
            while open.last().is_some_and(|(c, _)| *c >= column) {
                open.pop();
            }
            let x = SERMON_MARGIN + open.last().map_or(0.0, |(_, x)| *x);
            let room = rooms.get(list).copied().unwrap_or(SERMON_BODY * 1.5);
            open.push((column, x - SERMON_MARGIN + room));
            // A little air between one item and the next.
            on.y += gap.max(6.5);
            let l = sermon_layout(&cr, words, SERMON_BODY, false, width - (x - SERMON_MARGIN) - room);
            // The count goes on the line its words begin on, wherever the
            // page that line is set on turns out to be.
            let count = sermon_layout(&cr, &escape(&said), SERMON_BODY, false, 400.0);
            let first = l.iter().line_extents().1.height() as f64 / pango::SCALE as f64;
            if on.y + first > on.bottom(0.0) && on.y > SERMON_MARGIN {
                on.turn()?;
            }
            cr.move_to(x, on.y);
            pangocairo::functions::show_layout(&cr, &count);
            on.set(&l, x + room, refs, &notes, 0.0)?;
        } else if rule {
            open.clear();
            on.y += gap.max(6.0) + 4.0;
            cr.set_line_width(0.6);
            cr.move_to(SERMON_MARGIN, on.y);
            cr.line_to(sheet.width - SERMON_MARGIN, on.y);
            cr.stroke()?;
            on.y += 6.0;
        } else if (1..=6).contains(&hashes) && raw[hashes..].starts_with([' ', '\t']) {
            open.clear();
            let size = SERMON_HEADS[(hashes - 1).min(SERMON_HEADS.len() - 1)];
            if on.y > SERMON_MARGIN {
                on.y += gap.max(6.0) + 6.0;
            }
            let l = sermon_layout(&cr, words, size, true, width);
            on.set(&l, SERMON_MARGIN, refs, &notes, SERMON_BODY * 2.6)?;
            on.y += 3.0;
        } else {
            // Words set in under an item stay under it; words at the margin
            // are the end of every list.
            while open.last().is_some_and(|(c, _)| *c >= column) {
                open.pop();
            }
            let quoted = raw.trim_start().starts_with('>');
            // A prompt is for the preacher: on a grey ground, the width of
            // the page, so that it is not taken for something to say.
            let prompt = prompted.get(n).copied().unwrap_or(false);
            let inset = open.last().map_or(0.0, |(_, x)| *x)
                + if prompt { 4.0 } else if quoted { SERMON_BODY * 1.2 } else { 0.0 };
            on.y += gap.max(3.0);
            let words = if quoted { format!("<i>{words}</i>") } else { words.clone() };
            let l = sermon_layout(&cr, &words, SERMON_BODY, false, width - inset - if prompt { 4.0 } else { 0.0 });
            on.shaded = prompt;
            on.set(&l, SERMON_MARGIN + inset, refs, &notes, 0.0)?;
            on.shaded = false;
        }
        gap = 0.0;
    }

    on.feet();
    // The notes, after the last of the words: each under the number it was
    // called by.
    if NOTES_AT_END && !notes.is_empty() {
        on.y += 22.0;
        let head = sermon_layout(&cr, "<b>Notes</b>", SERMON_SMALL + 2.0, false, width);
        on.set(&head, SERMON_MARGIN, &[], &[], 24.0)?;
        on.y += 3.0;
        for (number, said) in &notes {
            let (said, _) = sermon_markup(said, &mut Vec::new());
            let tag = sermon_layout(&cr, &format!("{number}."), SERMON_SMALL, false, 40.0);
            let room = (tag.pixel_size().0 as f64 + 5.0).max(14.0);
            let l = sermon_layout(&cr, &said, SERMON_SMALL, false, width - room);
            if on.y + height_of(&l).min(12.0) > on.bottom(0.0) {
                on.turn()?;
            }
            cr.move_to(SERMON_MARGIN, on.y);
            pangocairo::functions::show_layout(&cr, &tag);
            on.set(&l, SERMON_MARGIN + room, &[], &[], 0.0)?;
            on.y += 3.0;
        }
    }
    cr.show_page()?;
    let pages = on.page;
    surface.finish();
    Ok(pages)
}

#[cfg(test)]
mod sermon_tests {
    use super::*;

    #[test]
    fn a_line_is_marked_up_and_its_footnotes_are_numbered() {
        let mut numbers = Vec::new();
        let (words, refs) = sermon_markup("God is **faithful** & ==true==[^a] always[^b].", &mut numbers);
        assert_eq!(
            words,
            "God is <b>faithful</b> &amp; true<span size='9216' rise='6144'>1</span> always<span size='9216' rise='6144'>2</span>."
        );
        assert_eq!(numbers, ["a", "b"]);
        // Each call is placed by where it falls in the words themselves.
        assert_eq!(refs, [("God is faithful & true".len(), 1), ("God is faithful & true1 always".len(), 2)]);
        // The same footnote called again keeps its number.
        assert_eq!(sermon_markup("Again[^a]", &mut numbers).1, [(5, 1)]);
        assert_eq!(note_definition("[^a]: Hebrews 11:11"), Some(("a".to_string(), "Hebrews 11:11".to_string())));
        assert_eq!(note_definition("Not one"), None);
    }

    /// Set a sermon on paper, to be looked at. With `OMAVERSE_SERMON` naming
    /// a sermon and `OMAVERSE_PDF` where to put it, that sermon; and without,
    /// a short one, to be sure that it can be done at all.
    #[test]
    fn a_sermon_goes_onto_paper() {
        let text = match std::env::var("OMAVERSE_SERMON") {
            Ok(path) => std::fs::read_to_string(path).unwrap(),
            Err(_) => "---\ntitle: T\n---\n\n# One\n\n1. First ==point==[^n]\n    a. Under it\n        i. Deeper\n        iii. Deeper still\n\nWords.\n\n[^n]: A note.\n".to_string(),
        };
        let out = match std::env::var("OMAVERSE_PDF") {
            Ok(path) => std::path::PathBuf::from(path),
            Err(_) => std::env::temp_dir().join(format!("omaverse-sermon-{}.pdf", std::process::id())),
        };
        let about = ["Genesis 21:1-8".to_string(), "Series: Genesis · Preached 2026-12-20".to_string()];
        let pages = export_sermon(&out, &text, "The Title", &about, Sheet::new(Paper::Letter, Orientation::Portrait)).unwrap();
        assert!(pages >= 1);
        if std::env::var("OMAVERSE_PDF").is_err() {
            let _ = std::fs::remove_file(out);
        }
    }
}
