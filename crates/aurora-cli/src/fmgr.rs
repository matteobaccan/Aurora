// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! File Manager interattivo in stile Aurora/32 (`fmgr`).
//!
//! Legge una directory reale, ordina cartelle e file (per nome, estensione, dimensione o data),
//! gestisce filtro glob, marcatura singola/multipla (`Space`/`Ins`/`Alt+A`/`Alt+U`) e operazioni
//! batch su file/directory (copia, rinomina/sposta, elimina, crea cartella).

use aurora_buffer::Buffer;
use aurora_core::{AuroraError, Result};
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
}

impl FmgrSort {
    pub fn next(self) -> Self {
        match self {
            Self::Name => Self::Extension,
            Self::Extension => Self::Size,
            Self::Size => Self::Date,
            Self::Date => Self::Name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Extension => "Ext",
            Self::Size => "Size",
            Self::Date => "Date",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FmgrEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_parent: bool,
    pub size: u64,
    pub modified_secs: u64,
    pub readonly: bool,
    pub marked: bool,
}

/// Stato di una finestra File Manager.
#[derive(Debug, Clone)]
pub struct FileManagerState {
    pub dir: PathBuf,
    pub entries: Vec<FmgrEntry>,
    pub sort: FmgrSort,
    pub filter: Option<String>,
    pub git: Option<crate::git::GitDirStatus>,
}

impl FileManagerState {
    pub fn load(dir: &Path, sort: FmgrSort) -> Result<Self> {
        let canonical = clean_display_path(fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
        let mut st = Self {
            dir: canonical,
            entries: Vec::new(),
            sort,
            filter: None,
            git: None,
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
            let readonly = meta
                .as_ref()
                .is_some_and(|m| m.permissions().readonly());
            let entry = FmgrEntry {
                name,
                path,
                is_dir,
                is_parent: false,
                size,
                modified_secs,
                readonly,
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
        dirs[dir_start..].sort_by_key(|a| a.name.to_lowercase());

        match self.sort {
            FmgrSort::Name => {
                files.sort_by_key(|a| a.name.to_lowercase());
            }
            FmgrSort::Extension => {
                files.sort_by(|a, b| {
                    let ea = a.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    let eb = b.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    ea.cmp(&eb).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
            }
            FmgrSort::Size => {
                files.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            }
            FmgrSort::Date => {
                files.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            }
        }

        self.entries.clear();
        self.entries.extend(dirs);
        self.entries.extend(files);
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
    pub fn copy_targets(&self, targets: &[FmgrEntry], dest: &Path) -> Result<usize> {
        let mut count = 0;
        let dest_is_dir = dest.is_dir() || targets.len() > 1;
        if dest_is_dir && !dest.exists() {
            fs::create_dir_all(dest).map_err(|e| AuroraError::Io(e.to_string()))?;
        }
        for e in targets {
            if e.is_dir {
                continue;
            }
            let target_path = if dest_is_dir {
                dest.join(&e.name)
            } else {
                dest.to_path_buf()
            };
            fs::copy(&e.path, &target_path).map_err(|err| AuroraError::Io(err.to_string()))?;
            count += 1;
        }
        Ok(count)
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

    /// Popola il buffer associato alla finestra File Manager con le righe formattate 1-a-1 come `browse.png`:
    /// `DD-MM-YY HH:MM:SS ATTR       SIZE name\`
    pub fn populate_buffer(&self, buf: &mut Buffer) {
        buf.name = self.dir.to_string_lossy().to_string();
        buf.readonly = true;
        buf.lines.clear();
        if self.entries.is_empty() {
            buf.lines.push(aurora_buffer::Line::new("  <empty directory>"));
            return;
        }
        for e in &self.entries {
            let (date_str, time_str) = format_unix_datetime(e.modified_secs);
            let is_hidden = !e.is_parent && e.name.starts_with('.');
            let attr_str = format!(
                "{}{}{}{}",
                if !e.is_dir { 'A' } else { '─' },
                if is_hidden { 'H' } else { '─' },
                '─',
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
            let line_text = if e.is_dir {
                format!(
                    "{date_str} {time_str} {attr_str} {:>10} {mark_prefix}{}\\{g_sfx}",
                    "", e.name
                )
            } else {
                format!(
                    "{date_str} {time_str} {attr_str} {:>10} {mark_prefix}{}{g_sfx}",
                    format_size(e.size),
                    e.name
                )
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

fn format_unix_datetime(secs: u64) -> (String, String) {
    if secs == 0 {
        return ("01-01-00".into(), "00:00:00".into());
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
    (format!("{d:02}-{m:02}-{year:02}"), format!("{hh:02}:{mm:02}:{ss:02}"))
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

fn format_size(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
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
