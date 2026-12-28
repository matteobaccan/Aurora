// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Complete standalone implementation of all 62+ classic Aurora/32 `MACRO\MACLIST.DAT`
//! macros, interactive VGA tools (`Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`,
//! `Stopwtch`, `Keycodes`, `Scrsaver`, `ZapEm`), and 5 live Keyboard Styles
//! (`Aurora`, `CUA`, `Brief`, `WordStar`, `QEdit`) — zero external dependencies.

use crate::linedraw::LineDrawStyle;
use aurora_buffer::{Buffer, Mark, MarkType, detab_string, entab_string};
use aurora_core::{AuroraPalette, ColorAttr, Position, palette_slot};
use aurora_regex::{SearchOptions, search_str};
use aurora_tui::{BorderStyle, VirtualScreen};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ===========================================================================
// 1. Keyboard Emulation Styles (`STYLE/*.AML`: Aurora, CUA, Brief, WordStar, QEdit)
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorKeyStyle {
    #[default]
    Aurora,
    Cua,
    Brief,
    WordStar,
    QEdit,
    MultiEdit,
    WordPerfect,
}

impl EditorKeyStyle {
    pub fn all() -> &'static [(EditorKeyStyle, &'static str, &'static str)] {
        &[
            (Self::Aurora, "Aurora", "Classic Aurora/32 KBD.AML (F3 Save, Ctrl+U/Y Undo/Redo, Alt+L/B/A)"),
            (Self::Cua, "CUA", "Modern Windows/VS Code (Ctrl+S Save, Ctrl+O Open, Ctrl+Z Undo, Ctrl+A All)"),
            (Self::Brief, "Brief", "Classic Brief (Alt+W Save, Alt+M LineMark, Alt+C ColMark, Alt+D DelLine)"),
            (Self::WordStar, "WordStar", "Classic WordStar (Ctrl+Y DelLine, Ctrl+K S Save, Ctrl+Q F Find)"),
            (Self::QEdit, "QEdit", "Classic QEdit/TSE (F2 Save, Ctrl+Y DelLine, Alt+L/K/C/M Block)"),
            (Self::MultiEdit, "MultiEdit", "Classic Multi-Edit MEKBD.AML (F2 Save, F7 Find, Shift+F7 Repl, Ctrl+Y Del)"),
            (Self::WordPerfect, "WordPerfect", "Classic WordPerfect WPKBD.AML (F10 Save, F7 Close, F2 Find, Alt+F4 Mark)"),
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Aurora => "Aurora",
            Self::Cua => "CUA",
            Self::Brief => "Brief",
            Self::WordStar => "WordStar",
            Self::QEdit => "QEdit",
            Self::MultiEdit => "MultiEdit",
            Self::WordPerfect => "WordPerfect",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "aurora" | "default" => Some(Self::Aurora),
            "cua" | "windows" | "modern" => Some(Self::Cua),
            "brief" => Some(Self::Brief),
            "wordstar" | "ws" => Some(Self::WordStar),
            "qedit" | "tse" => Some(Self::QEdit),
            "multiedit" | "multi-edit" | "me" => Some(Self::MultiEdit),
            "wordperfect" | "wp" => Some(Self::WordPerfect),
            _ => None,
        }
    }

    /// Translates a style-specific Edit shortcut into an Aurora canonical key or semantic action tag.
    pub fn translate_edit_key(self, key: &str) -> Option<&'static str> {
        match self {
            Self::Aurora => None,
            Self::Cua => match key {
                "<ctrl s>" => Some("<f3>"),           // Save
                "<ctrl o>" => Some("<alt e>"),        // Open
                "<ctrl z>" => Some("<ctrl u>"),       // Undo
                "<ctrl shift z>" => Some("<ctrl y>"), // Redo
                "<ctrl x>" => Some("<grey->"),        // Cut
                "<ctrl c>" => Some("<grey+>"),        // Copy
                "<ctrl v>" => Some("<grey*>"),        // Paste
                "<ctrl h>" => Some("<ctrl g>"),       // Replace
                "<ctrl a>" => Some("__select_all__"), // Select All
                "<ctrl w>" => Some("<alt q>"),        // Close Window
                "<ctrl f4>" => Some("<alt q>"),       // Close Window
                "<ctrl del>" => Some("<ctrl grey/>"), // Clear Clipboard (CUKBD.AML:327)
                _ => None,
            },
            Self::Brief => match key {
                "<alt w>" => Some("<f3>"),            // Save
                "<alt m>" => Some("<alt l>"),         // Mark Line
                "<alt c>" => Some("<alt b>"),         // Mark Column
                "<alt d>" => Some("<ctrl backspace>"),// Delete Line
                "<alt u>" => Some("<ctrl u>"),        // Undo
                "<alt r>" => Some("<alt i>"),         // Read/Insert File
                "<alt j>" => Some("<ctrl j>"),        // Jump to Line
                "<alt g>" => Some("<ctrl j>"),        // Goto Line
                "<alt b>" => Some("<alt ->"),         // Buffer/File List
                "<alt s>" => Some("<ctrl f>"),        // Search
                "<alt t>" => Some("<ctrl g>"),        // Translate/Replace
                "<f5>" => Some("<ctrl f>"),           // Search
                "<f6>" => Some("<ctrl g>"),           // Replace
                "<ctrl ->" => Some("<alt q>"),        // Close Window
                "<ctrl c>" => Some("<center>"),       // Center Cursor Row
                "<alt f10>" => Some("<alt x>"),       // Exit
                _ => None,
            },
            Self::WordStar => match key {
                "<ctrl e>" => Some("<up>"),             // Diamond Up
                "<ctrl x>" => Some("<down>"),           // Diamond Down
                "<ctrl s>" => Some("<left>"),           // Diamond Left
                "<ctrl d>" => Some("<right>"),          // Diamond Right
                "<ctrl a>" => Some("<ctrl left>"),      // Prev Word
                "<ctrl f>" => Some("<ctrl right>"),     // Next Word
                "<ctrl r>" => Some("<pgup>"),           // Page Up
                "<ctrl c>" => Some("<pgdn>"),           // Page Down
                "<ctrl y>" => Some("<ctrl backspace>"), // Delete Line
                "<ctrl t>" => Some("<ctrl t>"),         // Delete Word Right
                "<ctrl g>" => Some("<del>"),            // Delete Char
                "<ctrl h>" => Some("<backspace>"),      // Backspace
                "<ctrl v>" => Some("<ins>"),            // Toggle Insert
                "<f3>" => Some("<alt e>"),              // Open
                "<f5>" => Some("<ctrl z>"),             // Maximize
                "<f6>" => Some("<ctrl a>"),             // Next Window
                "<alt 0>" => Some("<alt ->"),           // File List
                _ => None,
            },
            Self::QEdit => match key {
                "<f2>" => Some("<f3>"),                 // Save
                "<ctrl y>" => Some("<ctrl backspace>"), // Delete Line
                "<alt k>" => Some("<alt b>"),           // Column Mark
                "<alt 0>" => Some("<alt ->"),           // File List
                "<alt u>" => Some("<ctrl u>"),          // Undo
                "<ctrl n>" => Some("<alt s>"),          // Split Line
                _ => None,
            },
            Self::MultiEdit => match key {
                "<f2>" => Some("<f3>"),                 // Save
                "<f3>" => Some("<alt e>"),              // Open
                "<f6>" => Some("<ctrl a>"),             // Next Window
                "<ctrl y>" => Some("<ctrl backspace>"), // Delete Line
                "<f7>" => Some("<ctrl f>"),             // Find
                "<shift f7>" => Some("<ctrl g>"),       // Replace
                "<alt backspace>" => Some("<ctrl u>"),  // Undo
                "<ctrl f6>" => Some("<alt w>"),         // Window List
                "<alt f6>" => Some("<ctrl z>"),         // Maximize
                "<ctrl home>" => Some("<ctrl pgup>"),   // File Top
                "<ctrl end>" => Some("<ctrl pgdn>"),    // File Bottom
                "<ctrl pgup>" => Some("<ctrl home>"),   // Page Top
                "<ctrl pgdn>" => Some("<ctrl end>"),    // Page Bottom
                _ => None,
            },
            Self::WordPerfect => match key {
                "<f10>" => Some("<f3>"),                // Save
                "<shift f10>" => Some("<alt e>"),       // Open
                "<f7>" => Some("<alt q>"),              // Close Window
                "<f5>" => Some("<alt w>"),              // Window List
                "<f2>" => Some("<ctrl f>"),             // Find
                "<alt f2>" => Some("<ctrl g>"),         // Replace
                "<alt f4>" => Some("<alt a>"),          // Mark Char
                "<ctrl f4>" => Some("<grey->"),         // Cut
                "<shift f3>" => Some("<ctrl a>"),       // Next Window
                "<ctrl backspace>" => Some("<ctrl t>"), // Delete Word
                _ => None,
            },
        }
    }

    /// Generates a formatted keymap reference for the `Keydef` macro.
    pub fn keydef_report(self, custom_macros: &[(String, usize)]) -> String {
        let mut out = format!(
            "=== Aurora-RS Key Assignments (Active Style: {}) ===\n\n",
            self.name()
        );
        out.push_str(
            "Core Aurora/32 Keys:\n\
             \x20 <f1>             Help Topics          <f3>            Save File\n\
             \x20 <f4>             File Manager         <f5> / <ctrl f> Find Dialog\n\
             \x20 <f6>             Erase to EOL         <f10> / <esc>   Menu Bar\n\
             \x20 <ctrl left/rt>   Move +/- 5 chars     <ctrl u/y>      Undo / Redo\n\
             \x20 <ctrl g>         Find & Replace       <ctrl l>        Repeat Last Search\n\
             \x20 <ctrl i>         Incremental Search   <ctrl j>        Go to Line (+/-N)\n\
             \x20 <ctrl r/e>       Record / Play Macro  <ctrl f12>      Macro List (62+)\n\
             \x20 <alt l/b/a/u>    Line/Col/Char/Unmark <alt c/m/o/d>   Copy/Move/Over/Del\n\
             \x20 <alt 1/2/3>      Mark Word/EOL/Para   <alt 4/5/6>     Dup/Swap/Center\n\
             \x20 <alt f/\\/[/]/0>  Fold Block/Tog/O/C/D <ctrl 2/6>      Quick/Cycle Bookmark\n\
             \x20 <alt h>          Split Hex View       <ctrl p/alt p>  Print / Print Block\n\
             \x20 <ctrl d>         Line Draw Mode       <alt =>         ASCII/CP437 Chart\n\
             \x20 <ctrl f5/f6/f8>  MoveSize/Pan/Toolbar <alt q / alt x> Close / Exit\n\n",
        );
        if self != Self::Aurora {
            out.push_str(&format!("Style '{}' Overrides:\n", self.name()));
            match self {
                Self::Cua => out.push_str(
                    "  <ctrl s> Save  |  <ctrl o> Open  |  <ctrl z> Undo  |  <ctrl a> Select All\n\
                     \x20 <ctrl x> Cut   |  <ctrl h> Replace  |  <ctrl w> Close Window\n\n",
                ),
                Self::Brief => out.push_str(
                    "  <alt w> Save  |  <alt m> Line Mark  |  <alt c> Col Mark  |  <alt b> Buf List\n\
                     \x20 <alt d> Del Line  |  <alt u> Undo  |  <alt s/f5> Find  |  <alt t/f6> Repl\n\
                     \x20 <alt r> Insert File  |  <alt j/g> Line  |  <ctrl -> Close  |  <alt f10> Exit\n\n",
                ),
                Self::WordStar => out.push_str(
                    "  <ctrl e/x/s/d> Up/Down/Left/Right  |  <ctrl a/f> Prev/Next Word  |  <ctrl r/c> PgUp/PgDn\n\
                     \x20 <ctrl y> Del Line  |  <ctrl g> Del  |  <ctrl h> BkSp  |  <ctrl v> Ins  |  <f3> Open\n\n",
                ),
                Self::QEdit => out.push_str(
                    "  <f2> Save  |  <ctrl y> Del Line  |  <alt k> Col Mark  |  <alt 0> List\n\
                     \x20 <alt u> Undo  |  <ctrl n> Split Line\n\n",
                ),
                Self::MultiEdit => out.push_str(
                    "  <f2> Save  |  <f3> Open  |  <f6> Next Win  |  <ctrl f6> Win List  |  <alt f6> Max\n\
                     \x20 <f7> Find  |  <shift f7> Replace  |  <ctrl y> Del Line  |  <alt bksp> Undo\n\
                     \x20 <ctrl home/end> File Top/Bot  |  <ctrl pgup/pgdn> Page Top/Bot\n\n",
                ),
                Self::WordPerfect => out.push_str(
                    "  <f10> Save  |  <shift f10> Open  |  <f7> Close  |  <f5> Win List  |  <shift f3> Next Win\n\
                     \x20 <f2> Find  |  <alt f2> Replace  |  <alt f4> Mark Char  |  <ctrl f4> Cut\n\n",
                ),
                Self::Aurora => {}
            }
        }
        out.push_str("Custom Assigned Key Macros:\n");
        if custom_macros.is_empty() {
            out.push_str("  (None — use Macro -> Assign to Key..)\n");
        } else {
            for (k, n) in custom_macros {
                out.push_str(&format!("  {k:<18} -> {n} key(s)\n"));
            }
        }
        out
    }
}

