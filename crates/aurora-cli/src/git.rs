// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Optional zero-dependency Git integration powered by the `git` CLI when available.
//!
//! Silently returns `None` if `git` is not installed or the directory is not a Git repository.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

/// Git metadata for a directory shown in the File Manager.
#[derive(Debug, Clone, Default)]
pub struct GitDirStatus {
    pub branch: String,
    /// Map of immediate child filename (lowercase on Windows) -> compact status badge (`M`, `A`, `?`, `D`, `R`).
    pub badges: HashMap<String, String>,
}

/// Queries the current branch and compact file badges for `dir` using `git`.
pub fn query_dir_status(dir: &Path) -> Option<GitDirStatus> {
    let branch_out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()?;
    if !branch_out.status.success() {
        return None;
    }
    let branch = String::from_utf8_lossy(&branch_out.stdout).trim().to_string();
    if branch.is_empty() {
        return None;
    }

    let mut badges = HashMap::new();
    if let Ok(st_out) = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["status", "--porcelain=v1", "--untracked-files=normal", "."])
        .output()
        && st_out.status.success()
    {
        let root_out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok();
        let repo_root = root_out
            .filter(|o| o.status.success())
            .map(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()).to_path_buf());
        let rel_prefix = repo_root
            .as_ref()
            .and_then(|r| {
                let canon_d = std::fs::canonicalize(dir).ok()?;
                let canon_r = std::fs::canonicalize(r).ok()?;
                canon_d.strip_prefix(&canon_r).ok().map(|p| {
                    let s = p.to_string_lossy().replace('\\', "/");
                    if s.is_empty() {
                        String::new()
                    } else {
                        format!("{s}/")
                    }
                })
            })
            .unwrap_or_default();

        let text = String::from_utf8_lossy(&st_out.stdout);
        for line in text.lines() {
            if line.len() < 4 {
                continue;
            }
            let xy = &line[0..2];
            let raw_path = line[3..].trim().trim_matches('"');
            let path_part = raw_path
                .split(" -> ")
                .last()
                .unwrap_or(raw_path)
                .replace('\\', "/");
            let local = if !rel_prefix.is_empty() {
                path_part.strip_prefix(&rel_prefix).unwrap_or(&path_part)
            } else {
                &path_part
            };
            let first_comp = local.split('/').next().unwrap_or("");
            if first_comp.is_empty() {
                continue;
            }
            let badge = if xy == "??" {
                "?"
            } else if xy.contains('D') {
                "D"
            } else if xy.contains('R') {
                "R"
            } else if xy.contains('A') {
                "A"
            } else if xy.contains('M') {
                "M"
            } else {
                "*"
            };
            let key = if cfg!(windows) {
                first_comp.to_ascii_lowercase()
            } else {
                first_comp.to_string()
            };
            badges.entry(key).or_insert_with(|| badge.to_string());
        }
    }

    Some(GitDirStatus { branch, badges })
}

/// Runs `git diff` (falling back to `git diff --cached` if working tree is clean) for `file`.
pub fn git_diff_file(file: &Path) -> Result<String, String> {
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .arg("diff")
        .arg("--")
        .arg(file)
        .output()
        .map_err(|e| format!("git not available: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty()
        && let Ok(staged) = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["diff", "--cached", "--"])
            .arg(file)
            .output()
        && staged.status.success()
    {
        text = String::from_utf8_lossy(&staged.stdout).into_owned();
    }
    if text.trim().is_empty() {
        Ok(format!("(No uncommitted git diff for {})", file.display()))
    } else {
        Ok(text)
    }
}

/// Runs `git blame --date=short` for `file`.
pub fn git_blame_file(file: &Path) -> Result<String, String> {
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["blame", "--date=short", "--"])
        .arg(file)
        .output()
        .map_err(|e| format!("git not available: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
