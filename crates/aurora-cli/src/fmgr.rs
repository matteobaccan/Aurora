// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! File Manager interattivo in stile Aurora/32 (`fmgr`).
//!
//! Legge una directory reale, ordina cartelle e file (per nome, estensione, dimensione o data),
//! gestisce filtro glob, marcatura singola/multipla (`Space`/`Ins`/`Alt+A`/`Alt+U`) e operazioni
//! batch su file/directory (copia, rinomina/sposta, elimina, crea cartella).

use aurora_buffer::Buffer;
use aurora_core::{AuroraError, EditorConfig, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FmgrSort {
    #[default]
    Name,
    Extension,
    Size,
    Date,
    DefaultOrder,
}

impl FmgrSort {
    pub fn next(self) -> Self {
        match self {
            Self::Name => Self::Extension,
            Self::Extension => Self::Size,
            Self::Size => Self::Date,
            Self::Date => Self::DefaultOrder,
            Self::DefaultOrder => Self::Name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Extension => "Ext",
            Self::Size => "Size",
            Self::Date => "Date",
            Self::DefaultOrder => "Default",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmgrEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_parent: bool,
    pub size: u64,
    pub modified_secs: u64,
    pub readonly: bool,
    pub hidden: bool,
    pub system: bool,
    pub archive: bool,
    pub marked: bool,
}

/// File Manager formatting options derived from `EditorConfig` (`CFGFMGR.AML` / `FEATURES.DOC`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmgrFormatOptions {
    /// `'o'` = Original, `'l'` = lowercase, `'u'` = UPPERCASE, `'c'` = Capitalize.
    pub name_case: char,
    /// `true` = variable-width modern format (`DATE TIME ATTR SIZE NAME`),
    /// `false` = fixed-width classic format (`NAME  SIZE DATE TIME ATTR`).
    pub var_format: bool,
    pub show_size: bool,
    pub show_date: bool,
    pub show_time: bool,
    pub show_attr: bool,
    /// Include hidden/system entries (`FmgrOpt` `'h'`).
    pub show_hidden: bool,
    /// List directories before files (`FmgrOpt` `'d'`).
    pub dirs_first: bool,
    /// International date order (`"dmy"`, `"mdy"`, `"ymd"`).
    pub date_opt: String,
    pub date_sep: char,
    /// Time format (`"24"` or `"12"`).
    pub time_opt: String,
    pub time_sep: char,
    /// Thousands separator for file sizes (e.g. `'.'`, `','`, `' '`, `'\0'`).
    pub thousand_sep: char,
}

impl Default for FmgrFormatOptions {
    fn default() -> Self {
        Self {
            name_case: 'o',
            var_format: true,
            show_size: true,
            show_date: true,
            show_time: true,
            show_attr: true,
            show_hidden: true,
            dirs_first: true,
            date_opt: "dmy".into(),
            date_sep: '-',
            time_opt: "24".into(),
            time_sep: ':',
            thousand_sep: '.',
        }
    }
}

impl FmgrFormatOptions {
    pub fn from_config(cfg: &EditorConfig) -> Self {
        let opt_low = cfg.fmgr_opt.to_ascii_lowercase();
        Self {
            name_case: cfg.fmgr_name_case,
            var_format: opt_low.contains('v'),
            show_size: true,
            show_date: true,
            show_time: true,
            show_attr: true,
            show_hidden: opt_low.contains('h'),
            dirs_first: opt_low.contains('d'),
            date_opt: cfg.date_opt.clone(),
            date_sep: cfg.date_sep,
            time_opt: cfg.time_opt.clone(),
            time_sep: cfg.time_sep,
            thousand_sep: cfg.thousand_sep,
        }
    }
}

/// Applies Aurora/32 `FmgrNameCase` (`'o'`/`'l'`/`'u'`/`'c'`) to a displayed filename.
pub fn format_entry_name(name: &str, name_case: char) -> String {
    if name == ".." {
        return "..".to_string();
    }
    match name_case.to_ascii_lowercase() {
        'l' => name.to_lowercase(),
        'u' => name.to_uppercase(),
        'c' => {
            let mut chars = name.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(&chars.as_str().to_lowercase());
                    out
                }
                None => String::new(),
            }
        }
        _ => name.to_string(),
    }
}