// ===========================================================================
// 2. Group A: Text, Block & Buffer Processing Macros (18 macros)
// ===========================================================================

fn target_row_range(buf: &Buffer, mark: Option<&Mark>) -> (usize, usize) {
    if let Some(m) = mark
        && m.buf_id == buf.id
    {
        return (m.top().max(1), m.bottom().min(buf.line_count()).max(1));
    }
    (1, buf.line_count().max(1))
}

/// `Capital`: Capitalizes the first letter of every word in the marked block or full buffer.
pub fn capital_buffer(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    let (r1, r2) = target_row_range(buf, mark);
    let mut changed = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2 {
        let old = buf.get_text(row, 1, None);
        let mut out = String::with_capacity(old.len());
        let mut new_word = true;
        for ch in old.chars() {
            if ch.is_alphabetic() {
                if new_word {
                    for uc in ch.to_uppercase() {
                        out.push(uc);
                    }
                    new_word = false;
                } else {
                    for lc in ch.to_lowercase() {
                        out.push(lc);
                    }
                }
            } else {
                out.push(ch);
                new_word = !ch.is_alphanumeric() && ch != '\'';
            }
        }
        if out != old {
            let len = old.chars().count();
            buf.delete_chars(row, 1, len);
            buf.insert_text(row, 1, &out);
            changed += 1;
        }
    }
    buf.undo.end_group();
    changed
}

/// `Compress`: Folds all lines that do NOT match `pattern`, displaying only matching lines!
pub fn compress_buffer(buf: &mut Buffer, pattern: &str, opts: SearchOptions) -> usize {
    let n = buf.line_count();
    if n == 0 || pattern.is_empty() {
        return 0;
    }
    let mut matches = vec![false; n];
    let mut match_count = 0usize;
    for (idx, line) in buf.lines.iter().enumerate() {
        if let Ok(Some(_)) = search_str(&line.text, pattern, 0, 0, None, opts) {
            matches[idx] = true;
            match_count += 1;
        }
    }
    // Fold every contiguous run of non-matching lines (length >= 2, or fold into preceding match)
    buf.undo.begin_group();
    let mut i = 0usize;
    while i < n {
        if !matches[i] {
            let start = i;
            while i < n && !matches[i] {
                i += 1;
            }
            let end = i; // exclusive
            if end - start >= 2 {
                buf.create_fold(start + 1, end, true);
            }
        } else {
            i += 1;
        }
    }
    buf.undo.end_group();
    match_count
}

/// `Countchr`: Returns `(chars, non_blank_chars, lines, bytes)` for marked block or full buffer.
pub fn count_chars(buf: &Buffer, mark: Option<&Mark>) -> (usize, usize, usize, usize) {
    let lines: Vec<String> = if let Some(m) = mark.filter(|m| m.buf_id == buf.id) {
        buf.extract_mark_lines(m)
    } else {
        buf.lines.iter().map(|l| l.text.clone()).collect()
    };
    let line_count = lines.len();
    let mut chars = 0usize;
    let mut non_blank = 0usize;
    let mut bytes = 0usize;
    for l in &lines {
        chars += l.chars().count();
        non_blank += l.chars().filter(|c| !c.is_whitespace()).count();
        bytes += l.len();
    }
    (chars, non_blank, line_count, bytes)
}

/// `Countwrd`: Returns `(words, lines)` for marked block or full buffer.
pub fn count_words(buf: &Buffer, mark: Option<&Mark>) -> (usize, usize) {
    let lines: Vec<String> = if let Some(m) = mark.filter(|m| m.buf_id == buf.id) {
        buf.extract_mark_lines(m)
    } else {
        buf.lines.iter().map(|l| l.text.clone()).collect()
    };
    let words: usize = lines.iter().map(|l| l.split_whitespace().count()).sum();
    (words, lines.len())
}

/// `Countlin`: Recursively counts lines across all text files in `root`.
pub fn count_lines_recursive(root: &Path, max_files: usize) -> (usize, usize, String) {
    let mut rows = Vec::new();
    let mut total_lines = 0usize;
    collect_line_counts(root, root, max_files, &mut rows, &mut total_lines);
    let mut report = format!("=== Line Count Report ({}) ===\n\n", root.display());
    for (rel, n) in &rows {
        report.push_str(&format!("{n:>8}  {rel}\n"));
    }
    report.push_str(&format!(
        "\nTotal: {} file(s), {} line(s)\n",
        rows.len(),
        total_lines
    ));
    (rows.len(), total_lines, report)
}

fn collect_line_counts(
    root: &Path,
    dir: &Path,
    max_files: usize,
    out: &mut Vec<(String, usize)>,
    total: &mut usize,
) {
    if out.len() >= max_files {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if out.len() >= max_files {
            break;
        }
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !matches!(name, ".git" | "target" | "node_modules" | ".hg" | ".svn") {
                collect_line_counts(root, &p, max_files, out, total);
            }
        } else if p.is_file()
            && let Ok(meta) = fs::metadata(&p)
            && meta.len() <= 2 * 1024 * 1024
            && let Ok(bytes) = fs::read(&p)
            && !bytes.iter().take(2048).any(|&b| b == 0)
        {
            let lc = String::from_utf8_lossy(&bytes).lines().count();
            let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
            *total += lc;
            out.push((rel, lc));
        }
    }
}

/// `Delblank`: Deletes all blank/whitespace-only lines in marked block or full buffer.
pub fn delete_blank_lines(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    let (r1, r2) = target_row_range(buf, mark);
    let mut removed = 0usize;
    buf.undo.begin_group();
    for row in (r1..=r2).rev() {
        if buf.line_count() <= 1 {
            break;
        }
        if buf.line(row).is_some_and(|l| l.text.trim().is_empty()) {
            buf.delete_line(row);
            removed += 1;
        }
    }
    buf.undo.end_group();
    removed
}

/// `Deldup`: Deletes duplicate lines in marked block or full buffer (keeps first occurrence).
pub fn delete_duplicate_lines(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    let (r1, r2) = target_row_range(buf, mark);
    let mut seen = HashSet::new();
    let mut to_del = Vec::new();
    for row in r1..=r2 {
        if let Some(l) = buf.line(row)
            && !seen.insert(l.text.clone())
        {
            to_del.push(row);
        }
    }
    let removed = to_del.len();
    buf.undo.begin_group();
    for row in to_del.into_iter().rev() {
        if buf.line_count() > 1 {
            buf.delete_line(row);
        }
    }
    buf.undo.end_group();
    removed
}

/// `Drawbox`: Draws a CP437 box around a column or line mark.
pub fn draw_box_around_mark(buf: &mut Buffer, mark: &Mark, style: LineDrawStyle) -> bool {
    if mark.buf_id != buf.id {
        return false;
    }
    let top = mark.top().max(1);
    let bot = mark.bottom().max(top);
    let (left, right) = if mark.kind == MarkType::Column || mark.kind == MarkType::Char {
        (mark.left().max(1), mark.right().max(mark.left() + 1))
    } else {
        let max_len = (top..=bot)
            .filter_map(|r| buf.line(r).map(|l| l.char_len()))
            .max()
            .unwrap_or(10)
            .max(4);
        (1, max_len + 2)
    };
    let (tl, tr, bl, br, hz, vt) = match style {
        LineDrawStyle::Double => ('╔', '╗', '╚', '╝', '═', '║'),
        LineDrawStyle::DoubleHorz => ('╒', '╕', '╘', '╛', '═', '│'),
        LineDrawStyle::DoubleVert => ('╓', '╖', '╙', '╜', '─', '║'),
        _ => ('┌', '┐', '└', '┘', '─', '│'),
    };
    buf.undo.begin_group();
    while buf.line_count() < bot {
        buf.add_line("");
    }
    let inner_w = right.saturating_sub(left + 1);
    let top_bar = format!("{tl}{}{tr}", hz.to_string().repeat(inner_w));
    let bot_bar = format!("{bl}{}{br}", hz.to_string().repeat(inner_w));
    buf.overlay_text(top, left, &top_bar);
    if bot > top {
        buf.overlay_text(bot, left, &bot_bar);
        for r in (top + 1)..bot {
            buf.overlay_text(r, left, &vt.to_string());
            buf.overlay_text(r, right, &vt.to_string());
        }
    }
    buf.undo.end_group();
    true
}

/// `Fillnum`: Fills marked block (or current line) with numeric sequence (`start`, `step`, `zero_pad_width`).
pub fn fill_numbers(
    buf: &mut Buffer,
    mark: Option<&Mark>,
    pos: Position,
    start: i64,
    step: i64,
    pad_width: usize,
) -> usize {
    let (r1, r2, col, overlay) = if let Some(m) = mark.filter(|m| m.buf_id == buf.id) {
        (
            m.top().max(1),
            m.bottom().min(buf.line_count()).max(1),
            if m.kind == MarkType::Column { m.left().max(1) } else { 1 },
            m.kind == MarkType::Column,
        )
    } else {
        (pos.row, pos.row, pos.col, false)
    };
    let mut val = start;
    let mut count = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2 {
        let s = if pad_width > 0 {
            format!("{val:0>pad_width$}")
        } else {
            val.to_string()
        };
        if overlay {
            buf.overlay_text(row, col, &s);
        } else {
            buf.insert_text(row, col, &s);
        }
        val += step;
        count += 1;
    }
    buf.undo.end_group();
    count
}

/// `Longline`: Returns `(1-based row, char_len)` of the longest line in `buf`.
pub fn find_longest_line(buf: &Buffer) -> (usize, usize) {
    let mut best_row = 1usize;
    let mut best_len = 0usize;
    for (idx, l) in buf.lines.iter().enumerate() {
        let len = l.char_len();
        if len > best_len {
            best_len = len;
            best_row = idx + 1;
        }
    }
    (best_row, best_len)
}

/// `Paragrph`: Returns the 1-based row of the next paragraph start after `cur_row`.
pub fn find_next_paragraph(buf: &Buffer, cur_row: usize) -> usize {
    let n = buf.line_count().max(1);
    let mut r = cur_row.clamp(1, n);
    // Skip current non-blank lines
    while r <= n && buf.line(r).is_some_and(|l| !l.text.trim().is_empty()) {
        r += 1;
    }
    // Skip blank separator lines
    while r <= n && buf.line(r).is_some_and(|l| l.text.trim().is_empty()) {
        r += 1;
    }
    if r <= n {
        r
    } else {
        1
    }
}

/// Returns the 1-based row of the previous paragraph start before `cur_row`.
pub fn find_prev_paragraph(buf: &Buffer, cur_row: usize) -> usize {
    let n = buf.line_count().max(1);
    let mut r = cur_row.clamp(1, n).saturating_sub(1).max(1);
    // Skip blank lines above
    while r > 1 && buf.line(r).is_some_and(|l| l.text.trim().is_empty()) {
        r -= 1;
    }
    // Walk to start of that paragraph
    while r > 1 && buf.line(r - 1).is_some_and(|l| !l.text.trim().is_empty()) {
        r -= 1;
    }
    r
}

