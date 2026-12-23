// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Build script that embeds `assets/aurora.ico` and `VERSIONINFO` metadata into
//! the Windows `aurora.exe` binary using Windows SDK `rc.exe` with zero external crates.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=aurora.rc");
    println!("cargo:rerun-if-changed=../../assets/aurora.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_file = manifest_dir.join("aurora.rc");
    let ico_file = manifest_dir.join("../../assets/aurora.ico");
    if !rc_file.is_file() || !ico_file.is_file() {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_file = out_dir.join("aurora.res");

    if let Some(rc_exe) = find_windows_rc() {
        let status = Command::new(&rc_exe)
            .current_dir(&manifest_dir)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_file)
            .arg(&rc_file)
            .status();
        if matches!(status, Ok(s) if s.success()) && res_file.is_file() {
            println!("cargo:rustc-link-arg-bin=aurora={}", res_file.display());
        } else {
            println!("cargo:warning=rc.exe failed to compile aurora.rc; building without embedded icon");
        }
    } else {
        println!("cargo:warning=rc.exe not found; building Windows binary without embedded icon");
    }
}

fn find_windows_rc() -> Option<PathBuf> {
    if let Ok(p) = env::var("RC_EXE") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    // 1. Try `rc.exe` on PATH
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    // 2. Auto-detect latest installed Windows Kits 10 SDK
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_bin) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
