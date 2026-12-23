// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Binario principale `aurora` — editor console multipiattaforma compatibile con Aurora/32 v3.3.
//!
//! - Avviato senza argomenti apre il **File Manager** nella cartella corrente (stile classico Aurora).
//! - Avviato con file apre direttamente le finestre **Edit** con syntax highlighting.
//! - Supporta anche `--bootpath DIR`, `-x MACRO.AML`, `--eval EXPR`, `--preview`.

mod app;
mod fmgr;

use app::{AuroraApp, TuiHost};
#[cfg(test)]
use app::{ch_key, key};
use aurora_aml::{AmlValue, AmlVm};
use aurora_lib::EMBEDDED_LIB_AML;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!(
            "Aurora-RS {} (Aurora/32 v3.3 compatible rewrite)",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut bootpath = detect_bootpath(&cwd);
    let mut macro_file: Option<PathBuf> = None;
    let mut eval_code: Option<String> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut render_preview = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bootpath" if i + 1 < args.len() => {
                bootpath = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "-x" if i + 1 < args.len() => {
                macro_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--eval" if i + 1 < args.len() => {
                eval_code = Some(args[i + 1].clone());
                i += 2;
            }
            "--preview" => {
                render_preview = true;
                i += 1;
            }
            other => {
                files.push(PathBuf::from(other));
                i += 1;
            }
        }
    }

    // Modalità batch: `-x MACRO.AML` o `--eval EXPR`
    if macro_file.is_some() || eval_code.is_some() {
        let mut vm = AmlVm::new(&bootpath);
        vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
        let mut host = TuiHost::new(80, 24);
        if let Err(e) = vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host) {
            eprintln!("Errore lib.aml: {e}");
            std::process::exit(1);
        }
        if let Some(mf) = macro_file {
            if let Err(e) = vm.eval_file(&mf, &mut host) {
                eprintln!("Errore {}: {e}", mf.display());
                std::process::exit(1);
            }
        } else if let Some(code) = eval_code {
            match vm.eval_source("<cli>", &code, &mut host) {
                Ok(val) => {
                    if !matches!(val, AmlValue::Null) {
                        println!("{val}");
                    }
                }
                Err(e) => {
                    eprintln!("Errore eval: {e}");
                    std::process::exit(1);
                }
            }
        }
        for msg in &host.messages {
            println!("[aurora] {msg}");
        }
        return;
    }

    // Modalità interattiva o `--preview` (senza file -> parte nel File Manager!)
    let mut app = match AuroraApp::boot(&bootpath, &cwd, &files, 100, 30) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Errore avvio Aurora-RS: {e}");
            std::process::exit(1);
        }
    };

    if render_preview {
        app.render();
        for line in app.host.screen.snapshot_text() {
            println!("{line}");
        }
        return;
    }

    if let Err(e) = app.run_interactive() {
        eprintln!("Errore terminale interattivo: {e}");
        std::process::exit(1);
    }
}

/// Rileva automaticamente la cartella `bootpath` (cercando `MAIN.AML` accanto all'exe o in `cwd`/parent).
fn detect_bootpath(cwd: &PathBuf) -> PathBuf {
    if cwd.join("MAIN.AML").exists() {
        return cwd.clone();
    }
    if let Some(parent) = cwd.parent() {
        if parent.join("MAIN.AML").exists() {
            return parent.to_path_buf();
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("MAIN.AML").exists() {
                return dir.to_path_buf();
            }
        }
    }
    cwd.clone()
}