/// `Ruler`: Inserts a classic 80-col ruler line above `row_1`.
pub fn insert_ruler_line(buf: &mut Buffer, row_1: usize, width: usize) {
    let mut s = String::with_capacity(width);
    for col in 1..=width.max(40) {
        if col.is_multiple_of(10) {
            s.push(char::from_digit(((col / 10) % 10) as u32, 10).unwrap_or('0'));
        } else if col.is_multiple_of(5) {
            s.push('+');
        } else {
            s.push('-');
        }
    }
    buf.insert_line_above(row_1, s);
}

/// `Sieve`: Classic Sieve of Eratosthenes benchmark (exact `MACRO/SIEVE.AML` limit = 8191).
pub fn run_sieve_benchmark() -> (usize, u128) {
    let t0 = Instant::now();
    const SIZE: usize = 8191;
    let mut flags = [true; SIZE + 1];
    let mut count = 0usize;
    for i in 0..=SIZE {
        if flags[i] {
            let prime = i + i + 3;
            let mut k = i + prime;
            while k <= SIZE {
                flags[k] = false;
                k += prime;
            }
            count += 1;
        }
    }
    (count, t0.elapsed().as_micros())
}

/// `Sortstr`: Sorts space-separated words (if multiple words) or characters (if single token).
pub fn sort_string_text(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.contains(char::is_whitespace) {
        let mut words: Vec<&str> = trimmed.split_whitespace().collect();
        words.sort_by_key(|w| w.to_ascii_lowercase());
        words.join(" ")
    } else {
        let mut chars: Vec<char> = trimmed.chars().collect();
        chars.sort_by_key(|c| c.to_ascii_lowercase());
        chars.into_iter().collect()
    }
}

/// `Sumblock`: Extracts all numbers in marked block or buffer and returns `(count, sum, avg, min, max)`.
pub fn sum_block_numbers(buf: &Buffer, mark: Option<&Mark>) -> (usize, f64, f64, f64, f64) {
    let lines: Vec<String> = if let Some(m) = mark.filter(|m| m.buf_id == buf.id) {
        buf.extract_mark_lines(m)
    } else {
        buf.lines.iter().map(|l| l.text.clone()).collect()
    };
    let mut nums = Vec::new();
    for line in &lines {
        let mut cur = String::new();
        for ch in line.chars() {
            if ch.is_ascii_digit()
                || (ch == '-' && cur.is_empty())
                || (ch == '.' && !cur.contains('.'))
            {
                cur.push(ch);
            } else {
                if let Ok(v) = cur.parse::<f64>() {
                    nums.push(v);
                }
                cur.clear();
            }
        }
        if let Ok(v) = cur.parse::<f64>() {
            nums.push(v);
        }
    }
    if nums.is_empty() {
        return (0, 0.0, 0.0, 0.0, 0.0);
    }
    let sum: f64 = nums.iter().sum();
    let min = nums.iter().copied().fold(f64::INFINITY, f64::min);
    let max = nums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let avg = sum / (nums.len() as f64);
    (nums.len(), sum, avg, min, max)
}

/// `Tabs` / `Tabs e`: Detabs (`entab=false`) or entabs (`entab=true`) marked block or full buffer.
pub fn tabs_transform(buf: &mut Buffer, mark: Option<&Mark>, tab_width: usize, entab: bool) -> usize {
    let (r1, r2) = target_row_range(buf, mark);
    let tw = tab_width.max(1);
    let mut modified = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2 {
        let old = buf.get_text(row, 1, None);
        let next = if entab {
            entab_string(&old, tw)
        } else {
            detab_string(&old, tw)
        };
        if next != old {
            let len = old.chars().count();
            buf.delete_chars(row, 1, len);
            buf.insert_text(row, 1, &next);
            modified += 1;
        }
    }
    buf.undo.end_group();
    modified
}

/// `Trimline`: Removes trailing spaces and tabs across marked block or full buffer.
pub fn trim_trailing_lines(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    let (r1, r2) = target_row_range(buf, mark);
    let mut trimmed_count = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2 {
        let old = buf.get_text(row, 1, None);
        let trimmed = old.trim_end_matches([' ', '\t']);
        if trimmed.len() < old.len() {
            let start_col = trimmed.chars().count() + 1;
            let del_len = old.chars().count() - trimmed.chars().count();
            buf.delete_chars(row, start_col, del_len);
            trimmed_count += 1;
        }
    }
    buf.undo.end_group();
    trimmed_count
}

// ===========================================================================
// 3. Group B: Multi-File Macros (`Globrepl`, `Where`, `Sweep`, `Bookauto`, `Template`)
// ===========================================================================

/// `Globrepl`: Recursive multi-file search-and-replace under `root`.
/// Returns `(files_modified, total_replacements, report)`.
pub fn global_replace_directory(
    root: &Path,
    pattern: &str,
    replacement: &str,
    opts: SearchOptions,
) -> (usize, usize, String) {
    let mut report = format!("=== Global Replace: '{pattern}' -> '{replacement}' ===\n\n");
    let mut files_changed = 0usize;
    let mut total_hits = 0usize;
    globrepl_rec(
        root,
        root,
        pattern,
        replacement,
        opts,
        &mut files_changed,
        &mut total_hits,
        &mut report,
    );
    report.push_str(&format!(
        "\nSummary: {total_hits} replacement(s) across {files_changed} file(s).\n"
    ));
    (files_changed, total_hits, report)
}

#[allow(clippy::too_many_arguments)]
fn globrepl_rec(
    root: &Path,
    dir: &Path,
    pattern: &str,
    replacement: &str,
    opts: SearchOptions,
    files_changed: &mut usize,
    total_hits: &mut usize,
    report: &mut String,
) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !matches!(name, ".git" | "target" | "node_modules" | ".hg" | ".svn") {
                globrepl_rec(root, &p, pattern, replacement, opts, files_changed, total_hits, report);
            }
        } else if p.is_file()
            && let Ok(meta) = fs::metadata(&p)
            && meta.len() <= 2 * 1024 * 1024
            && let Ok(bytes) = fs::read(&p)
            && !bytes.iter().take(2048).any(|&b| b == 0)
            && let Ok(text) = String::from_utf8(bytes)
        {
            let mut new_lines = Vec::new();
            let mut file_hits = 0usize;
            for line in text.split('\n') {
                let cr = line.ends_with('\r');
                let clean = line.trim_end_matches('\r');
                let mut rebuilt = String::new();
                let mut cursor = 0usize;
                let chars: Vec<char> = clean.chars().collect();
                while cursor <= chars.len() {
                    if let Ok(Some(m)) = search_str(clean, pattern, cursor, 0, None, opts) {
                        rebuilt.extend(&chars[cursor..m.start_char]);
                        rebuilt.push_str(replacement);
                        file_hits += 1;
                        let next_c = m.end_char.max(m.start_char + 1);
                        cursor = next_c;
                        if m.end_char == m.start_char && cursor >= chars.len() {
                            break;
                        }
                    } else {
                        rebuilt.extend(&chars[cursor..]);
                        break;
                    }
                }
                if cr {
                    rebuilt.push('\r');
                }
                new_lines.push(rebuilt);
            }
            if file_hits > 0 {
                let updated = new_lines.join("\n");
                if fs::write(&p, updated).is_ok() {
                    *files_changed += 1;
                    *total_hits += file_hits;
                    let rel = p.strip_prefix(root).unwrap_or(&p);
                    report.push_str(&format!("{file_hits:>5} hit(s)  {}\n", rel.display()));
                }
            }
        }
    }
}

/// `Where`: Recursively finds files matching a glob mask (e.g. `*.rs`, `*main*`) under `root`.
pub fn where_is_files(root: &Path, mask: &str, max_hits: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let pat = mask.trim().to_ascii_lowercase();
    where_rec(root, &pat, max_hits.max(1), &mut out);
    out
}

fn where_rec(dir: &Path, mask_low: &str, max_hits: usize, out: &mut Vec<PathBuf>) {
    if out.len() >= max_hits {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= max_hits {
            break;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if wildcard_match(mask_low, &name) {
            out.push(p.clone());
        }
        if p.is_dir() && !matches!(name.as_str(), ".git" | "target" | "node_modules") {
            where_rec(&p, mask_low, max_hits, out);
        }
    }
}

fn wildcard_match(pat: &str, text: &str) -> bool {
    if pat.is_empty() || pat == "*" || pat == "*.*" {
        return true;
    }
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut m) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            m = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            m += 1;
            ti = m;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// `Sweep`: Runs `cmd` in `root` and every immediate subdirectory, returning consolidated output.
pub fn sweep_subdirs(root: &Path, cmd: &str) -> String {
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(rd) = fs::read_dir(root) {
        let mut subs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !matches!(
                        p.file_name().and_then(|n| n.to_str()).unwrap_or(""),
                        ".git" | "target" | "node_modules"
                    )
            })
            .collect();
        subs.sort();
        dirs.extend(subs);
    }
    let mut report = format!("=== Sweep `{cmd}` ({} directories) ===\n\n", dirs.len());
    for d in dirs {
        report.push_str(&format!("--- {} ---\n", d.display()));
        let res = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", cmd])
                .current_dir(&d)
                .output()
        } else {
            std::process::Command::new("sh")
                .args(["-c", cmd])
                .current_dir(&d)
                .output()
        };
        match res {
            Ok(o) => {
                report.push_str(&String::from_utf8_lossy(&o.stdout));
                if !o.stderr.is_empty() {
                    report.push_str(&String::from_utf8_lossy(&o.stderr));
                }
                if !report.ends_with('\n') {
                    report.push('\n');
                }
            }
            Err(e) => report.push_str(&format!("Error: {e}\n")),
        }
    }
    report
}

/// `Bookauto`: Persists bookmarks to/from `bookmarks.dat`.
pub fn save_bookmarks_file(path: &Path, items: &[(String, String, usize, usize)]) -> std::io::Result<()> {
    let mut out = String::from("# Aurora-RS Bookmarks\n");
    for (name, file, row, col) in items {
        out.push_str(&format!("{name}\t{file}\t{row}\t{col}\n"));
    }
    fs::write(path, out)
}

pub fn load_bookmarks_file(path: &Path) -> Vec<(String, String, usize, usize)> {
    let Ok(txt) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in txt.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = t.split('\t').collect();
        if parts.len() >= 4
            && let (Ok(r), Ok(c)) = (parts[2].parse::<usize>(), parts[3].parse::<usize>())
        {
            out.push((parts[0].to_string(), parts[1].to_string(), r.max(1), c.max(1)));
        }
    }
    out
}

/// `Template`: Expands a code keyword at cursor into a multi-line indented block.
pub fn expand_code_template(word: &str, indent: &str) -> Option<Vec<String>> {
    match word.to_ascii_lowercase().as_str() {
        "if" => Some(vec![
            format!("{indent}if () {{"),
            format!("{indent}    "),
            format!("{indent}}}"),
        ]),
        "for" => Some(vec![
            format!("{indent}for () {{"),
            format!("{indent}    "),
            format!("{indent}}}"),
        ]),
        "while" => Some(vec![
            format!("{indent}while () {{"),
            format!("{indent}    "),
            format!("{indent}}}"),
        ]),
        "fn" | "function" => Some(vec![
            format!("{indent}fn name() {{"),
            format!("{indent}    "),
            format!("{indent}}}"),
        ]),
        "match" => Some(vec![
            format!("{indent}match expr {{"),
            format!("{indent}    _ => {{}}"),
            format!("{indent}}}"),
        ]),
        "struct" => Some(vec![
            format!("{indent}struct Name {{"),
            format!("{indent}    "),
            format!("{indent}}}"),
        ]),
        _ => None,
    }
}

// ===========================================================================
// 4. Date / Time Utilities (`Longdate`, `Calendar`, `Calen4`, `Clock`, `Winclock`)
// ===========================================================================