/// Stato di una finestra File Manager.
#[derive(Debug, Clone)]
pub struct FileManagerState {
    pub dir: PathBuf,
    pub entries: Vec<FmgrEntry>,
    pub sort: FmgrSort,
    pub sort_descending: bool,
    pub filter: Option<String>,
    pub git: Option<crate::git::GitDirStatus>,
    pub fmt_opts: FmgrFormatOptions,
}

impl FileManagerState {
    #[cfg(test)]
    pub fn load(dir: &Path, sort: FmgrSort) -> Result<Self> {
        Self::load_with_opts(dir, sort, FmgrFormatOptions::default())
    }

    pub fn load_with_opts(dir: &Path, sort: FmgrSort, fmt_opts: FmgrFormatOptions) -> Result<Self> {
        let canonical = clean_display_path(fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
        let mut st = Self {
            dir: canonical,
            entries: Vec::new(),
            sort,
            sort_descending: false,
            filter: None,
            git: None,
            fmt_opts,
        };
        st.refresh()?;
        Ok(st)
    }

    /// Formats the File Manager Row 0 title bar (including `[git:<branch>]` inside a Git repo).
    pub fn display_title(&self) -> String {
        let base = format!(
            "{}\\{}",
            self.dir.display(),
            self.filter.as_deref().unwrap_or("*.*")
        );
        if let Some(g) = &self.git {
            format!("{base}  [git:{}]", g.branch)
        } else {
            base
        }
    }

    pub fn refresh(&mut self) -> Result<()> {
        let mut dirs = Vec::new();
        let mut files = Vec::new();

        if let Some(parent) = self.dir.parent() {
            dirs.push(FmgrEntry {
                name: "..".into(),
                path: parent.to_path_buf(),
                is_dir: true,
                is_parent: true,
                size: 0,
                modified_secs: 0,
                readonly: false,
                hidden: false,
                system: false,
                archive: false,
                marked: false,
            });
        }

        let rd = fs::read_dir(&self.dir).map_err(|e| AuroraError::Io(e.to_string()))?;
        for item in rd.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            let meta = item.metadata().ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            if !is_dir
                && let Some(pat) = &self.filter
                    && !pat.is_empty() && !wildcard_match(pat, &name) {
                        continue;
                    }
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_secs = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let (readonly, hidden, system, archive) = read_os_attrs(&path, is_dir, &name, meta.as_ref());
            if !self.fmt_opts.show_hidden && (hidden || system) {
                continue;
            }
            let entry = FmgrEntry {
                name,
                path,
                is_dir,
                is_parent: false,
                size,
                modified_secs,
                readonly,
                hidden,
                system,
                archive,
                marked: false,
            };
            if is_dir {
                dirs.push(entry);
            } else {
                files.push(entry);
            }
        }

        // Mantieni `..` sempre in cima, poi ordina cartelle e file
        let has_parent = dirs.first().is_some_and(|e| e.is_parent);
        let dir_start = if has_parent { 1 } else { 0 };
        let sort_mode = self.sort;
        let desc = self.sort_descending;
        let cmp_entries = |a: &FmgrEntry, b: &FmgrEntry| {
            let ord = match sort_mode {
                FmgrSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                FmgrSort::Extension => {
                    let ea = a.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    let eb = b.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    ea.cmp(&eb).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                }
                FmgrSort::Size => b.size.cmp(&a.size).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                FmgrSort::Date => b.modified_secs.cmp(&a.modified_secs).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                FmgrSort::DefaultOrder => std::cmp::Ordering::Equal,
            };
            if desc && sort_mode != FmgrSort::DefaultOrder {
                ord.reverse()
            } else {
                ord
            }
        };

        self.entries.clear();
        if self.fmt_opts.dirs_first {
            if sort_mode == FmgrSort::Name && desc {
                dirs[dir_start..].sort_by_key(|a| std::cmp::Reverse(a.name.to_lowercase()));
            } else {
                dirs[dir_start..].sort_by_key(|a| a.name.to_lowercase());
            }
            if sort_mode != FmgrSort::DefaultOrder {
                files.sort_by(cmp_entries);
            }
            self.entries.extend(dirs);
            self.entries.extend(files);
        } else {
            if has_parent {
                self.entries.push(dirs.remove(0));
            }
            let mut combined = dirs;
            combined.extend(files);
            if sort_mode != FmgrSort::DefaultOrder {
                combined.sort_by(cmp_entries);
            }
            self.entries.extend(combined);
        }
        self.git = crate::git::query_dir_status(&self.dir);
        Ok(())
    }

