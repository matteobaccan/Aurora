// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Modular utilities for Aurora-RS:
//! - Multi-file recursive Aurora RegExp search (`SCAN` / `SCAN2` / `SCAN3`)
//! - `TRAN.AML` as-you-type abbreviation / translation table loader
//! - Desktop & Project (`default.dsk` / `default.prj`) persistence
//! - `file:line` argument parser and `gotoerror` parser.

use aurora_regex::{SearchOptions, search_str};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A single match found by multi-file `scan_directory`.
#[derive(Debug, Clone)]
pub struct ScanHit {
    pub path: PathBuf,
    pub line: usize,
    pub col: usize,
    pub snippet: String,
}

/// Recursively scans files under `root` for `pattern` using Aurora RegExp options (`ix`, etc.).
/// Skips binary files, `.git`, and `target` build directories to stay fast.
pub fn scan_directory(
    root: &Path,
    pattern: &str,
    flags: &str,
    max_hits: usize,
) -> Vec<ScanHit> {
    let mut hits = Vec::new();
    let opts = SearchOptions::from_aml_flags(flags);
    scan_dir_rec(root, pattern, opts, max_hits.max(1), &mut hits);
    hits
}

fn scan_dir_rec(
    dir: &Path,
    pattern: &str,
    opts: SearchOptions,
    max_hits: usize,
    hits: &mut Vec<ScanHit>,
) {
    if hits.len() >= max_hits {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();

    for path in entries {
        if hits.len() >= max_hits {
            break;
        }
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(name, ".git" | "target" | "node_modules" | ".hg" | ".svn") {
                continue;
            }
            scan_dir_rec(&path, pattern, opts, max_hits, hits);
        } else if path.is_file() {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            // Skip very large files (> 4 MB)
            if meta.len() > 4 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            // Skip binary files containing NUL bytes
            if bytes.iter().take(4096).any(|&b| b == 0) {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            for (idx, line) in text.lines().enumerate() {
                if hits.len() >= max_hits {
                    break;
                }
                if let Ok(Some(m)) = search_str(line, pattern, 0, 0, None, opts) {
                    hits.push(ScanHit {
                        path: path.clone(),
                        line: idx + 1,
                        col: m.start_char + 1,
                        snippet: line.trim().chars().take(80).collect(),
                    });
                }
            }
        }
    }
}

/// Loads `word -> replacement` abbreviations from a classic `TRAN.AML` file.
/// Supports simple `when "abbr" ... "expansion"` or `case "abbr" ...` and `abbr=expansion` entries.
pub fn load_translations(bootpath: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let tran_path = bootpath.join("TRAN.AML");
    let Ok(bytes) = fs::read(&tran_path) else {
        return map;
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut current_key: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("when ") {
            let orig_rest = &line[5..];
            if let Some(k) = extract_quoted(orig_rest) {
                current_key = Some(k);
            } else {
                let _ = rest;
                current_key = None;
            }
        } else if let Some(key) = &current_key
            && (lower.contains("instext") || lower.contains("writetext") || lower.contains("ovltext"))
                && let Some(val) = extract_quoted(line) {
                    map.insert(key.clone(), val);
                    current_key = None;
                }
    }
    map
}

fn extract_quoted(s: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some(start) = s.find(quote) {
            let after = &s[start + 1..];
            if let Some(end) = after.find(quote) {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

/// Entry persisted in a desktop/project file (`default.dsk` / `default.prj`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindowEntry {
    pub path: PathBuf,
    pub row: usize,
    pub col: usize,
}

/// Saves open editor windows and cursor positions to a `.dsk`/`.prj` file.
pub fn save_desktop_file(path: &Path, entries: &[DesktopWindowEntry]) -> std::io::Result<()> {
    let mut out = String::from("# Aurora-RS Desktop/Project State\n");
    for e in entries {
        out.push_str(&format!("file={} | row={} | col={}\n", e.path.display(), e.row, e.col));
    }
    fs::write(path, out)
}

/// Loads desktop/project entries from a `.dsk`/`.prj` file.
pub fn load_desktop_file(path: &Path) -> Vec<DesktopWindowEntry> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("file=") {
            let mut parts = rest.split(" | ");
            let fpath = parts.next().unwrap_or("").trim();
            let mut row = 1usize;
            let mut col = 1usize;
            for p in parts {
                if let Some(r) = p.trim().strip_prefix("row=") {
                    row = r.parse().unwrap_or(1).max(1);
                } else if let Some(c) = p.trim().strip_prefix("col=") {
                    col = c.parse().unwrap_or(1).max(1);
                }
            }
            if !fpath.is_empty() {
                entries.push(DesktopWindowEntry {
                    path: PathBuf::from(fpath),
                    row,
                    col,
                });
            }
        } else {
            // Classic Aurora default.prj plain file paths (one per line)
            let p = PathBuf::from(trimmed);
            if p.exists() {
                entries.push(DesktopWindowEntry { path: p, row: 1, col: 1 });
            }
        }
    }
    entries
}

/// Parses `path:line` or `path(line)` into `(PathBuf, Option<usize>)`.
/// Carefully preserves Windows drive letters like `C:\foo.rs:42`.
pub fn parse_file_line_spec(spec: &str) -> (PathBuf, Option<usize>) {
    // Check `path(line)` format (MSVC/Aurora compiler errors)
    if let Some(open) = spec.rfind('(')
        && let Some(close) = spec[open..].find(')') {
            let num_str = &spec[open + 1..open + close];
            if let Ok(line) = num_str.trim().parse::<usize>() {
                let p = spec[..open].trim();
                if !p.is_empty() {
                    return (PathBuf::from(p), Some(line.max(1)));
                }
            }
        }
    // Check `path:line` format (Rust/GCC/Cargo errors)
    if let Some(colon) = spec.rfind(':') {
        // Ignore Windows drive colon at index 1 (`C:\...`)
        if colon > 1 {
            let after = &spec[colon + 1..];
            let num_part = after.split(':').next().unwrap_or(after);
            if let Ok(line) = num_part.trim().parse::<usize>() {
                let p = spec[..colon].trim();
                if !p.is_empty() && !Path::new(spec).exists() {
                    return (PathBuf::from(p), Some(line.max(1)));
                }
            }
        }
    }
    (PathBuf::from(spec), None)
}

/// Extracts a `(PathBuf, usize)` error location from a compiler/log output line (`gotoerror`).
pub fn extract_error_location(line: &str, base_dir: &Path) -> Option<(PathBuf, usize)> {
    for token in line.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '>' | '['));
        let (p, line_opt) = parse_file_line_spec(cleaned);
        if let Some(lnum) = line_opt {
            if p.is_file() {
                return Some((p, lnum));
            }
            let joined = base_dir.join(&p);
            if joined.is_file() {
                return Some((joined, lnum));
            }
        }
    }
    None
}