pub fn current_utc_parts() -> (i32, u32, u32, u32, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hh = (sod / 3600) as u32;
    let mm = ((sod % 3600) / 60) as u32;
    let ss = (sod % 60) as u32;
    let (y, m, d) = civil_from_days(days);
    let dow = ((days + 4).rem_euclid(7)) as u32; // 0 = Sun .. 6 = Sat
    (y as i32, m, d, hh, mm, ss, dow)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if leap { 29 } else { 28 },
        _ => 30,
    }
}

const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];
const DAY_NAMES: [&str; 7] = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
];

/// `Longdate`: Returns e.g. `"Thursday, December 24, 2026  20:32:00"` (English default).
pub fn format_long_date() -> String {
    format_long_date_i18n(4, "$D, $M $d, $y")
}

/// 11-language international `Longdate` matching `D:\a\CONFIG.AML` (`Language = 1..11` + `LDateOpt`).
/// 1=Norsk, 2=Dansk, 3=Deutsch, 4=English, 5=Español, 6=Français, 7=Italiano, 8=Nederlands, 9=Português, 10=Suomi, 11=Svenska.
pub fn format_long_date_i18n(language: u8, ldate_opt: &str) -> String {
    let (y, m, d, hh, mm, ss, dow) = current_utc_parts();
    let (days, months) = i18n_calendar_names(language);
    let dname = days[(dow as usize) % 7];
    let mname = months[(m.saturating_sub(1) as usize) % 12];
    let tpl = if ldate_opt.trim().is_empty() {
        "$D $d $M $y"
    } else {
        ldate_opt
    };
    let date_part = tpl
        .replace("$D", dname)
        .replace("$d", &d.to_string())
        .replace("$M", mname)
        .replace("$y", &format!("{y:04}"));
    format!("{date_part}  {hh:02}:{mm:02}:{ss:02}")
}

fn i18n_calendar_names(language: u8) -> ([&'static str; 7], [&'static str; 12]) {
    match language {
        1 => (
            ["Søndag", "Mandag", "Tirsdag", "Onsdag", "Torsdag", "Fredag", "Lørdag"],
            ["Januar", "Februar", "Mars", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Desember"],
        ),
        2 => (
            ["Søndag", "Mandag", "Tirsdag", "Onsdag", "Torsdag", "Fredag", "Lørdag"],
            ["Januar", "Februar", "Marts", "April", "Maj", "Juni", "Juli", "August", "September", "Oktober", "November", "December"],
        ),
        3 => (
            ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"],
            ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
        ),
        5 => (
            ["Domingo", "Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado"],
            ["Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto", "Septiembre", "Octubre", "Noviembre", "Diciembre"],
        ),
        6 => (
            ["Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi"],
            ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"],
        ),
        7 => (
            ["Domenica", "Lunedì", "Martedì", "Mercoledì", "Giovedì", "Venerdì", "Sabato"],
            ["Gennaio", "Febbraio", "Marzo", "Aprile", "Maggio", "Giugno", "Luglio", "Agosto", "Settembre", "Ottobre", "Novembre", "Dicembre"],
        ),
        8 => (
            ["Zondag", "Maandag", "Dinsdag", "Woensdag", "Donderdag", "Vrijdag", "Zaterdag"],
            ["Januari", "Februari", "Maart", "April", "Mei", "Juni", "Juli", "Augustus", "September", "Oktober", "November", "December"],
        ),
        9 => (
            ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"],
            ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"],
        ),
        10 => (
            ["Sunnuntai", "Maanantai", "Tiistai", "Keskiviikko", "Torstai", "Perjantai", "Lauantai"],
            ["Tammikuu", "Helmikuu", "Maaliskuu", "Huhtikuu", "Toukokuu", "Kesäkuu", "Heinäkuu", "Elokuu", "Syyskuu", "Lokakuu", "Marraskuu", "Joulukuu"],
        ),
        11 => (
            ["Söndag", "Måndag", "Tisdag", "Onsdag", "Torsdag", "Fredag", "Lördag"],
            ["Januari", "Februari", "Mars", "April", "Maj", "Juni", "Juli", "Augusti", "September", "Oktober", "November", "December"],
        ),
        _ => (DAY_NAMES, MONTH_NAMES),
    }
}

pub fn current_hhmm() -> String {
    let (_, _, _, hh, mm, _, _) = current_utc_parts();
    format!("{hh:02}:{mm:02}")
}

// ===========================================================================
// 5. Expression Evaluator for `Calcpad` (`+ - * / % ^ () 0x 0b`)
// ===========================================================================

pub fn eval_calc_expr(input: &str) -> std::result::Result<f64, String> {
    let tokens = tokenize_calc(input)?;
    if tokens.is_empty() {
        return Err("Empty expression".into());
    }
    let mut pos = 0usize;
    let val = parse_calc_add(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return Err("Unexpected trailing token".into());
    }
    Ok(val)
}

#[derive(Debug, Clone)]
enum CalcTok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize_calc(s: &str) -> std::result::Result<Vec<CalcTok>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            out.push(CalcTok::LParen);
            i += 1;
        } else if c == ')' {
            out.push(CalcTok::RParen);
            i += 1;
        } else if matches!(c, '+' | '-' | '*' | '/' | '%' | '^') {
            out.push(CalcTok::Op(c));
            i += 1;
        } else if c == '0' && i + 1 < chars.len() && matches!(chars[i + 1], 'x' | 'X') {
            i += 2;
            let start = i;
            while i < chars.len() && chars[i].is_ascii_hexdigit() {
                i += 1;
            }
            let hex: String = chars[start..i].iter().collect();
            let v = i64::from_str_radix(&hex, 16).map_err(|_| format!("Bad hex 0x{hex}"))?;
            out.push(CalcTok::Num(v as f64));
        } else if c == '0' && i + 1 < chars.len() && matches!(chars[i + 1], 'b' | 'B') {
            i += 2;
            let start = i;
            while i < chars.len() && matches!(chars[i], '0' | '1') {
                i += 1;
            }
            let bin: String = chars[start..i].iter().collect();
            let v = i64::from_str_radix(&bin, 2).map_err(|_| format!("Bad binary 0b{bin}"))?;
            out.push(CalcTok::Num(v as f64));
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            let v = num.parse::<f64>().map_err(|_| format!("Bad number '{num}'"))?;
            out.push(CalcTok::Num(v));
        } else {
            return Err(format!("Invalid character '{c}'"));
        }
    }
    Ok(out)
}

fn parse_calc_add(toks: &[CalcTok], pos: &mut usize) -> std::result::Result<f64, String> {
    let mut left = parse_calc_mul(toks, pos)?;
    while let Some(CalcTok::Op(op @ ('+' | '-'))) = toks.get(*pos) {
        let op = *op;
        *pos += 1;
        let right = parse_calc_mul(toks, pos)?;
        left = if op == '+' { left + right } else { left - right };
    }
    Ok(left)
}

fn parse_calc_mul(toks: &[CalcTok], pos: &mut usize) -> std::result::Result<f64, String> {
    let mut left = parse_calc_pow(toks, pos)?;
    while let Some(CalcTok::Op(op @ ('*' | '/' | '%'))) = toks.get(*pos) {
        let op = *op;
        *pos += 1;
        let right = parse_calc_pow(toks, pos)?;
        left = match op {
            '*' => left * right,
            '/' => {
                if right == 0.0 {
                    return Err("Division by zero".into());
                }
                left / right
            }
            _ => {
                if right == 0.0 {
                    return Err("Modulo by zero".into());
                }
                left % right
            }
        };
    }
    Ok(left)
}

fn parse_calc_pow(toks: &[CalcTok], pos: &mut usize) -> std::result::Result<f64, String> {
    let base = parse_calc_unary(toks, pos)?;
    if let Some(CalcTok::Op('^')) = toks.get(*pos) {
        *pos += 1;
        let exp = parse_calc_pow(toks, pos)?;
        return Ok(base.powf(exp));
    }
    Ok(base)
}

fn parse_calc_unary(toks: &[CalcTok], pos: &mut usize) -> std::result::Result<f64, String> {
    match toks.get(*pos) {
        Some(CalcTok::Op('-')) => {
            *pos += 1;
            Ok(-parse_calc_unary(toks, pos)?)
        }
        Some(CalcTok::Op('+')) => {
            *pos += 1;
            parse_calc_unary(toks, pos)
        }
        Some(CalcTok::LParen) => {
            *pos += 1;
            let v = parse_calc_add(toks, pos)?;
            if !matches!(toks.get(*pos), Some(CalcTok::RParen)) {
                return Err("Missing ')'".into());
            }
            *pos += 1;
            Ok(v)
        }
        Some(CalcTok::Num(n)) => {
            *pos += 1;
            Ok(*n)
        }
        _ => Err("Expected number or '('".into()),
    }
}

// ===========================================================================
// 6. Group C: Interactive Visual VGA Tools (`Calcpad`, `Calendar`, `Calen4`,
//    `Clock`, `Clrchart`, `Stopwtch`, `Keycodes`, `Scrsaver`, `ZapEm`)
// ===========================================================================

#[derive(Debug, Clone)]
pub enum InteractiveTool {
    CalcPad(CalcPadState),
    Calendar(CalendarState),
    BigClock,
    ColorChart(ColorChartState),
    Stopwatch(StopwatchState),
    KeyCodes(KeyCodesState),
    ScreenSaver { tick: usize },
    ZapEm(ZapEmState),
    ClipView(ClipViewState),
}

/// Interactive Aurora/32 `CLIPVIEW.AML` Clipboard Viewer state.
#[derive(Debug, Clone)]
pub struct ClipViewState {
    pub clip_name: String,
    pub is_os: bool,
    pub kind_label: String,
    pub lines: Vec<String>,
    pub scroll_row: usize,
    pub scroll_col: usize,
    pub cursor_row: usize,
}

/// Return signal when handling a key inside an `InteractiveTool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolOutcome {
    KeepOpen,
    Close,
    InsertText(String),
    ClipViewClear { name: String, is_os: bool },
    ClipViewPaste { name: String, is_os: bool, overlay: bool },
    ClipViewSwitch,
    ClipViewEdit { name: String, is_os: bool },
}

#[derive(Debug, Clone, Default)]
pub struct CalcPadState {
    pub input: String,
    pub last_result: Option<f64>,
    pub last_error: Option<String>,
    pub history: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CalendarState {
    pub year: i32,
    pub month: u32,
    pub four_month: bool,
}

impl CalendarState {
    pub fn today(four_month: bool) -> Self {
        let (y, m, _, _, _, _, _) = current_utc_parts();
        Self { year: y, month: m, four_month }
    }
}

#[derive(Debug, Clone)]
pub struct ColorChartState {
    pub fg: u8,
    pub bg: u8,
}

impl Default for ColorChartState {
    fn default() -> Self {
        Self { fg: 14, bg: 1 }
    }
}

#[derive(Debug, Clone)]
pub struct StopwatchState {
    pub running: bool,
    pub started: Option<Instant>,
    pub accumulated: Duration,
    pub laps: Vec<String>,
}

impl StopwatchState {
    pub fn new() -> Self {
        Self {
            running: true,
            started: Some(Instant::now()),
            accumulated: Duration::ZERO,
            laps: Vec::new(),
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.accumulated + self.started.map(|s| s.elapsed()).unwrap_or(Duration::ZERO)
    }

    pub fn format_elapsed(&self) -> String {
        let ms = self.elapsed().as_millis();
        let mins = (ms / 60_000) % 60;
        let secs = (ms / 1_000) % 60;
        let cs = (ms / 10) % 100;
        format!("{mins:02}:{secs:02}.{cs:02}")
    }
}

#[derive(Debug, Clone, Default)]
pub struct KeyCodesState {
    pub recent: Vec<String>,
    pub esc_count: u8,
}

#[derive(Debug, Clone)]
pub struct ZapEmState {
    pub ship_x: i32,
    pub bullets: Vec<(i32, i32)>,
    pub enemies: Vec<(i32, i32)>,
    pub score: u32,
    pub lives: u8,
    pub tick: u32,
    pub game_over: bool,
}

impl ZapEmState {
    pub fn new() -> Self {
        let mut enemies = Vec::new();
        for row in 0..3 {
            for col in 0..8 {
                enemies.push((6 + col * 5, 2 + row * 2));
            }
        }
        Self {
            ship_x: 24,
            bullets: Vec::new(),
            enemies,
            score: 0,
            lives: 3,
            tick: 0,
            game_over: false,
        }
    }