    pub fn entry_at_row(&self, row_1: usize) -> Option<&FmgrEntry> {
        if row_1 == 0 {
            return None;
        }
        self.entries.get(row_1 - 1)
    }

    pub fn toggle_mark(&mut self, row_1: usize) -> bool {
        if let Some(e) = row_1.checked_sub(1).and_then(|i| self.entries.get_mut(i))
            && !e.is_parent {
                e.marked = !e.marked;
                return true;
            }
        false
    }

    pub fn mark_all(&mut self, mark: bool) {
        for e in &mut self.entries {
            if !e.is_parent && !e.is_dir {
                e.marked = mark;
            }
        }
    }

    pub fn invert_marks(&mut self) {
        for e in &mut self.entries {
            if !e.is_parent && !e.is_dir {
                e.marked = !e.marked;
            }
        }
    }

    pub fn marked_count(&self) -> usize {
        self.entries.iter().filter(|e| e.marked).count()
    }

    /// Restituisce gli elementi marcati, oppure l'elemento alla riga corrente (escluso `..`).
    pub fn target_entries(&self, current_row_1: usize) -> Vec<FmgrEntry> {
        let marked: Vec<FmgrEntry> = self.entries.iter().filter(|e| e.marked).cloned().collect();
        if !marked.is_empty() {
            return marked;
        }
        self.entry_at_row(current_row_1)
            .filter(|e| !e.is_parent)
            .cloned()
            .into_iter()
            .collect()
    }

    /// Copia uno o più file verso `dest` (file o cartella di destinazione).
    #[allow(dead_code)]
    pub fn copy_targets(&self, targets: &[FmgrEntry], dest: &Path) -> Result<usize> {
        let mut count = 0;
        let dest_is_dir = dest.is_dir() || targets.len() > 1;
        if dest_is_dir && !dest.exists() {
            fs::create_dir_all(dest).map_err(|e| AuroraError::Io(e.to_string()))?;
        }
        for e in targets {
            if e.is_parent {
                continue;
            }
            let target_path = if dest_is_dir {
                dest.join(&e.name)
            } else {
                dest.to_path_buf()
            };
            if e.is_dir {
                copy_dir_recursive(&e.path, &target_path)?;
            } else {
                fs::copy(&e.path, &target_path).map_err(|err| AuroraError::Io(err.to_string()))?;
            }
            count += 1;
        }
        Ok(count)
    }

    /// Moves marked/selected files & directories (cross-device copy+remove fallback).
    #[allow(dead_code)]
    pub fn move_targets(&mut self, targets: &[FmgrEntry], dest: &Path) -> Result<usize> {
        let mut count = 0;
        let dest_is_dir = dest.is_dir() || targets.len() > 1;
        if dest_is_dir && !dest.exists() {
            fs::create_dir_all(dest).map_err(|err| AuroraError::Io(err.to_string()))?;
        }
        for e in targets {
            if e.is_parent {
                continue;
            }
            let target_path = if dest_is_dir {
                dest.join(&e.name)
            } else {
                dest.to_path_buf()
            };
            if fs::rename(&e.path, &target_path).is_err() {
                if e.is_dir {
                    copy_dir_recursive(&e.path, &target_path)?;
                    fs::remove_dir_all(&e.path).map_err(|err| AuroraError::Io(err.to_string()))?;
                } else {
                    fs::copy(&e.path, &target_path).map_err(|err| AuroraError::Io(err.to_string()))?;
                    fs::remove_file(&e.path).map_err(|err| AuroraError::Io(err.to_string()))?;
                }
            }
            count += 1;
        }
        self.refresh()?;
        Ok(count)
    }