fn print_usage() {
    println!("Aurora-RS {} — The Aurora Editor/32 v3.3 rewrite in Rust", env!("CARGO_PKG_VERSION"));
    println!("Uso: aurora [--bootpath DIR] [-x MACRO.AML] [--eval EXPR] [--preview] [FILES/DIRS...]");
    println!("  Senza argomenti apre il File Manager nella cartella corrente.");
    println!("  Tasti rapidi: F10=Menu  F3=Salva  F4=File Manager  Ctrl+F=Cerca  Ctrl+U=Undo  Alt+Q=Chiudi  Alt+X=Esci");
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::palette_slot;
    use aurora_tui::WindowKind;
    use std::path::Path;

    #[test]
    fn interactive_session_starts_in_file_manager_opens_file_edits_uses_menu_and_returns() {
        // Crea una cartella temporanea reale con sottocartella e file C
        let tmp = std::env::temp_dir().join("aurora_rs_e2e_fmgr_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        let file_a = tmp.join("alpha.c");
        std::fs::write(&file_a, "int main() {\n    return 0;\n}\n").unwrap();

        let boot = if Path::new(r"D:\a\MAIN.AML").exists() {
            PathBuf::from(r"D:\a")
        } else {
            tmp.clone()
        };

        // 1. Avvio SENZA file -> parte automaticamente nel File Manager (sfondo verde FMGR_TEXT)!
        let mut app = AuroraApp::boot(&boot, &tmp, &[], 90, 26).unwrap();
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        app.render();

        let snap_fmgr = app.host.screen.snapshot_text();
        assert!(snap_fmgr[0].contains("File Manager:"));
        // Verifica colori File Manager esatti da COLOR.AML (riga cursore slot 32: black on brightgreen)
        let cr = app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().client_rect();
        assert_eq!(
            app.host.screen.get_cell(cr.x1 as u16, cr.y1 as u16).unwrap().attr,
            app.host.wm.palette.get(palette_slot::FMGR_CURSOR_LINE)
        );
        // Barra menu FmgrMen visibile (se MAIN.AML presente)
        if boot.join("MENU.AML").exists() {
            assert!(snap_fmgr[1].contains("Mark") && snap_fmgr[1].contains("Command"));
        }

        // 2. Naviga in `[sub]` (riga 2) con <down>+<enter>, poi torna indietro con <backspace>!
        app.handle_event(key("<down>"));
        app.handle_event(key("<enter>"));
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        assert!(app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().title.ends_with("sub"));
        app.handle_event(key("<backspace>"));

        // 3. Vai su `alpha.c` (riga 3), testa marcatura con Space, poi premi <enter> -> apre Edit con syntax `xc`!
        app.handle_event(key("<down>"));
        app.handle_event(key("<down>"));
        app.handle_event(ch_key(' '));
        assert!(app.status_hint.starts_with("1 marked"));
        app.handle_event(key("<enter>"));
        assert_eq!(app.active_window_kind(), Some(WindowKind::Edit));
        assert!(app.vm.buffers.current().unwrap().name.ends_with("alpha.c"));

        app.render();
        let snap_edit = app.host.screen.snapshot_text();
        assert!(snap_edit[0].contains("alpha.c"));
        if boot.join("MENU.AML").exists() {
            assert!(snap_edit[1].contains("File") && snap_edit[1].contains("Block"));
        }
        // Verifica colore testo edit da COLOR.AML (riga cursore slot 4: yellow on blue)
        let ecr = app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().client_rect();
        assert_eq!(
            app.host.screen.get_cell((ecr.x2 - 1) as u16, ecr.y1 as u16).unwrap().attr,
            app.host.wm.palette.get(palette_slot::EDIT_CURSOR_LINE)
        );

        // 3. Modifica il file (inserisce `// ` a inizio riga 1), salva con <f3>, verifica su disco!
        app.handle_event(ch_key('/'));
        app.handle_event(ch_key('/'));
        app.handle_event(ch_key(' '));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "// int main() {");
        app.handle_event(key("<f3>"));
        let saved_disk = std::fs::read_to_string(&file_a).unwrap();
        assert!(saved_disk.starts_with("// int main() {"));

        // 4. Undo con <ctrl u> e Redo con <ctrl r>
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "//int main() {");
        app.handle_event(key("<ctrl r>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "// int main() {");

        // 5. Apri menu reale da MENU.AML con <f10>, verifica pulldown `editFile` e chiudi con <esc>
        if boot.join("MENU.AML").exists() {
            app.handle_event(key("<f10>"));
            app.render();
            let snap_menu = app.host.screen.snapshot_text();
            assert!(snap_menu.iter().any(|l| l.contains("New") && l.contains("<ctrl n>")));
            app.handle_event(key("<esc>"));
            assert!(app.host.wm.active_menu.is_none());
        }

        // 6. Chiudi finestra Edit con <alt q> -> ritorna esattamente al File Manager!
        app.handle_event(key("<alt q>"));
        assert!(!app.should_quit);
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));

        // 7. Esci con <alt x>
        app.handle_event(key("<alt x>"));
        assert!(app.should_quit);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cli_end_to_end_main_aml_palette_and_fmgr_preview() {
        let main_aml = Path::new(r"D:\a\MAIN.AML");
        if !main_aml.exists() {
            return;
        }
        let mut app = AuroraApp::boot(Path::new(r"D:\a"), Path::new(r"D:\a"), &[], 90, 24).unwrap();
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        app.render();
        let snap = app.host.screen.snapshot_text();
        assert!(snap[0].contains("File Manager:"));
        assert!(snap.iter().any(|l| l.contains("MAIN.AML") || l.contains("[DOC]")));
    }
}