    pub fn step(&mut self) {
        if self.game_over {
            return;
        }
        self.tick += 1;
        // Move bullets up
        for b in &mut self.bullets {
            b.1 -= 1;
        }
        self.bullets.retain(|b| b.1 >= 1);

        // Hit detection
        let mut hit_bullets = Vec::new();
        let mut hit_enemies = Vec::new();
        for (bi, &(bx, by)) in self.bullets.iter().enumerate() {
            for (ei, &(ex, ey)) in self.enemies.iter().enumerate() {
                if (bx - ex).abs() <= 1 && by == ey {
                    hit_bullets.push(bi);
                    hit_enemies.push(ei);
                    self.score += 100;
                }
            }
        }
        hit_bullets.sort_unstable();
        hit_bullets.dedup();
        for bi in hit_bullets.into_iter().rev() {
            self.bullets.remove(bi);
        }
        hit_enemies.sort_unstable();
        hit_enemies.dedup();
        for ei in hit_enemies.into_iter().rev() {
            self.enemies.remove(ei);
        }

        // Move enemies periodically
        if self.tick.is_multiple_of(3) {
            let dir = if (self.tick / 6).is_multiple_of(2) { 1 } else { -1 };
            for e in &mut self.enemies {
                e.0 = (e.0 + dir).clamp(2, 46);
                if self.tick.is_multiple_of(9) {
                    e.1 += 1;
                }
            }
        }
        if self.enemies.iter().any(|&(_, ey)| ey >= 14) {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.game_over = true;
            } else {
                self.enemies = Self::new().enemies;
            }
        }
        if self.enemies.is_empty() {
            self.enemies = Self::new().enemies;
        }
    }
}

impl InteractiveTool {
    pub fn handle_key(&mut self, key: &str, ch: Option<char>) -> ToolOutcome {
        match self {
            InteractiveTool::CalcPad(st) => match key {
                "<esc>" => ToolOutcome::Close,
                "<f2>" | "<ctrl enter>" => {
                    if let Some(v) = st.last_result {
                        let s = format_calc_num(v);
                        ToolOutcome::InsertText(s)
                    } else {
                        ToolOutcome::KeepOpen
                    }
                }
                "<enter>" => {
                    let expr = st.input.trim().to_string();
                    if !expr.is_empty() {
                        match eval_calc_expr(&expr) {
                            Ok(v) => {
                                let fs = format_calc_num(v);
                                st.history.push(format!("{expr} = {fs}"));
                                if st.history.len() > 6 {
                                    st.history.remove(0);
                                }
                                st.last_result = Some(v);
                                st.last_error = None;
                                st.input = fs;
                            }
                            Err(e) => {
                                st.last_error = Some(e);
                            }
                        }
                    }
                    ToolOutcome::KeepOpen
                }
                "<backspace>" => {
                    st.input.pop();
                    ToolOutcome::KeepOpen
                }
                "<del>" => {
                    st.input.clear();
                    st.last_error = None;
                    ToolOutcome::KeepOpen
                }
                _ => {
                    if let Some(c) = ch
                        && !c.is_control()
                    {
                        st.input.push(c);
                    }
                    ToolOutcome::KeepOpen
                }
            },
            InteractiveTool::Calendar(st) => match key {
                "<esc>" => ToolOutcome::Close,
                "<left>" => {
                    if st.month == 1 {
                        st.month = 12;
                        st.year -= 1;
                    } else {
                        st.month -= 1;
                    }
                    ToolOutcome::KeepOpen
                }
                "<right>" => {
                    if st.month == 12 {
                        st.month = 1;
                        st.year += 1;
                    } else {
                        st.month += 1;
                    }
                    ToolOutcome::KeepOpen
                }
                "<up>" => {
                    st.year -= 1;
                    ToolOutcome::KeepOpen
                }
                "<down>" => {
                    st.year += 1;
                    ToolOutcome::KeepOpen
                }
                "<home>" => {
                    *st = CalendarState::today(st.four_month);
                    ToolOutcome::KeepOpen
                }
                "<enter>" => {
                    let mname = MONTH_NAMES[(st.month.saturating_sub(1) as usize) % 12];
                    ToolOutcome::InsertText(format!("{mname} {:04}", st.year))
                }
                _ => ToolOutcome::KeepOpen,
            },
            InteractiveTool::BigClock => match key {
                "<esc>" | "<enter>" => ToolOutcome::Close,
                "<f2>" => ToolOutcome::InsertText(format_long_date()),
                _ => ToolOutcome::KeepOpen,
            },
            InteractiveTool::ColorChart(st) => match key {
                "<esc>" => ToolOutcome::Close,
                "<left>" => {
                    st.fg = (st.fg + 15) % 16;
                    ToolOutcome::KeepOpen
                }
                "<right>" => {
                    st.fg = (st.fg + 1) % 16;
                    ToolOutcome::KeepOpen
                }
                "<up>" => {
                    st.bg = (st.bg + 15) % 16;
                    ToolOutcome::KeepOpen
                }
                "<down>" => {
                    st.bg = (st.bg + 1) % 16;
                    ToolOutcome::KeepOpen
                }
                "<enter>" => {
                    let s = format!(
                        "color {} on {}",
                        VGA_COLOR_NAMES[st.fg as usize],
                        VGA_COLOR_NAMES[st.bg as usize]
                    );
                    ToolOutcome::InsertText(s)
                }
                _ => ToolOutcome::KeepOpen,
            },
            InteractiveTool::Stopwatch(st) => match (key, ch.map(|c| c.to_ascii_lowercase())) {
                ("<esc>", _) => ToolOutcome::Close,
                ("<enter>", _) => ToolOutcome::InsertText(st.format_elapsed()),
                (_, Some(' ')) => {
                    if st.running {
                        st.accumulated = st.elapsed();
                        st.started = None;
                        st.running = false;
                    } else {
                        st.started = Some(Instant::now());
                        st.running = true;
                    }
                    ToolOutcome::KeepOpen
                }
                (_, Some('l')) => {
                    let t = st.format_elapsed();
                    let n = st.laps.len() + 1;
                    st.laps.push(format!("Lap {n}: {t}"));
                    if st.laps.len() > 6 {
                        st.laps.remove(0);
                    }
                    ToolOutcome::KeepOpen
                }
                (_, Some('r')) => {
                    st.accumulated = Duration::ZERO;
                    st.started = if st.running { Some(Instant::now()) } else { None };
                    st.laps.clear();
                    ToolOutcome::KeepOpen
                }
                _ => ToolOutcome::KeepOpen,
            },
            InteractiveTool::KeyCodes(st) => {
                if key == "<esc>" {
                    st.esc_count += 1;
                    if st.esc_count >= 2 {
                        return ToolOutcome::Close;
                    }
                } else {
                    st.esc_count = 0;
                }
                let ch_desc = match ch {
                    Some(c) => format!("'{}' (U+{:04X})", c, c as u32),
                    None => "(special)".into(),
                };
                st.recent.push(format!("AML: {key:<18} Char: {ch_desc}"));
                if st.recent.len() > 10 {
                    st.recent.remove(0);
                }
                ToolOutcome::KeepOpen
            }
            InteractiveTool::ScreenSaver { .. } => ToolOutcome::Close,
            InteractiveTool::ZapEm(st) => match (key, ch) {
                ("<esc>", _) => ToolOutcome::Close,
                ("<left>", _) => {
                    st.ship_x = (st.ship_x - 2).max(2);
                    st.step();
                    ToolOutcome::KeepOpen
                }
                ("<right>", _) => {
                    st.ship_x = (st.ship_x + 2).min(46);
                    st.step();
                    ToolOutcome::KeepOpen
                }
                (_, Some(' ')) | ("<up>", _) => {
                    st.bullets.push((st.ship_x, 13));
                    st.step();
                    ToolOutcome::KeepOpen
                }
                (_, Some('r' | 'R')) if st.game_over => {
                    *st = ZapEmState::new();
                    ToolOutcome::KeepOpen
                }
                _ => {
                    st.step();
                    ToolOutcome::KeepOpen
                }
            },
            InteractiveTool::ClipView(st) => {
                let page_h = 12usize;
                let max_row = st.lines.len().saturating_sub(1);
                match key {
                    "<esc>" => ToolOutcome::Close,
                    "<ctrl c>" => ToolOutcome::ClipViewClear {
                        name: st.clip_name.clone(),
                        is_os: st.is_os,
                    },
                    "<ctrl p>" => ToolOutcome::ClipViewPaste {
                        name: st.clip_name.clone(),
                        is_os: st.is_os,
                        overlay: false,
                    },
                    "<ctrl o>" => ToolOutcome::ClipViewPaste {
                        name: st.clip_name.clone(),
                        is_os: st.is_os,
                        overlay: true,
                    },
                    "<ctrl v>" => ToolOutcome::ClipViewSwitch,
                    "<ctrl e>" => ToolOutcome::ClipViewEdit {
                        name: st.clip_name.clone(),
                        is_os: st.is_os,
                    },
                    "<up>" => {
                        st.cursor_row = st.cursor_row.saturating_sub(1);
                        if st.cursor_row < st.scroll_row {
                            st.scroll_row = st.cursor_row;
                        }
                        ToolOutcome::KeepOpen
                    }
                    "<down>" => {
                        st.cursor_row = (st.cursor_row + 1).min(max_row);
                        if st.cursor_row >= st.scroll_row + page_h {
                            st.scroll_row = st.cursor_row + 1 - page_h;
                        }
                        ToolOutcome::KeepOpen
                    }
                    "<pgup>" => {
                        st.cursor_row = st.cursor_row.saturating_sub(page_h);
                        st.scroll_row = st.scroll_row.saturating_sub(page_h);
                        ToolOutcome::KeepOpen
                    }
                    "<pgdn>" => {
                        st.cursor_row = (st.cursor_row + page_h).min(max_row);
                        if st.cursor_row >= st.scroll_row + page_h {
                            st.scroll_row = (st.cursor_row + 1).saturating_sub(page_h);
                        }
                        ToolOutcome::KeepOpen
                    }
                    "<left>" => {
                        st.scroll_col = st.scroll_col.saturating_sub(1);
                        ToolOutcome::KeepOpen
                    }
                    "<right>" => {
                        st.scroll_col = st.scroll_col.saturating_add(1);
                        ToolOutcome::KeepOpen
                    }
                    "<home>" => {
                        st.scroll_col = 0;
                        ToolOutcome::KeepOpen
                    }
                    "<end>" => {
                        let line_len = st
                            .lines
                            .get(st.cursor_row)
                            .map(|l| l.chars().count())
                            .unwrap_or(0);
                        st.scroll_col = line_len.saturating_sub(40);
                        ToolOutcome::KeepOpen
                    }
                    "<ctrl home>" => {
                        st.cursor_row = st.scroll_row.min(max_row);
                        ToolOutcome::KeepOpen
                    }
                    "<ctrl end>" => {
                        st.cursor_row = (st.scroll_row + page_h - 1).min(max_row);
                        ToolOutcome::KeepOpen
                    }
                    "<ctrl pgup>" => {
                        st.cursor_row = 0;
                        st.scroll_row = 0;
                        st.scroll_col = 0;
                        ToolOutcome::KeepOpen
                    }
                    "<ctrl pgdn>" => {
                        st.cursor_row = max_row;
                        st.scroll_row = st.lines.len().saturating_sub(page_h);
                        ToolOutcome::KeepOpen
                    }
                    _ => ToolOutcome::KeepOpen,
                }
            }
        }
    }

