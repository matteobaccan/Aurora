// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! File Manager interattivo in stile Aurora/32 (`fmgr`).
//!
//! Legge una directory reale, ordina cartelle e file (per nome, estensione o dimensione),
//! gestisce la marcatura (`Space`) e formatta le righe per il buffer `fmgr`.

use aurora_buffer::Buffer;
use aurora_core::{AuroraError, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FmgrSort {
    #[default]
    Name,
    Extension,
    Size,
}

#[derive(Debug, Clone)]
pub struct FmgrEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_parent: bool,
    pub size: u64,
    pub readonly: bool,
    pub marked: bool,
}

/// Stato di una finestra File Manager.
#[derive(Debug, Clone)]
pub struct FileManagerState {
    pub dir: PathBuf,
    pub entries: Vec<FmgrEntry>,
    pub sort: FmgrSort,
}

impl FileManagerState {
    pub fn load(dir: &Path, sort: FmgrSort) -> Result<Self> {
        let canonical = clean_display_path(fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
        let mut st = Self {
            dir: canonical,
            entries: Vec::new(),
            sort,
        };
        st.refresh()?;
        Ok(st)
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
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let readonly = meta
                .as_ref()
                .is_some_and(|m| m.permissions().readonly());
            let entry = FmgrEntry {
                name,
                path,
                is_dir,
                is_parent: false,
                size,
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
        dirs[dir_start..].sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        match self.sort {
            FmgrSort::Name => {
                files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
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
        }

        self.entries.clear();
        self.entries.extend(dirs);
        self.entries.extend(files);
        Ok(())
    }

    pub fn entry_at_row(&self, row_1: usize) -> Option<&FmgrEntry> {
        if row_1 == 0 {
            return None;
        }
        self.entries.get(row_1 - 1)
    }

    pub fn toggle_mark(&mut self, row_1: usize) -> bool {
        if let Some(e) = row_1.checked_sub(1).and_then(|i| self.entries.get_mut(i)) {
            if !e.is_parent {
                e.marked = !e.marked;
                return true;
            }
        }
        false
    }

    pub fn marked_count(&self) -> usize {
        self.entries.iter().filter(|e| e.marked).count()
    }

    /// Popola il buffer associato alla finestra File Manager con le righe formattate in stile Aurora.
    pub fn populate_buffer(&self, buf: &mut Buffer) {
        buf.name = self.dir.to_string_lossy().to_string();
        buf.readonly = true;
        buf.lines.clear();
        if self.entries.is_empty() {
            buf.lines.push(aurora_buffer::Line::new("  <empty directory>"));
            return;
        }
        for e in &self.entries {
            let mark_ch = if e.marked { '*' } else { ' ' };
            let attr_str = format!(
                "{}{}",
                if e.is_dir { 'D' } else { '.' },
                if e.readonly { 'R' } else { '.' }
            );
            let line_text = if e.is_dir {
                format!("{mark_ch} {:<36} {:>12}   {attr_str}", format!("[{}]", e.name), "<DIR>")
            } else {
                format!("{mark_ch} {:<36} {:>12}   {attr_str}", e.name, format_size(e.size))
            };
            let mut line = aurora_buffer::Line::new(line_text);
            line.flags.marked = e.marked;
            buf.lines.push(line);
        }
        buf.changed = false;
    }
}

fn format_size(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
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