    /// Touches (updates mtime) of all selected entries (`Shift+T`).
    pub fn touch_targets(&mut self, targets: &[FmgrEntry]) -> Result<usize> {
        let mut count = 0;
        for e in targets {
            if e.is_parent || e.is_dir {
                continue;
            }
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&e.path) {
                let _ = f.set_modified(std::time::SystemTime::now());
                count += 1;
            }
        }
        self.refresh()?;
        Ok(count)
    }

    /// Removes entries from the in-memory File Manager view without deleting on disk (`Shift+L`).
    pub fn remove_entries_from_view(&mut self, row_1: usize) -> usize {
        let has_marked = self.entries.iter().any(|e| e.marked);
        let before = self.entries.len();
        if has_marked {
            self.entries.retain(|e| !e.marked);
        } else if let Some(idx) = row_1.checked_sub(1)
            && idx < self.entries.len()
            && !self.entries[idx].is_parent
        {
            self.entries.remove(idx);
        }
        before.saturating_sub(self.entries.len())
    }

    /// Computes summary status text for Row 0 right side (marked count/bytes or total files).
    pub fn status_right(&self) -> String {
        let mut marked_cnt = 0usize;
        let mut marked_bytes = 0u64;
        let mut file_cnt = 0usize;
        let mut total_bytes = 0u64;
        for e in &self.entries {
            if e.is_parent {
                continue;
            }
            if !e.is_dir {
                file_cnt += 1;
                total_bytes += e.size;
            }
            if e.marked {
                marked_cnt += 1;
                marked_bytes += e.size;
            }
        }
        let dir_sfx = if self.sort_descending && self.sort != FmgrSort::DefaultOrder {
            "↓"
        } else {
            ""
        };
        let sep = self.fmt_opts.thousand_sep;
        if marked_cnt > 0 {
            format!(
                " {marked_cnt} marked ({} B)  {file_cnt} files  Sort:{}{dir_sfx} ",
                format_size_sep(marked_bytes, sep),
                self.sort.label()
            )
        } else {
            format!(
                " {file_cnt} files ({} B)  Sort:{}{dir_sfx} ",
                format_size_sep(total_bytes, sep),
                self.sort.label()
            )
        }
    }

    /// Computes detailed statistics text for `Command -> Statistics..`.
    pub fn statistics_report(&self) -> String {
        let mut dirs = 0usize;
        let mut files = 0usize;
        let mut bytes = 0u64;
        let mut marked = 0usize;
        let mut marked_bytes = 0u64;
        for e in &self.entries {
            if e.is_parent {
                continue;
            }
            if e.is_dir {
                dirs += 1;
            } else {
                files += 1;
                bytes += e.size;
            }
            if e.marked {
                marked += 1;
                marked_bytes += e.size;
            }
        }
        let sep = self.fmt_opts.thousand_sep;
        let dir_sfx = if self.sort_descending && self.sort != FmgrSort::DefaultOrder {
            "↓"
        } else {
            ""
        };
        format!(
            "Directory: {}\nDirectories: {dirs}\nFiles: {files} ({} bytes)\nMarked: {marked} ({} bytes)\nSort: {}{dir_sfx}",
            self.dir.display(),
            format_size_sep(bytes, sep),
            format_size_sep(marked_bytes, sep),
            self.sort.label()
        )
    }

    /// Saves current FMGR entry paths to a `.fls` file list (`Save List As..`).
    pub fn save_file_list(&self, out_path: &Path) -> Result<usize> {
        let mut text = String::new();
        let mut cnt = 0usize;
        for e in &self.entries {
            if e.is_parent {
                continue;
            }
            text.push_str(&e.path.to_string_lossy());
            text.push('\n');
            cnt += 1;
        }
        fs::write(out_path, text).map_err(|e| AuroraError::Io(e.to_string()))?;
        Ok(cnt)
    }

    /// Loads arbitrary file paths from a `.fls` file list (`Open List..` / `Replace List..`).
    pub fn load_file_list(&mut self, list_path: &Path) -> Result<usize> {
        let content = fs::read_to_string(list_path).map_err(|e| AuroraError::Io(e.to_string()))?;
        self.entries.clear();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let p = PathBuf::from(trimmed);
            let meta = fs::metadata(&p).ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| trimmed.to_string());
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_secs = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let (readonly, hidden, system, archive) = read_os_attrs(&p, is_dir, &name, meta.as_ref());
            self.entries.push(FmgrEntry {
                name,
                path: p,
                is_dir,
                is_parent: false,
                size,
                modified_secs,
                readonly,
                hidden,
                system,
                archive,
                marked: false,
            });
        }
        Ok(self.entries.len())
    }

    /// Elimina file o cartelle vuote selezionate.
    pub fn delete_targets(&mut self, targets: &[FmgrEntry]) -> Result<usize> {
        let mut count = 0;
        for e in targets {
            if e.is_parent {
                continue;
            }
            if e.is_dir {
                fs::remove_dir_all(&e.path).map_err(|err| AuroraError::Io(err.to_string()))?;
            } else {
                fs::remove_file(&e.path).map_err(|err| AuroraError::Io(err.to_string()))?;
            }
            count += 1;
        }
        self.refresh()?;
        Ok(count)
    }

    /// Rinomina o sposta l'elemento specificato.
    pub fn rename_target(&mut self, entry: &FmgrEntry, new_name: &str) -> Result<PathBuf> {
        let dst = PathBuf::from(new_name);
        let full_dst = if dst.is_absolute() {
            dst
        } else {
            self.dir.join(dst)
        };
        fs::rename(&entry.path, &full_dst).map_err(|err| AuroraError::Io(err.to_string()))?;
        self.refresh()?;
        Ok(full_dst)
    }

    /// Crea una nuova sottocartella nella directory corrente.
    pub fn create_subdir(&mut self, name: &str) -> Result<PathBuf> {
        let full = self.dir.join(name);
        fs::create_dir_all(&full).map_err(|err| AuroraError::Io(err.to_string()))?;
        self.refresh()?;
        Ok(full)
    }

    /// Popola il buffer associato alla finestra File Manager usando `self.fmt_opts`
    /// (`DD-MM-YY HH:MM:SS ATTR       SIZE name\` in modalità Variable, oppure `NAME  SIZE DATE TIME ATTR` in modalità Fixed).
    pub fn populate_buffer(&self, buf: &mut Buffer) {
        self.populate_buffer_with_opts(buf, &self.fmt_opts);
    }

    /// Popola il buffer del File Manager applicando opzioni di formattazione esplicite (`FmgrFormatOptions`).
    pub fn populate_buffer_with_opts(&self, buf: &mut Buffer, opts: &FmgrFormatOptions) {
        buf.name = self.dir.to_string_lossy().to_string();
        buf.readonly = true;
        buf.lines.clear();
        if self.entries.is_empty() {
            buf.lines.push(aurora_buffer::Line::new("  <empty directory>"));
            return;
        }
        for e in &self.entries {
            let (date_str, time_str) = format_unix_datetime_opts(e.modified_secs, opts);
            let attr_str = format!(
                "{}{}{}{}",
                if e.archive { 'A' } else { '─' },
                if e.hidden { 'H' } else { '─' },
                if e.system { 'S' } else { '─' },
                if e.readonly { 'R' } else { '─' },
            );
            let mark_prefix = if e.marked { "*" } else { "" };
            let git_badge = if !e.is_parent {
                self.git.as_ref().and_then(|g| {
                    let key = if cfg!(windows) {
                        e.name.to_ascii_lowercase()
                    } else {
                        e.name.clone()
                    };
                    g.badges.get(&key).map(|b| format!("  [{b}]"))
                })
            } else {
                None
            };
            let g_sfx = git_badge.as_deref().unwrap_or("");
            let disp_name = format_entry_name(&e.name, opts.name_case);
            let name_col = if e.is_dir {
                format!("{mark_prefix}{disp_name}\\")
            } else {
                format!("{mark_prefix}{disp_name}")
            };
            let size_col = if e.is_dir {
                String::new()
            } else {
                format_size_sep(e.size, opts.thousand_sep)
            };

            let line_text = if opts.var_format {
                let mut parts: Vec<String> = Vec::with_capacity(5);
                if opts.show_date {
                    parts.push(date_str);
                }
                if opts.show_time {
                    parts.push(time_str);
                }
                if opts.show_attr {
                    parts.push(attr_str);
                }
                if opts.show_size {
                    parts.push(format!("{size_col:>10}"));
                }
                parts.push(format!("{name_col}{g_sfx}"));
                parts.join(" ")
            } else {
                // Classic Fixed-width Aurora/32 FMGR layout: filename column first, then size/date/time/attr
                let mut parts: Vec<String> = vec![format!("{name_col:<22}")];
                if opts.show_size {
                    parts.push(format!("{size_col:>10}"));
                }
                if opts.show_date {
                    parts.push(date_str);
                }
                if opts.show_time {
                    parts.push(time_str);
                }
                if opts.show_attr {
                    parts.push(attr_str);
                }
                if !g_sfx.is_empty() {
                    parts.push(g_sfx.trim().to_string());
                }
                parts.join(" ")
            };
            let mut line = aurora_buffer::Line::new(line_text);
            line.flags.marked = e.marked;
            buf.lines.push(line);
        }
        buf.changed = false;
    }
}