    pub fn render(&self, screen: &mut VirtualScreen, palette: &AuroraPalette) {
        match self {
            InteractiveTool::CalcPad(st) => render_calcpad(screen, st, palette),
            InteractiveTool::Calendar(st) => render_calendar(screen, st, palette),
            InteractiveTool::BigClock => render_big_clock(screen, palette),
            InteractiveTool::ColorChart(st) => render_color_chart(screen, st, palette),
            InteractiveTool::Stopwatch(st) => render_stopwatch(screen, st, palette),
            InteractiveTool::KeyCodes(st) => render_keycodes(screen, st, palette),
            InteractiveTool::ScreenSaver { tick } => render_screensaver(screen, *tick),
            InteractiveTool::ZapEm(st) => render_zapem(screen, st, palette),
            InteractiveTool::ClipView(st) => render_clipview(screen, st, palette),
        }
    }
}

fn format_calc_num(v: f64) -> String {
    if (v.fract()).abs() < 1e-10 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

const VGA_COLOR_NAMES: [&str; 16] = [
    "black", "blue", "green", "cyan", "red", "magenta", "brown", "gray",
    "darkgray", "brightblue", "brightgreen", "brightcyan", "brightred",
    "brightmagenta", "yellow", "white",
];

fn draw_tool_box(
    screen: &mut VirtualScreen,
    box_w: i32,
    box_h: i32,
    title: &str,
    palette: &AuroraPalette,
) -> Option<(i32, i32, i32, i32)> {
    let sw = screen.width as i32;
    let sh = screen.height as i32;
    if sw < 20 || sh < 8 {
        return None;
    }
    let w = box_w.min(sw - 4);
    let h = box_h.min(sh - 2);
    let x1 = (sw - w) / 2;
    let y1 = (sh - h) / 2;
    let x2 = x1 + w - 1;
    let y2 = y1 + h - 1;
    let bg = palette.get(palette_slot::DIALOG_BG);
    let border = palette.get(palette_slot::DIALOG_BORDER);
    let shadow = ColorAttr::from_fg_bg(0, 0);
    let b = BorderStyle::SINGLE;

    for y in (y1 + 1)..=(y2 + 1) {
        screen.set_cell(x2 + 1, y, ' ', shadow);
        screen.set_cell(x2 + 2, y, ' ', shadow);
    }
    for x in (x1 + 2)..=(x2 + 2) {
        screen.set_cell(x, y2 + 1, ' ', shadow);
    }
    for y in y1..=y2 {
        for x in x1..=x2 {
            screen.set_cell(x, y, ' ', bg);
        }
    }
    screen.set_cell(x1, y1, b.tl, border);
    screen.set_cell(x2, y1, b.tr, border);
    screen.set_cell(x1, y2, b.bl, border);
    screen.set_cell(x2, y2, b.br, border);
    for x in (x1 + 1)..x2 {
        screen.set_cell(x, y1, b.top, border);
        screen.set_cell(x, y2, b.bot, border);
    }
    for y in (y1 + 1)..y2 {
        screen.set_cell(x1, y, b.left, border);
        screen.set_cell(x2, y, b.right, border);
    }
    let t = format!(" {title} ");
    let tx = x1 + ((w - t.chars().count() as i32) / 2).max(2);
    screen.write_str(tx, y1, &t, border);
    Some((x1, y1, x2, y2))
}

fn render_calcpad(screen: &mut VirtualScreen, st: &CalcPadState, palette: &AuroraPalette) {
    let Some((x1, y1, x2, y2)) = draw_tool_box(screen, 56, 15, "Calculator (Calcpad)", palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    let field = palette.get(palette_slot::FIELD);
    let err_attr = ColorAttr::from_fg_bg(12, bg.bg());
    let inner_w = (x2 - x1 - 3).max(8) as usize;

    screen.write_str(x1 + 2, y1 + 1, "Expression (+ - * / % ^ () 0xHex 0bBin):", bg);
    for dx in 0..inner_w {
        screen.set_cell(x1 + 2 + dx as i32, y1 + 2, ' ', field);
    }
    let vis: String = st.input.chars().take(inner_w).collect();
    screen.write_str(x1 + 2, y1 + 2, &vis, field);

    if let Some(err) = &st.last_error {
        screen.write_str(x1 + 2, y1 + 4, &format!("Error: {err}"), err_attr);
    } else if let Some(v) = st.last_result {
        let iv = v.round() as i64;
        let line = format!("DEC: {}   HEX: 0x{:X}   BIN: {:b}", format_calc_num(v), iv, iv & 0xFFFF);
        let clipped: String = line.chars().take(inner_w).collect();
        screen.write_str(x1 + 2, y1 + 4, &clipped, ColorAttr::from_fg_bg(1, bg.bg()));
    }

    for (i, h) in st.history.iter().enumerate() {
        let hy = y1 + 6 + i as i32;
        if hy >= y2 - 1 {
            break;
        }
        let clipped: String = h.chars().take(inner_w).collect();
        screen.write_str(x1 + 2, hy, &clipped, bg);
    }
    screen.write_str(
        x1 + 2,
        y2 - 1,
        "Enter=Eval  F2=Insert  Del=Clear  Esc=Close",
        field,
    );
    screen.cursor_pos = Some(((x1 + 2 + vis.chars().count() as i32) as u16, (y1 + 2) as u16));
}

fn render_calendar(screen: &mut VirtualScreen, st: &CalendarState, palette: &AuroraPalette) {
    let (w, h, title) = if st.four_month {
        (54, 21, "Four-Month Calendar (Calen4)")
    } else {
        (30, 12, "Calendar")
    };
    let Some((x1, y1, _x2, y2)) = draw_tool_box(screen, w, h, title, palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    let hdr = ColorAttr::from_fg_bg(1, bg.bg());
    let today_attr = palette.get(palette_slot::EDIT_MENU_HILITE);
    let (ty, tm, td, _, _, _, _) = current_utc_parts();

    let draw_month = |scr: &mut VirtualScreen, ox: i32, oy: i32, year: i32, month: u32| {
        let mname = MONTH_NAMES[(month.saturating_sub(1) as usize) % 12];
        scr.write_str(ox + 2, oy, &format!("{mname} {year:04}"), hdr);
        scr.write_str(ox, oy + 1, "Su Mo Tu We Th Fr Sa", ColorAttr::from_fg_bg(4, bg.bg()));
        let first_dow = ((days_from_civil(year, month, 1) + 4).rem_euclid(7)) as i32;
        let dim = days_in_month(year, month);
        let mut row = 0i32;
        let mut col = first_dow;
        for day in 1..=dim {
            let attr = if year == ty && month == tm && day == td {
                today_attr
            } else {
                bg
            };
            scr.write_str(ox + col * 3, oy + 2 + row, &format!("{day:>2}"), attr);
            col += 1;
            if col >= 7 {
                col = 0;
                row += 1;
            }
        }
    };

    if st.four_month {
        let mut y = st.year;
        let mut m = st.month;
        for idx in 0..4 {
            let ox = x1 + 3 + (idx % 2) * 25;
            let oy = y1 + 1 + (idx / 2) * 9;
            draw_month(screen, ox, oy, y, m);
            if m == 12 {
                m = 1;
                y += 1;
            } else {
                m += 1;
            }
        }
        screen.write_str(x1 + 3, y2 - 1, "Left/Right:Month  Up/Down:Year  Home:Today  Esc", bg);
    } else {
        draw_month(screen, x1 + 4, y1 + 1, st.year, st.month);
        screen.write_str(x1 + 2, y2 - 1, "←→:Mon ↑↓:Yr Enter:Ins Esc", bg);
    }
    screen.cursor_pos = None;
}

fn render_big_clock(screen: &mut VirtualScreen, palette: &AuroraPalette) {
    let Some((x1, y1, _x2, y2)) = draw_tool_box(screen, 52, 11, "Digital Clock", palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    let digit_attr = ColorAttr::from_fg_bg(1, bg.bg());
    let (_, _, _, hh, mm, ss, _) = current_utc_parts();
    let time_s = format!("{hh:02}:{mm:02}:{ss:02}");
    let rows = render_big_digits(&time_s);
    for (i, r) in rows.iter().enumerate() {
        screen.write_str(x1 + 4, y1 + 2 + i as i32, r, digit_attr);
    }
    let date_s = format_long_date();
    screen.write_str(x1 + 4, y2 - 2, &date_s, bg);
    screen.write_str(x1 + 4, y2 - 1, "F2=Insert Date/Time   Esc/Enter=Close", bg);
    screen.cursor_pos = None;
}

fn render_big_digits(s: &str) -> [String; 5] {
    const FONT: [(&str, [&str; 5]); 11] = [
        ("0", ["███", "█ █", "█ █", "█ █", "███"]),
        ("1", ["  █", "  █", "  █", "  █", "  █"]),
        ("2", ["███", "  █", "███", "█  ", "███"]),
        ("3", ["███", "  █", "███", "  █", "███"]),
        ("4", ["█ █", "█ █", "███", "  █", "  █"]),
        ("5", ["███", "█  ", "███", "  █", "███"]),
        ("6", ["███", "█  ", "███", "█ █", "███"]),
        ("7", ["███", "  █", "  █", "  █", "  █"]),
        ("8", ["███", "█ █", "███", "█ █", "███"]),
        ("9", ["███", "█ █", "███", "  █", "███"]),
        (":", ["   ", " █ ", "   ", " █ ", "   "]),
    ];
    let mut out = [String::new(), String::new(), String::new(), String::new(), String::new()];
    for ch in s.chars() {
        let key = ch.to_string();
        let glyph = FONT
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, g)| *g)
            .unwrap_or(["   "; 5]);
        for r in 0..5 {
            out[r].push_str(glyph[r]);
            out[r].push_str("  ");
        }
    }
    out
}

fn render_color_chart(screen: &mut VirtualScreen, st: &ColorChartState, palette: &AuroraPalette) {
    let Some((x1, y1, x2, y2)) = draw_tool_box(screen, 58, 21, "VGA 256 Color Chart (Clrchart)", palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    let info_attr = palette.get(palette_slot::FIELD);
    screen.write_str(x1 + 5, y1 + 1, " 0  1  2  3  4  5  6  7  8  9  A  B  C  D  E  F", bg);
    for b in 0u8..16 {
        let cy = y1 + 2 + b as i32;
        if cy >= y2 - 1 {
            break;
        }
        screen.write_str(x1 + 2, cy, &format!("{b:X}0"), bg);
        for f in 0u8..16 {
            let cx = x1 + 5 + (f as i32) * 3;
            let cell_attr = ColorAttr::from_fg_bg(f, b);
            let txt = if f == st.fg && b == st.bg { "[A]" } else { " Aa" };
            screen.write_str(cx, cy, txt, cell_attr);
        }
    }
    let code = (st.bg << 4) | st.fg;
    let info = format!(
        " 0x{:02X} ({:3}) color {} on {} | Enter=Insert Esc",
        code,
        code,
        VGA_COLOR_NAMES[st.fg as usize],
        VGA_COLOR_NAMES[st.bg as usize]
    );
    let inner_w = (x2 - x1 - 1).max(8) as usize;
    for dx in 0..inner_w {
        screen.set_cell(x1 + 1 + dx as i32, y2 - 1, ' ', info_attr);
    }
    let clipped: String = info.chars().take(inner_w).collect();
    screen.write_str(x1 + 1, y2 - 1, &clipped, info_attr);
    screen.cursor_pos = None;
}

fn render_stopwatch(screen: &mut VirtualScreen, st: &StopwatchState, palette: &AuroraPalette) {
    let Some((x1, y1, _x2, y2)) = draw_tool_box(screen, 48, 13, "Stopwatch", palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    let field = palette.get(palette_slot::FIELD);
    let status = if st.running { "RUNNING" } else { "PAUSED " };
    screen.write_str(
        x1 + 3,
        y1 + 2,
        &format!("  Elapsed: {}   [{status}]  ", st.format_elapsed()),
        field,
    );
    for (i, lap) in st.laps.iter().enumerate() {
        let ly = y1 + 4 + i as i32;
        if ly >= y2 - 1 {
            break;
        }
        screen.write_str(x1 + 3, ly, lap, bg);
    }
    screen.write_str(x1 + 2, y2 - 1, "Space:Start/Stop L:Lap R:Reset Enter:Ins Esc", bg);
    screen.cursor_pos = None;
}

fn render_keycodes(screen: &mut VirtualScreen, st: &KeyCodesState, palette: &AuroraPalette) {
    let Some((x1, y1, _x2, y2)) = draw_tool_box(screen, 56, 15, "Keycode Inspector (Keycodes)", palette) else {
        return;
    };
    let bg = palette.get(palette_slot::DIALOG_BG);
    screen.write_str(x1 + 2, y1 + 1, "Press any key to inspect its AML name (Esc x2 exits):", bg);
    for (i, line) in st.recent.iter().enumerate() {
        let ly = y1 + 3 + i as i32;
        if ly >= y2 - 1 {
            break;
        }
        screen.write_str(x1 + 2, ly, line, ColorAttr::from_fg_bg(1, bg.bg()));
    }
    screen.cursor_pos = None;
}

fn render_clipview(screen: &mut VirtualScreen, st: &ClipViewState, palette: &AuroraPalette) {
    let title = format!(
        "Clipboard '{}' ({} lines, {})",
        st.clip_name,
        st.lines.len(),
        st.kind_label
    );
    let Some((x1, y1, x2, y2)) = draw_tool_box(screen, 73, 16, &title, palette) else {
        return;
    };
    let inner_w = (x2 - x1 - 1).max(1) as usize;
    let body_top = y1 + 1;
    let bar_y = y2 - 1;
    let body_rows = (bar_y - body_top).max(1) as usize;
    let text_attr = ColorAttr::from_fg_bg(15, 1); // white on blue
    let hi_attr = ColorAttr::from_fg_bg(0, 3);    // black on cyan
    let menu_attr = ColorAttr::from_fg_bg(15, 1);  // white on blue
    let key_attr = ColorAttr::from_fg_bg(14, 1);   // yellow on blue

    // Fill body area with classic blue background
    for ry in 0..body_rows {
        let y = body_top + ry as i32;
        for dx in 0..inner_w {
            screen.set_cell(x1 + 1 + dx as i32, y, ' ', text_attr);
        }
    }

    if st.lines.is_empty() {
        let msg = "(Clipboard is empty)";
        let mx = x1 + 1 + (inner_w.saturating_sub(msg.len()) / 2) as i32;
        screen.write_str(mx, body_top + (body_rows as i32) / 2, msg, ColorAttr::from_fg_bg(11, 1));
    } else {
        for ry in 0..body_rows {
            let line_idx = st.scroll_row + ry;
            let Some(line) = st.lines.get(line_idx) else {
                break;
            };
            let attr = if line_idx == st.cursor_row { hi_attr } else { text_attr };
            let y = body_top + ry as i32;
            if line_idx == st.cursor_row {
                for dx in 0..inner_w {
                    screen.set_cell(x1 + 1 + dx as i32, y, ' ', hi_attr);
                }
            }
            let slice: String = line.chars().skip(st.scroll_col).take(inner_w).collect();
            screen.write_str(x1 + 1, y, &slice, attr);
        }
    }

    // Bottom action menu bar matching CLIPVIEW.AML
    for dx in 0..inner_w {
        screen.set_cell(x1 + 1 + dx as i32, bar_y, ' ', menu_attr);
    }
    let items: &[(&str, &str)] = &[
        ("Ctrl-C", "=Clear  "),
        ("Ctrl-P", "=Paste  "),
        ("Ctrl-O", "=Paste Over  "),
        ("Ctrl-V", "=View  "),
        ("Ctrl-E", "=Edit  "),
        ("Esc", "=Exit"),
    ];
    let mut cx = x1 + 2;
    for &(hk, lbl) in items {
        let rem = (x2 - cx).max(0) as usize;
        if rem == 0 {
            break;
        }
        let hk_s: String = hk.chars().take(rem).collect();
        screen.write_str(cx, bar_y, &hk_s, key_attr);
        cx += hk_s.chars().count() as i32;
        let rem = (x2 - cx).max(0) as usize;
        if rem == 0 {
            break;
        }
        let lbl_s: String = lbl.chars().take(rem).collect();
        screen.write_str(cx, bar_y, &lbl_s, menu_attr);
        cx += lbl_s.chars().count() as i32;
    }
    screen.cursor_pos = None;
}

fn render_screensaver(screen: &mut VirtualScreen, tick: usize) {
    let w = screen.width as i32;
    let h = screen.height as i32;
    let black = ColorAttr::from_fg_bg(0, 0);
    for y in 0..h {
        for x in 0..w {
            screen.set_cell(x, y, ' ', black);
        }
    }
    let stars = ['·', '*', '+', '♦', '✦'];
    for i in 0..64usize {
        let x = ((i * 37 + tick * 3) % (w.max(1) as usize)) as i32;
        let y = ((i * 19 + tick) % (h.max(1) as usize)) as i32;
        let fg = ((i % 6) + 9) as u8;
        screen.set_cell(x, y, stars[i % stars.len()], ColorAttr::from_fg_bg(fg, 0));
    }
    let msg = " Aurora-RS Screen Saver — Press any key to resume ";
    let mx = (w - msg.len() as i32).max(0) / 2;
    screen.write_str(mx, h / 2, msg, ColorAttr::from_fg_bg(14, 1));
    screen.cursor_pos = None;
}

fn render_zapem(screen: &mut VirtualScreen, st: &ZapEmState, palette: &AuroraPalette) {
    let Some((x1, y1, x2, y2)) = draw_tool_box(screen, 52, 18, "ZapEm! (Aurora Arcade)", palette) else {
        return;
    };
    let arena = ColorAttr::from_fg_bg(15, 0);
    for y in (y1 + 1)..=(y2 - 2) {
        for x in (x1 + 1)..=(x2 - 1) {
            screen.set_cell(x, y, ' ', arena);
        }
    }
    let hud = format!(" Score: {:<6}  Lives: {}   [←→ Move  Space Fire  Esc] ", st.score, st.lives);
    screen.write_str(x1 + 1, y2 - 1, &hud.chars().take((x2 - x1 - 1) as usize).collect::<String>(), palette.get(palette_slot::FIELD));

    for &(ex, ey) in &st.enemies {
        let sx = x1 + ex;
        let sy = y1 + ey;
        if sx > x1 && sx < x2 && sy > y1 && sy < y2 - 1 {
            screen.set_cell(sx, sy, '▼', ColorAttr::from_fg_bg(12, 0));
        }
    }
    for &(bx, by) in &st.bullets {
        let sx = x1 + bx;
        let sy = y1 + by;
        if sx > x1 && sx < x2 && sy > y1 && sy < y2 - 1 {
            screen.set_cell(sx, sy, '│', ColorAttr::from_fg_bg(14, 0));
        }
    }
    let ship_sx = (x1 + st.ship_x).clamp(x1 + 2, x2 - 2);
    screen.write_str(ship_sx - 1, y2 - 3, "◄▲►", ColorAttr::from_fg_bg(11, 0));
    if st.game_over {
        screen.write_str(x1 + 12, y1 + 8, " GAME OVER! Press R to restart ", ColorAttr::from_fg_bg(14, 4));
    }
    screen.cursor_pos = None;
}

// =============================================================================
// Milestone M16 — Classic & Custom EXT.AML Text Processors
// =============================================================================

/// Exact 368 Clipper/xBase keywords & functions from `D:\a\EXT.AML` (`beauty1` + `beauty2`).
/// Kept sorted alphabetically for O(log n) binary search.
const CLIPPER_KEYWORDS: &[&str] = &[
    "aadd", "abs", "accept", "achoice", "aclone", "acopy", "adel", "adir", "aeval", "afields",
    "afill", "ains", "alert", "alias", "alltrim", "altd", "alternate", "announce", "append",
    "array", "asc", "ascan", "asize", "asort", "at", "atail", "average", "begin", "bell", "bin2i",
    "bin2l", "bin2w", "bof", "box", "break", "browse", "call", "cancel", "case", "cdow", "century",
    "chr", "clear", "close", "cmonth", "col", "color", "colorselect", "commit", "confirm",
    "console", "continue", "copy", "count", "create", "ctod", "curdir", "cursor", "date", "day",
    "dbappend", "dbclearfil", "dbclearind", "dbclearrel", "dbcloseall", "dbclosearea", "dbcommit",
    "dbcommitall", "dbcreate", "dbcreateind", "dbdelete", "dbedit", "dbeval", "dbf", "dbfilter",
    "dbgobottom", "dbgoto", "dbgotop", "dbrecall", "dbreindex", "dbrelation", "dbrlock",
    "dbrlocklist", "dbrselect", "dbrunlock", "dbseek", "dbselectar", "dbsetdriver", "dbsetfilter",
    "dbsetindex", "dbsetorder", "dbsetrelat", "dbskip", "dbstruct", "dbunlock", "dbunlockall",
    "dbusearea", "decimals", "declare", "default", "delete", "deleted", "delimiters", "descend",
    "device", "devout", "devoutpict", "devpos", "dir", "directory", "diskspace", "dispbegin",
    "dispbox", "dispcount", "dispend", "display", "dispout", "do", "doserror", "dow", "dtoc",
    "dtos", "eject", "else", "elseif", "empty", "endcase", "enddo", "endif", "eof", "epoch",
    "erase", "errorblock", "errorlevel", "escape", "eval", "exact", "exclusive", "exit", "exp",
    "external", "fclose", "fcount", "fcreate", "ferase", "ferror", "field", "fieldblock",
    "fieldget", "fieldname", "fieldpos", "fieldput", "fieldwblock", "file", "filter", "find",
    "fixed", "fklabel", "fkmax", "flock", "fopen", "for", "format", "found", "fread", "freadstr",
    "frename", "fseek", "function", "fwrite", "get", "getenv", "go", "hardcr", "header", "i2bin",
    "if", "index", "indexext", "indexkey", "indexord", "init", "inkey", "input", "int",
    "intensity", "isalpha", "iscolor", "isdigit", "islower", "isprinter", "isupper", "join", "key",
    "keyboard", "l2bin", "label", "lastkey", "lastrec", "left", "len", "list", "local", "locate",
    "log", "loop", "lower", "ltrim", "lupdate", "margin", "max", "maxcol", "maxrow", "memoedit",
    "memoline", "memoread", "memory", "memotran", "memowrit", "memvar", "memvarblock", "menu",
    "message", "min", "mlcount", "mlctopos", "mlpos", "mod", "month", "mpostolc", "neterr",
    "netname", "next", "nextkey", "nosnow", "note", "ordbagext", "ordbagname", "ordcreate",
    "orddestroy", "order", "ordfor", "ordkey", "ordlistadd", "ordlistclear", "ordlistrebui",
    "ordname", "ordnumber", "ordsetfocus", "os", "otherwise", "outerr", "outstd", "pack", "padc",
    "padl", "padr", "parameter", "parameters", "path", "pcol", "pcount", "picture", "printer",
    "private", "procedure", "procline", "procname", "prompt", "prow", "public", "qout", "quit",
    "range", "rat", "rddlist", "rddname", "rddsetdefault", "read", "readexit", "readinsert",
    "readkey", "readmodal", "readvar", "recall", "reccount", "recno", "recover", "recsize",
    "reindex", "relation", "release", "rename", "replace", "replicate", "report", "request",
    "restore", "restscreen", "return", "right", "rlock", "round", "row", "rtrim", "run", "save",
    "savescreen", "say", "scoreboard", "screen", "scroll", "seconds", "seek", "select", "sequence",
    "set", "setblink", "setcancel", "setcolor", "setcursor", "setkey", "setmode", "setpos",
    "setprc", "skip", "softseek", "sort", "soundex", "space", "sqrt", "static", "step", "store",
    "str", "strtran", "stuff", "substr", "sum", "tag", "text", "time", "to", "tone", "total",
    "transform", "type", "typeahead", "unique", "unlock", "update", "updated", "upper", "use",
    "used", "using", "val", "valid", "valtype", "version", "wait", "when", "while", "with", "word",
    "wrap", "year", "zap",
];

fn replace_row_undoable(buf: &mut Buffer, row: usize, new_text: &str) {
    let old_len = buf
        .line(row)
        .map(|l| l.text.chars().count())
        .unwrap_or(0);
    if old_len > 0 {
        buf.delete_chars(row, 1, old_len);
    }
    if !new_text.is_empty() {
        buf.insert_text(row, 1, new_text);
    }
}

/// Uppercases all 368 Clipper/xBase keywords (`EXT.AML` `beautycode`), skipping strings & comments.
pub fn beauty_code_clipper(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    let total = buf.line_count();
    if total == 0 {
        return 0;
    }
    let (r1, r2) = target_row_range(buf, mark);
    let mut replaced = 0usize;
    let mut in_block_comment = false;

    buf.undo.begin_group();
    for row in r1..=r2.min(total) {
        let Some(orig) = buf.line(row).map(|l| l.text.clone()) else {
            continue;
        };
        let chars: Vec<char> = orig.chars().collect();
        let n = chars.len();
        let mut out = String::with_capacity(orig.len());
        let mut i = 0usize;
        let mut quote_ch: Option<char> = None;
        let mut line_changes = 0usize;

        while i < n {
            if in_block_comment {
                if chars[i] == '*' && i + 1 < n && chars[i + 1] == '/' {
                    out.push('*');
                    out.push('/');
                    in_block_comment = false;
                    i += 2;
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            if let Some(q) = quote_ch {
                out.push(chars[i]);
                if chars[i] == q {
                    quote_ch = None;
                }
                i += 1;
                continue;
            }
            // Start of block comment `/*`
            if chars[i] == '/' && i + 1 < n && chars[i + 1] == '*' {
                out.push('/');
                out.push('*');
                in_block_comment = true;
                i += 2;
                continue;
            }
            // Line comments `//` or `&&`
            if (chars[i] == '/' && i + 1 < n && chars[i + 1] == '/')
                || (chars[i] == '&' && i + 1 < n && chars[i + 1] == '&')
            {
                for &c in &chars[i..] {
                    out.push(c);
                }
                break;
            }
            // String literals
            if chars[i] == '"' || chars[i] == '\'' {
                quote_ch = Some(chars[i]);
                out.push(chars[i]);
                i += 1;
                continue;
            }
            // Identifier token
            if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
                let start = i;
                while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let lower = word.to_ascii_lowercase();
                if CLIPPER_KEYWORDS.binary_search(&lower.as_str()).is_ok() {
                    let upper = word.to_ascii_uppercase();
                    if upper != word {
                        line_changes += 1;
                    }
                    out.push_str(&upper);
                } else {
                    out.push_str(&word);
                }
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }

        if line_changes > 0 {
            replaced += line_changes;
            replace_row_undoable(buf, row, &out);
        }
    }
    buf.undo.end_group();
    replaced
}

/// Applies Matteo Baccan's `TWT-Slang` (`EXT.AML` L3055–3087) character substitution.
pub fn slang_transform(buf: &mut Buffer, mark: Option<&Mark>) -> usize {
    const MAP: &[(char, char)] = &[
        ('a', 'α'), ('A', 'Æ'), ('B', 'ß'), ('c', 'ç'), ('C', '<'), ('d', 'δ'), ('e', 'ε'),
        ('E', 'Σ'), ('f', 'ƒ'), ('F', '╒'), ('H', '╫'), ('i', '¡'), ('I', '│'), ('J', '⌡'),
        ('l', ' '), ('L', '£'), ('n', 'π'), ('N', '∩'), ('o', 'σ'), ('O', 'Θ'), ('r', 'Γ'),
        ('R', '₧'), ('P', '⌠'), ('q', ' '), ('Q', 'φ'), ('S', '$'), ('t', 'τ'), ('u', 'µ'),
        ('V', '√'), ('Y', '¥'), ('x', '%'),
    ];
    let total = buf.line_count();
    if total == 0 {
        return 0;
    }
    let (r1, r2) = target_row_range(buf, mark);
    let mut changed_chars = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2.min(total) {
        let Some(orig) = buf.line(row).map(|l| l.text.clone()) else {
            continue;
        };
        let mut out = String::with_capacity(orig.len());
        let mut delta = 0usize;
        for ch in orig.chars() {
            if let Some(&(_, rep)) = MAP.iter().find(|&&(from, _)| from == ch) {
                out.push(rep);
                delta += 1;
            } else {
                out.push(ch);
            }
        }
        if delta > 0 {
            changed_chars += delta;
            replace_row_undoable(buf, row, &out);
        }
    }
    buf.undo.end_group();
    changed_chars
}

/// Extracts a filename/path (with optional `:line` or `(line)`) under 1-based `col_1` (`EXT.AML` `openword`).
pub fn extract_word_path_at_cursor(line: &str, col_1: usize) -> Option<(String, Option<usize>)> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = col_1.saturating_sub(1).min(chars.len().saturating_sub(1));
    let is_path_char = |c: char| {
        c.is_alphanumeric()
            || matches!(c, '_' | '.' | '/' | '\\' | ':' | '-' | '~' | '(' | ')' | '+')
    };
    if !is_path_char(chars[idx]) {
        return None;
    }
    let mut start = idx;
    while start > 0 && is_path_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_path_char(chars[end]) {
        end += 1;
    }
    let raw: String = chars[start..end].iter().collect();
    let trimmed = raw
        .trim_matches(['"', '\'', '<', '>', ',', ';'])
        .trim_end_matches(['.', ':']);
    if trimmed.is_empty() {
        return None;
    }

    // Check `path(line)` suffix
    if let Some(open_p) = trimmed.rfind('(')
        && trimmed.ends_with(')')
    {
        let inner = &trimmed[open_p + 1..trimmed.len() - 1];
        if let Ok(line_no) = inner.parse::<usize>()
            && open_p > 0
        {
            return Some((trimmed[..open_p].to_string(), Some(line_no.max(1))));
        }
    }

    // Check `path:line` suffix (avoiding splitting Windows `C:\...` drive colon at index 1)
    if let Some(colon) = trimmed.rfind(':')
        && colon > 1
    {
        let tail = &trimmed[colon + 1..];
        let num_str = tail.split(':').next().unwrap_or("");
        if let Ok(line_no) = num_str.parse::<usize>() {
            return Some((trimmed[..colon].to_string(), Some(line_no.max(1))));
        }
    }

    Some((trimmed.to_string(), None))
}

/// Cycles the case of the word under `pos` (`lowercase -> UPPERCASE -> Capitalize -> lowercase`), undoable (`EXT.AML` `caseword`).
pub fn cycle_word_case(buf: &mut Buffer, pos: Position) -> Option<&'static str> {
    let orig = buf.line(pos.row)?.text.clone();
    let chars: Vec<char> = orig.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let idx = pos.col.saturating_sub(1).min(chars.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if !is_word(chars[idx]) {
        return None;
    }
    let mut start = idx;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    let word: String = chars[start..end].iter().collect();
    let has_alpha = word.chars().any(|c| c.is_alphabetic());
    if !has_alpha {
        return None;
    }
    let all_lower = word.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_lowercase());
    let all_upper = word.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    let (new_word, mode) = if all_lower {
        (word.to_uppercase(), "UPPERCASE")
    } else if all_upper {
        let mut wc = word.chars();
        let cap = match wc.next() {
            Some(first) => {
                let mut s = first.to_uppercase().to_string();
                s.push_str(&wc.as_str().to_lowercase());
                s
            }
            None => String::new(),
        };
        (cap, "Capitalized")
    } else {
        (word.to_lowercase(), "lowercase")
    };

    let mut rebuilt = String::with_capacity(orig.len());
    for &c in &chars[..start] {
        rebuilt.push(c);
    }
    rebuilt.push_str(&new_word);
    for &c in &chars[end..] {
        rebuilt.push(c);
    }
    buf.undo.begin_group();
    replace_row_undoable(buf, pos.row, &rebuilt);
    buf.undo.end_group();
    Some(mode)
}

/// Quotes the marked block or current paragraph with `prefix` (`EXT.AML` `quote`).
pub fn quote_lines_or_paragraph(
    buf: &mut Buffer,
    mark: Option<&Mark>,
    pos: Position,
    prefix: &str,
) -> usize {
    let total = buf.line_count();
    if total == 0 {
        return 0;
    }
    let (r1, r2) = if let Some(m) = mark.filter(|m| m.buf_id == buf.id) {
        (m.top().max(1), m.bottom().min(total).max(1))
    } else {
        let cur = pos.row.clamp(1, total);
        if buf
            .line(cur)
            .map(|l| l.text.trim().is_empty())
            .unwrap_or(true)
        {
            return 0;
        }
        let mut top = cur;
        while top > 1
            && !buf
                .line(top - 1)
                .map(|l| l.text.trim().is_empty())
                .unwrap_or(true)
        {
            top -= 1;
        }
        let mut bot = cur;
        while bot < total
            && !buf
                .line(bot + 1)
                .map(|l| l.text.trim().is_empty())
                .unwrap_or(true)
        {
            bot += 1;
        }
        (top, bot)
    };
    let mut count = 0usize;
    buf.undo.begin_group();
    for row in r1..=r2.min(total) {
        if let Some(line) = buf.line(row).map(|l| l.text.clone()) {
            replace_row_undoable(buf, row, &format!("{prefix}{line}"));
            count += 1;
        }
    }
    buf.undo.end_group();
    count
}

/// Joins the next line onto `pos.row` with a single normalized separating space (`EXT.AML` `joinfixed`).
pub fn join_line_fixed(buf: &mut Buffer, pos: Position) -> bool {
    let total = buf.line_count();
    if pos.row == 0 || pos.row >= total {
        return false;
    }
    let cur = buf
        .line(pos.row)
        .map(|l| l.text.trim_end().to_string())
        .unwrap_or_default();
    let next = buf
        .line(pos.row + 1)
        .map(|l| l.text.trim_start().to_string())
        .unwrap_or_default();
    let joined = if cur.is_empty() {
        next
    } else if next.is_empty() {
        cur
    } else {
        format!("{cur} {next}")
    };
    buf.undo.begin_group();
    replace_row_undoable(buf, pos.row, &joined);
    buf.delete_line(pos.row + 1);
    buf.undo.end_group();
    true
}

/// Collects unique identifier completions matching `prefix` from open buffers (active buffer prioritized).
pub fn collect_word_completions(
    buffers: &[&Buffer],
    active_idx: usize,
    prefix: &str,
) -> Vec<String> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let prefix_lower = prefix.to_ascii_lowercase();
    let mut exact_matches: Vec<String> = Vec::new();
    let mut ci_matches: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(prefix.to_string());

    let mut order: Vec<usize> = Vec::with_capacity(buffers.len());
    if active_idx < buffers.len() {
        order.push(active_idx);
    }
    for i in 0..buffers.len() {
        if i != active_idx {
            order.push(i);
        }
    }

    for bi in order {
        let b = buffers[bi];
        for r in 1..=b.line_count().min(10_000) {
            let Some(line) = b.line(r).map(|l| l.text.as_str()) else {
                continue;
            };
            let mut start: Option<usize> = None;
            for (byte_i, ch) in line.char_indices() {
                let is_id = ch.is_alphanumeric() || ch == '_';
                if is_id {
                    if start.is_none() {
                        start = Some(byte_i);
                    }
                } else if let Some(s) = start.take() {
                    let word = &line[s..byte_i];
                    if word.len() > prefix.len() && !seen.contains(word) {
                        if word.starts_with(prefix) {
                            seen.insert(word.to_string());
                            exact_matches.push(word.to_string());
                        } else if word.to_ascii_lowercase().starts_with(&prefix_lower) {
                            seen.insert(word.to_string());
                            ci_matches.push(word.to_string());
                        }
                    }
                }
            }
            if let Some(s) = start {
                let word = &line[s..];
                if word.len() > prefix.len() && !seen.contains(word) {
                    if word.starts_with(prefix) {
                        seen.insert(word.to_string());
                        exact_matches.push(word.to_string());
                    } else if word.to_ascii_lowercase().starts_with(&prefix_lower) {
                        seen.insert(word.to_string());
                        ci_matches.push(word.to_string());
                    }
                }
            }
        }
    }
    exact_matches.extend(ci_matches);
    exact_matches
}