/// Parses an Aurora Open prompt specification supporting:
/// - Classic binary record length suffix: `M:\CorsoHTML\README.md/b16` (`open binary.png`!)
/// - Line jump suffix: `src/main.rs:42`
///
/// Returns `(path, line_opt, binary_len_opt)`.
pub fn parse_open_spec(spec: &str) -> (PathBuf, Option<usize>, Option<usize>) {
    let trimmed = spec.trim();
    // Check `/b<N>` or `/b` suffix (case-insensitive)
    if let Some(idx) = trimmed.rfind('/') {
        let tail = &trimmed[idx + 1..];
        let low = tail.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix('b')
            && (rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit())) {
                let blen = rest.parse::<usize>().ok().filter(|&n| n > 0).unwrap_or(16);
                let path_part = trimmed[..idx].trim();
                return (PathBuf::from(path_part), None, Some(blen));
            }
    }
    let (p, line_opt) = parse_file_line_spec(trimmed);
    (p, line_opt, None)
}

/// Loads the Aurora Macro List (`MACRO\MACLIST.DAT`, shown in `macro.png`) with built-in fallback.
pub fn load_macro_catalog(bootpath: &Path) -> Vec<(String, String)> {
    let dat_path = bootpath.join("MACRO").join("MACLIST.DAT");
    if let Ok(content) = fs::read_to_string(&dat_path) {
        let mut out = Vec::new();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(idx) = trimmed.find("  ") {
                let name = trimmed[..idx].trim().to_string();
                let desc = trimmed[idx..].trim().to_string();
                if !name.is_empty() {
                    out.push((name, desc));
                }
            } else {
                out.push((trimmed.to_string(), String::new()));
            }
        }
        if !out.is_empty() {
            return out;
        }
    }

    // Embedded fallback matching `macro.png` 1-to-1
    const BUILTIN_MACROS: &[(&str, &str)] = &[
        ("Alarm", "Set up to four alarms"),
        ("Ascii2", "2-Dimensional Ascii chart"),
        ("Bookauto", "Save and Restore bookmarks automatically"),
        ("Booklist", "List all bookmarks"),
        ("Calcpad", "Calculator"),
        ("Calen4", "Four-month calendar"),
        ("Calendar", "One-month calendar"),
        ("Capital", "Capitalize words"),
        ("Clipview", "Clipboard Viewer"),
        ("Clock", "Digital clock with large digits"),
        ("Clrchart", "Color chart"),
        ("Compare", "Compare two files"),
        ("Compress", "Display occurrences of a search string by folding lines"),
        ("Countchr", "Count the characters in a file or block"),
        ("Countlin", "Count the lines in multiple files"),
        ("Countwrd", "Count the words in a file or block"),
        ("Delblank", "Delete blank Lines in a file or block"),
        ("Deldup", "Delete duplicate lines in a file"),
        ("Deskopen", "Open and restore a previously saved desktop layout"),
        ("Desksave", "Save the current desktop layout to a file"),
        ("Dlgdemo", "Dialog Box demo with dialog box controls"),
        ("Drawbox", "Draw a box around a column mark"),
        ("Fattr", "Change file/directory attributes"),
        ("Fcopy", "Copy file/directory"),
        ("Filestat", "Display file or directory statistics"),
        ("Fillnum", "Fill a block with a numeric sequence"),
        ("Findo", "Find Occurrences of a string or pattern"),
        ("Globrepl", "Global multi-file search and replace"),
        ("Hilitewd", "Highlight the word at the cursor"),
        ("Install", "Full Installation"),
        ("Installs", "Lite Installation"),
        ("Keycodes", "Display various keycodes for any key pressed"),
        ("Keydef", "Display the assigned state of each assignable key"),
        ("Logevent", "Start editor event log or display event log"),
        ("Longdate", "Display the current date and time in long format"),
        ("Longline", "Go to the longest line in the current file"),
        ("Palette", "Change the color palette"),
        ("Paragrph", "Find next/prev paragraph"),
        ("Projopen", "Open and restore a previously saved project"),
        ("Projsave", "Save the current editor state as a project"),
        ("Ruler", "Insert a ruler line above the current line"),
        ("Saveall", "Save all open files"),
        ("Scan", "Scan files for a string"),
        ("Scan2", "Find all occurrences of a string in a directory/filespec"),
        ("Scrsaver", "Screen Saver install or remove"),
        ("Sieve", "Sieve of Eratosthenes demo"),
        ("Sortstr", "Sort a string"),
        ("Status", "Custom status line example install or remove"),
        ("Stopwtch", "Stopwatch timer"),
        ("Style", "Change the editor keyboard/menu style"),
        ("Sumblock", "Add up numbers in a marked block"),
        ("Synch", "Synchronized scrolling toggle"),
        ("Tabauto", "Expand tabs automatically when opening files"),
        ("Tabs", "Detab a file or block"),
        ("Tabs e", "Entab a file or block"),
        ("Template", "Template Editing install or remove"),
        ("Tree", "Directory Tree"),
        ("Trimline", "Trim trailing blanks and tabs"),
        ("Vcursor", "Vertical cursor line install or remove"),
        ("Where", "Where-is utility: locate files on any disk drive"),
        ("Winclock", "Edit window clock install or remove"),
        ("ZapEm", "Shoot'em-up game for those unproductive sessions"),
    ];
    BUILTIN_MACROS
        .iter()
        .map(|&(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Lightweight on-disk timestamp + size fingerprint for external file-change detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: std::time::SystemTime,
    pub len: u64,
}

/// Reads the current on-disk `FileStamp` of `path` (`None` if unreadable).
pub fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    Some(FileStamp {
        modified,
        len: meta.len(),
    })
}