/// Rileva le unità / drive disponibili per la barra `<♦>  <C>  <D> ...` (`browse.png`).
pub fn detect_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut drives = Vec::new();
        for letter in b'A'..=b'Z' {
            let ch = letter as char;
            let root = format!("{ch}:\\");
            if Path::new(&root).exists() {
                drives.push(ch.to_string());
            }
        }
        if drives.is_empty() {
            drives.push("C".into());
        }
        drives
    }
    #[cfg(not(windows))]
    {
        vec!["/".into(), "~".into()]
    }
}

fn format_unix_datetime_opts(secs: u64, opts: &FmgrFormatOptions) -> (String, String) {
    let ds = opts.date_sep;
    let ts = opts.time_sep;
    let is_12h = opts.time_opt.contains("12");
    if secs == 0 {
        let t = if is_12h {
            format!("12{ts}00{ts}00a")
        } else {
            format!("00{ts}00{ts}00")
        };
        return (format!("01{ds}01{ds}00"), t);
    }
    let s = secs as i64;
    let days = s.div_euclid(86_400);
    let rem = s.rem_euclid(86_400) as u32;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = (y + if m <= 2 { 1 } else { 0 }).rem_euclid(100);
    let date_s = match opts.date_opt.to_ascii_lowercase().as_str() {
        "mdy" => format!("{m:02}{ds}{d:02}{ds}{year:02}"),
        "ymd" => format!("{year:02}{ds}{m:02}{ds}{d:02}"),
        _ => format!("{d:02}{ds}{m:02}{ds}{year:02}"),
    };
    let time_s = if is_12h {
        let (h12, ap) = if hh == 0 {
            (12, 'a')
        } else if hh < 12 {
            (hh, 'a')
        } else if hh == 12 {
            (12, 'p')
        } else {
            (hh - 12, 'p')
        };
        format!("{h12:02}{ts}{mm:02}{ts}{ss:02}{ap}")
    } else {
        format!("{hh:02}{ts}{mm:02}{ts}{ss:02}")
    };
    (date_s, time_s)
}

/// Matching wildcard case-insensitive (`*` e `?`) per il filtro File Manager.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star_p, mut star_t) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn format_size_sep(n: u64, sep: char) -> String {
    let s = n.to_string();
    if sep == '\0' {
        return s;
    }
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(sep);
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub fn clean_display_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        p
    }
}

/// Recursively copies `src` directory into `dst` with cycle protection.
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    let c_src = fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    if dst.exists() {
        let c_dst = fs::canonicalize(dst).unwrap_or_else(|_| dst.to_path_buf());
        if c_dst.starts_with(&c_src) {
            return Err(AuroraError::Io("Cannot copy a directory into itself".into()));
        }
    }
    fs::create_dir_all(dst).map_err(|e| AuroraError::Io(e.to_string()))?;
    for entry in fs::read_dir(src)
        .map_err(|e| AuroraError::Io(e.to_string()))?
        .flatten()
    {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else {
            fs::copy(&p, &target).map_err(|e| AuroraError::Io(e.to_string()))?;
        }
    }
    Ok(())
}

/// Builds a formatted Directory Tree (`Tree..`) returning `(display_line, path)` pairs up to `max_depth`.
pub fn build_directory_tree(root: &Path, max_depth: usize, max_entries: usize) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let clean = clean_display_path(fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()));
    out.push((format!("{}\\", clean.display()), clean.clone()));
    walk_tree(&clean, "", 0, max_depth, max_entries, &mut out);
    out
}

fn walk_tree(
    dir: &Path,
    prefix: &str,
    depth: usize,
    max_depth: usize,
    max_entries: usize,
    out: &mut Vec<(String, PathBuf)>,
) {
    if depth >= max_depth || out.len() >= max_entries {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut subdirs: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let n = subdirs.len();
    for (idx, sub) in subdirs.into_iter().enumerate() {
        if out.len() >= max_entries {
            break;
        }
        let last = idx + 1 == n;
        let branch = if last { "└─ " } else { "├─ " };
        let name = sub
            .file_name()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push((format!("{prefix}{branch}{name}\\"), sub.clone()));
        let child_prefix = format!("{prefix}{}", if last { "   " } else { "│  " });
        walk_tree(&sub, &child_prefix, depth + 1, max_depth, max_entries, out);
    }
}

/// Reads genuine OS file attributes `(readonly, hidden, system, archive)` — Win32 FFI on Windows.
pub fn read_os_attrs(
    path: &Path,
    is_dir: bool,
    name: &str,
    meta: Option<&fs::Metadata>,
) -> (bool, bool, bool, bool) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetFileAttributesW(lpFileName: *const u16) -> u32;
        }
        const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;
        const FILE_ATTRIBUTE_READONLY: u32 = 0x01;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x02;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x04;
        const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x20;
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attrs != INVALID_FILE_ATTRIBUTES {
            return (
                (attrs & FILE_ATTRIBUTE_READONLY) != 0,
                (attrs & FILE_ATTRIBUTE_HIDDEN) != 0,
                (attrs & FILE_ATTRIBUTE_SYSTEM) != 0,
                (attrs & FILE_ATTRIBUTE_ARCHIVE) != 0,
            );
        }
    }
    let ro = meta.is_some_and(|m| m.permissions().readonly());
    let hid = name.starts_with('.');
    (ro, hid, false, !is_dir)
}

/// Writes genuine OS file attributes (`Shift+A`, `Attributes..`) — Win32 FFI on Windows.
pub fn write_os_attrs(
    path: &Path,
    readonly: bool,
    hidden: bool,
    system: bool,
    archive: bool,
) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> i32;
        }
        let mut flags = 0u32;
        if readonly { flags |= 0x01; }
        if hidden { flags |= 0x02; }
        if system { flags |= 0x04; }
        if archive { flags |= 0x20; }
        if flags == 0 { flags = 0x80; } // FILE_ATTRIBUTE_NORMAL
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let ok = unsafe { SetFileAttributesW(wide.as_ptr(), flags) };
        if ok != 0 {
            return Ok(());
        }
    }
    let meta = fs::metadata(path).map_err(|e| AuroraError::Io(e.to_string()))?;
    let mut perms = meta.permissions();
    perms.set_readonly(readonly);
    fs::set_permissions(path, perms).map_err(|e| AuroraError::Io(e.to_string()))?;
    Ok(())
}
