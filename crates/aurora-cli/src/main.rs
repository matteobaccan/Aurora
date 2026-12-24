// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Binario principale `aurora` — editor console multipiattaforma compatibile con Aurora/32 v3.3.
//!
//! - Avviato senza argomenti apre il **File Manager** nella cartella corrente (stile classico Aurora).
//! - Avviato con file (anche `file:line`) apre direttamente le finestre **Edit** con syntax highlighting.
//! - Supporta tutte le opzioni CLI documentate:
//!   `--aml-dir`/`--bootpath`, `--run`/`-x`, `--eval`/`-c`, `--boot`, `--parse`, `--parse-dir`,
//!   `--palette`, `--render`/`--preview`, `--desk`/`-p`, `-h`/`--help`, `-v`/`--version`.

mod app;
mod extras;
mod fmgr;
mod git;
mod help;
mod linedraw;

use app::{AuroraApp, TuiHost};
#[cfg(test)]
use app::{ch_key, key};
use aurora_aml::{AmlValue, AmlVm, parse_bytes};
use aurora_core::PALETTE_LEN;
use aurora_lib::EMBEDDED_LIB_AML;
use std::path::{Path, PathBuf};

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
    let mut boot_dir: Option<PathBuf> = None;
    let mut parse_file: Option<PathBuf> = None;
    let mut parse_dir: Option<PathBuf> = None;
    let mut palette_file: Option<PathBuf> = None;
    let mut desk_file: Option<PathBuf> = None;
    let mut diff_pair: Option<(PathBuf, PathBuf)> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut render_preview = false;
    let mut render_ansi = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bootpath" | "--aml-dir" if i + 1 < args.len() => {
                bootpath = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "-x" | "--run" if i + 1 < args.len() => {
                macro_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--eval" | "-c" if i + 1 < args.len() => {
                eval_code = Some(args[i + 1].clone());
                i += 2;
            }
            "--boot" if i + 1 < args.len() => {
                boot_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--parse" if i + 1 < args.len() => {
                parse_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--parse-dir" if i + 1 < args.len() => {
                parse_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--palette" if i + 1 < args.len() => {
                palette_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--desk" | "-p" if i + 1 < args.len() => {
                desk_file = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--diff" if i + 2 < args.len() => {
                diff_pair = Some((PathBuf::from(&args[i + 1]), PathBuf::from(&args[i + 2])));
                i += 3;
            }
            "--preview" => {
                render_preview = true;
                i += 1;
            }
            "--render" => {
                render_preview = true;
                render_ansi = true;
                if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    files.push(PathBuf::from(&args[i + 1]));
                    i += 2;
                } else {
                    i += 1;
                }
            }
            other => {
                files.push(PathBuf::from(other));
                i += 1;
            }
        }
    }

    // 1. `--parse <file.aml>`
    if let Some(pf) = parse_file {
        match cmd_parse_file(&pf) {
            Ok(stmts) => {
                println!("OK: {} ({stmts} top-level statements)", pf.display());
            }
            Err(e) => {
                eprintln!("PARSE ERROR in {}: {e}", pf.display());
                std::process::exit(1);
            }
        }
        return;
    }

    // 2. `--parse-dir <dir>`
    if let Some(pd) = parse_dir {
        let (ok, fail) = cmd_parse_dir(&pd);
        println!("Parsed {} AML file(s): {ok} OK, {fail} failed", ok + fail);
        if fail > 0 {
            std::process::exit(1);
        }
        return;
    }

    // 3. `--palette <color.aml>`
    if let Some(cf) = palette_file {
        if let Err(e) = cmd_inspect_palette(&cf, &bootpath) {
            eprintln!("Palette error: {e}");
            std::process::exit(1);
        }
        return;
    }

    // 4. `--boot <dir>`
    if let Some(bd) = boot_dir {
        if let Err(e) = cmd_boot_summary(&bd) {
            eprintln!("Boot error: {e}");
            std::process::exit(1);
        }
        return;
    }

    // 5. Modalità batch: `--run`/`-x MACRO.AML` o `--eval`/`-c EXPR`
    if macro_file.is_some() || eval_code.is_some() {
        let mut vm = AmlVm::new(&bootpath);
        vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
        let mut host = TuiHost::new(80, 24);
        if let Err(e) = vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host) {
            eprintln!("Error loading lib.aml: {e}");
            std::process::exit(1);
        }
        if let Some(mf) = macro_file {
            match vm.eval_file(&mf, &mut host) {
                Ok(val) => {
                    if !matches!(val, AmlValue::Null) {
                        println!("{val}");
                    }
                }
                Err(e) => {
                    eprintln!("Error in {}: {e}", mf.display());
                    std::process::exit(1);
                }
            }
        } else if let Some(code) = eval_code {
            match vm.eval_source("<cli>", &code, &mut host) {
                Ok(val) => {
                    if !matches!(val, AmlValue::Null) {
                        println!("{val}");
                    }
                }
                Err(e) => {
                    eprintln!("Eval error: {e}");
                    std::process::exit(1);
                }
            }
        }
        for msg in &host.messages {
            println!("[aurora] {msg}");
        }
        return;
    }

    // 6. Modalità interattiva o `--render` / `--preview`
    let mut app = match AuroraApp::boot(&bootpath, &cwd, &files, 100, 30) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Aurora-RS boot error: {e}");
            std::process::exit(1);
        }
    };

    if let Some(df) = desk_file {
        let _ = app.load_desktop(&df);
    }

    if let Some((left, right)) = diff_pair
        && let Err(e) = app.open_diff_files(&left, &right)
    {
        eprintln!("Diff error: {e}");
        std::process::exit(1);
    }

    if render_preview {
        app.render();
        if render_ansi {
            print_ansi_screen(&app.host.screen);
        } else {
            for line in app.host.screen.snapshot_text() {
                println!("{line}");
            }
        }
        return;
    }

    if let Err(e) = app.run_interactive() {
        eprintln!("Interactive terminal error: {e}");
        std::process::exit(1);
    }
}

pub fn cmd_parse_file(path: &Path) -> aurora_core::Result<usize> {
    let bytes = std::fs::read(path).map_err(|e| aurora_core::AuroraError::Io(e.to_string()))?;
    let prog = parse_bytes(&path.to_string_lossy(), &bytes)?;
    Ok(prog.stmts.len())
}

pub fn cmd_parse_dir(dir: &Path) -> (usize, usize) {
    let mut aml_files = Vec::new();
    collect_aml_files(dir, &mut aml_files);
    aml_files.sort();
    let mut ok = 0;
    let mut fail = 0;
    for f in aml_files {
        match cmd_parse_file(&f) {
            Ok(_) => ok += 1,
            Err(e) => {
                eprintln!("FAIL {}: {e}", f.display());
                fail += 1;
            }
        }
    }
    (ok, fail)
}

fn collect_aml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !matches!(name, ".git" | "target" | "node_modules") {
                collect_aml_files(&p, out);
            }
        } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("aml")) {
            out.push(p);
        }
    }
}

pub fn cmd_inspect_palette(color_aml: &Path, fallback_boot: &Path) -> aurora_core::Result<()> {
    let boot = color_aml.parent().unwrap_or(fallback_boot);
    let mut vm = AmlVm::new(boot);
    vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
    let mut host = TuiHost::new(80, 24);
    vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host)?;
    let def_aml = boot.join("DEFINE.AML");
    if def_aml.is_file() {
        let _ = vm.eval_file(&def_aml, &mut host);
    }
    vm.eval_file(color_aml, &mut host)?;
    println!("Aurora-RS Palette ({}) — {} VGA slots:", color_aml.display(), PALETTE_LEN);
    for slot in 1..=PALETTE_LEN {
        let attr = vm.palette.get(slot);
        println!("  slot {:2}: 0x{:02X} (fg={:2}, bg={:2})", slot, attr.0, attr.fg(), attr.bg());
    }
    Ok(())
}

pub fn cmd_boot_summary(dir: &Path) -> aurora_core::Result<()> {
    let mut vm = AmlVm::new(dir);
    vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
    let mut host = TuiHost::new(80, 24);
    vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host)?;
    let main_aml = dir.join("MAIN.AML");
    if main_aml.is_file() {
        vm.eval_file(&main_aml, &mut host)?;
        let _ = vm.invoke_on_object("edit", "EditMen", vec![], &mut host);
        let _ = vm.invoke_on_object("fmgr", "FmgrMen", vec![], &mut host);
    }
    let menu_count: usize = vm.objects.values().map(|o| o.menus.len()).sum();
    let bar_count: usize = vm.objects.values().map(|o| o.menubars.len()).sum();
    let fn_count: usize = vm.objects.values().map(|o| o.funcs.len()).sum();
    println!("Aurora-RS boot summary ({}):", dir.display());
    println!("  Objects  : {}", vm.objects.len());
    println!("  Functions: {fn_count}");
    println!("  Menus    : {menu_count} (menubars: {bar_count})");
    println!("  Palette  : {} slots loaded", PALETTE_LEN);
    Ok(())
}

fn print_ansi_screen(screen: &aurora_tui::VirtualScreen) {
    for y in 0..screen.height {
        let mut last_attr = None;
        for x in 0..screen.width {
            if let Some(cell) = screen.get_cell(x, y) {
                if last_attr != Some(cell.attr) {
                    print!("{}", aurora_tui::vga_attr_to_truecolor_sgr(cell.attr));
                    last_attr = Some(cell.attr);
                }
                print!("{}", cell.ch);
            }
        }
        println!("\x1b[0m");
    }
}

/// Rileva automaticamente la cartella `bootpath` (cercando `MAIN.AML` accanto all'exe o in `cwd`/parent).
fn detect_bootpath(cwd: &Path) -> PathBuf {
    if cwd.join("MAIN.AML").exists() {
        return cwd.to_path_buf();
    }
    if let Some(parent) = cwd.parent()
        && parent.join("MAIN.AML").exists() {
            return parent.to_path_buf();
        }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
            && dir.join("MAIN.AML").exists() {
                return dir.to_path_buf();
            }
    cwd.to_path_buf()
}

fn print_usage() {
    println!("Aurora-RS {} — The Aurora Editor/32 v3.3 rewrite in Rust", env!("CARGO_PKG_VERSION"));
    println!("Usage: aurora [OPTIONS] [FILES/DIRS...]");
    println!();
    println!("Interactive modes:");
    println!("  aurora                        Launch interactive File Manager in current directory");
    println!("  aurora <dir>                  Launch interactive File Manager in <dir>");
    println!("  aurora <file[:line]> [...]    Open one or more files in MDI Edit windows");
    println!("  --aml-dir, --bootpath <dir>   Load MAIN.AML, MENU.AML, COLOR.AML, SYNTAX.AML from <dir>");
    println!("  --desk, -p <file.dsk|prj>     Restore windows from a desktop or project file");
    println!("  --diff <file1> <file2>        Launch synchronized side-by-side Diff view");
    println!();
    println!("Utility / batch flags:");
    println!("  --run, -x <script.aml>        Compile and execute an AML script");
    println!("  --eval, -c <expr>             Evaluate an AML expression");
    println!("  --boot <dir>                  Boot an Aurora/32 config directory and print summary");
    println!("  --parse <file.aml>            Parse-check a single .AML file");
    println!("  --parse-dir <dir>             Recursively parse-check all .AML files in <dir>");
    println!("  --palette <color.aml>         Inspect all 74 VGA slots of a COLOR.AML file");
    println!("  --render [file]               Dump an ANSI TrueColor TUI frame and exit");
    println!("  --preview [file]              Dump a plain-text TUI snapshot and exit");
    println!("  -h, --help                    Show this help message");
    println!("  -v, --version                 Show version information");
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::palette_slot;
    use aurora_tui::WindowKind;
    use std::path::Path;

    #[test]
    fn interactive_session_starts_in_file_manager_opens_file_edits_uses_menu_and_returns() {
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

        // 1. Avvio SENZA file -> parte automaticamente nel File Manager massimizzato (exact match browse.png!)
        let mut app = AuroraApp::boot(&boot, &tmp, &[], 90, 26).unwrap();
        app.host.use_os_clipboard = false;
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        app.render();

        let snap_fmgr = app.host.screen.snapshot_text();
        assert!(snap_fmgr[0].contains("*.*"), "Row 0 should match browse.png: {}", snap_fmgr[0]);
        assert!(snap_fmgr[1].contains("Mark") && snap_fmgr[1].contains("Command"));
        assert!(snap_fmgr[2].contains("<♦>"), "Row 2 should show drive bar: {}", snap_fmgr[2]);
        let cr = app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().client_rect();
        assert_eq!(
            app.host.screen.get_cell(cr.x1 as u16, cr.y1 as u16).unwrap().attr,
            app.host.wm.palette.get(palette_slot::FMGR_CURSOR_LINE)
        );

        // 2. Naviga in `sub\` con <down>+<enter>, poi torna indietro con <backspace>!
        app.handle_event(key("<down>"));
        app.handle_event(key("<enter>"));
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        assert!(app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().title.contains("sub"));
        app.handle_event(key("<backspace>"));

        // 3. Vai su `alpha.c`, testa marcatura con Space, poi premi <enter> -> apre Edit con syntax `xc`!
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
        // Exact match with edit.png: Row 0 has C, L, of, ▼!
        assert!(snap_edit[0].contains("C 1") && snap_edit[0].contains("L 1") && snap_edit[0].contains("of "));
        let ecr = app.host.wm.get(app.host.wm.top_window().unwrap()).unwrap().client_rect();
        assert_eq!(
            app.host.screen.get_cell((ecr.x2 - 1) as u16, ecr.y1 as u16).unwrap().attr,
            app.host.wm.palette.get(palette_slot::EDIT_CURSOR_LINE)
        );

        // 4. Modifica il file, salva con <f3>, verifica su disco!
        app.handle_event(ch_key('/'));
        app.handle_event(ch_key('/'));
        app.handle_event(ch_key(' '));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "// int main() {");
        app.handle_event(key("<f3>"));
        let saved_disk = std::fs::read_to_string(&file_a).unwrap();
        assert!(saved_disk.starts_with("// int main() {"));

        // 5. Undo (<ctrl u>) e Redo (<ctrl y>, exact KBD.AML!)
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "//int main() {");
        app.handle_event(key("<ctrl y>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "// int main() {");

        // 5b. Ctrl+Right / Ctrl+Left moves 5 chars right / 5 chars left inside editor!
        app.handle_event(key("<home>"));
        app.handle_event(key("<ctrl right>"));
        assert_eq!(app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.col, 6);
        app.handle_event(key("<ctrl left>"));
        assert_eq!(app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.col, 1);

        // 5c. Two-press marking (`<alt l>` and `<alt b>`): 1st press opens, 2nd press closes!
        app.handle_event(key("<alt l>")); // 1st press at row 1 -> open
        assert!(app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap().extending);
        app.handle_event(key("<down>")); // row 2 -> extends
        assert_eq!(app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap().bottom(), 2);
        app.handle_event(key("<alt l>")); // 2nd press at row 2 -> CLOSES mark!
        assert!(!app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap().extending);
        app.handle_event(key("<down>")); // move to row 3 -> closed mark MUST stay rows 1..=2!
        let m_closed = app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap();
        assert_eq!((m_closed.top(), m_closed.bottom()), (1, 2));
        app.handle_event(key("<alt u>")); // unmark
        // Same for column mark `<alt b>`
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt b>")); // 1st press at (1,1)
        app.handle_event(key("<down>"));
        app.handle_event(key("<ctrl right>")); // col 6
        app.handle_event(key("<alt b>")); // 2nd press -> CLOSES column mark (1..=2, 1..=6)
        assert!(!app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap().extending);
        app.handle_event(key("<down>"));
        app.handle_event(key("<right>"));
        let mc = app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap();
        assert_eq!((mc.top(), mc.bottom(), mc.left(), mc.right()), (1, 2, 1, 6));
        app.handle_event(key("<alt u>")); // unmark
        app.handle_event(key("<ctrl pgup>"));

        // 6. Apri menu con <f10> (o <esc> come KBD.AML) -> mostra menubar `EditMen` + pulldown `editFile`!
        app.handle_event(key("<f10>"));
        app.render();
        let snap_menu = app.host.screen.snapshot_text();
        assert!(snap_menu[1].contains("File") && snap_menu[1].contains("Block"));
        assert!(snap_menu.iter().any(|l| l.contains("New") && l.contains("<ctrl n>")));
        app.handle_event(key("<esc>"));
        assert!(app.host.wm.active_menu.is_none());

        // 7. Test Prompt dialog (`<alt e>`, exact match alt+e.png: 7 rows + unbroken bottom border + Up/Down history!)
        app.handle_event(key("<alt e>"));
        app.render();
        let snap_prompt = app.host.screen.snapshot_text();
        assert!(snap_prompt.iter().any(|l| l.contains("Prompt")));
        assert!(snap_prompt.iter().any(|l| l.contains("[file/ibcenz] Open:")));
        assert!(snap_prompt.iter().any(|l| l.contains("Ok")) && snap_prompt.iter().any(|l| l.contains("Cancel")));
        assert!(snap_prompt.iter().any(|l| l.contains("└────────")));
        // Up/Down arrows scroll prompt history (contains *.* and alpha.c!)
        app.handle_event(key("<up>"));
        assert!(app.prompt.as_ref().unwrap().input.ends_with("alpha.c"));
        app.handle_event(key("<up>"));
        assert!(app.prompt.as_ref().unwrap().input.ends_with("*.*"));
        app.handle_event(key("<down>"));
        assert!(app.prompt.as_ref().unwrap().input.ends_with("alpha.c"));
        app.handle_event(key("<esc>"));

        // 8. Test Binary Fixed-Record Edit Mode (`/b16`, exact match open binary.png -> binary edit.png!)
        let bin_spec = PathBuf::from(format!("{}/b16", file_a.display()));
        let mut app_bin = AuroraApp::boot(&tmp, &tmp, &[bin_spec], 90, 26).unwrap();
        app_bin.render();
        let snap_bin = app_bin.host.screen.snapshot_text();
        assert!(snap_bin.iter().any(|l| l.contains("------ End of Text ------")));
        assert!(snap_bin[0].contains("[2F]"), "Row 0 should show hex of '/': {}", snap_bin[0]);

        // 9. Test Macro List dialog (`<ctrl f12>`, exact match macro.png!)
        app.handle_event(key("<ctrl f12>"));
        app.render();
        let snap_mac = app.host.screen.snapshot_text();
        assert!(snap_mac.iter().any(|l| l.contains("Macro") && l.contains("Description")));
        assert!(snap_mac.iter().any(|l| l.contains("Alarm")) && snap_mac.iter().any(|l| l.contains("Ascii2")));
        assert!(snap_mac.iter().any(|l| l.contains("Enter=Run")));
        app.handle_event(key("<esc>"));

        // 10. Conferma uscita/chiusura con modifiche non salvate (`Yes` / `No` / `Cancel`)!
        app.handle_event(ch_key('!')); // rende il buffer modificato
        assert!(app.vm.buffers.current().unwrap().changed);
        app.handle_event(key("<alt q>"));
        assert!(app.confirm.is_some());
        app.render();
        let snap_cf = app.host.screen.snapshot_text();
        assert!(snap_cf.iter().any(|l| l.contains("Save changes to alpha.c?")));
        assert!(snap_cf.iter().any(|l| l.contains("Yes") && l.contains("No") && l.contains("Cancel")));
        // Cancel con <esc> resta aperto
        app.handle_event(key("<esc>"));
        assert!(app.confirm.is_none());
        assert_eq!(app.active_window_kind(), Some(WindowKind::Edit));
        // Alt+X con buffer non salvato chiede conferma; 'n' scarta ed esce!
        app.handle_event(key("<alt x>"));
        assert!(app.confirm.is_some());
        assert!(!app.should_quit);
        app.handle_event(ch_key('c')); // Cancel
        assert!(!app.should_quit);
        // Alt+Q + 'n' scarta la modifica '!' e chiude tornando al File Manager
        app.handle_event(key("<alt q>"));
        app.handle_event(ch_key('n'));
        assert!(!app.should_quit);
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));

        // 11. Esci con <alt x> (nessun buffer modificato -> esce subito)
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
        assert!(snap[0].contains("*.*"));
        assert!(snap.iter().any(|l| l.contains("MAIN.AML") || l.contains("DOC\\")));
    }

    #[test]
    fn editor_advanced_features_clipboard_isearch_replace_macros_brackets_scan_and_desktop() {
        let tmp = std::env::temp_dir().join("aurora_rs_e2e_advanced_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let file1 = tmp.join("demo.rs");
        let file2 = tmp.join("other.rs");
        std::fs::write(&file1, "fn foo() {\n    let alpha = 1;\n    let beta = alpha + 2;\n}\n").unwrap();
        std::fs::write(&file2, "// search target: alpha_two\nfn bar() {}\n").unwrap();

        // 1. Open with file:line syntax!
        let spec = PathBuf::from(format!("{}:2", file1.display()));
        let mut app = AuroraApp::boot(&tmp, &tmp, &[spec], 90, 26).unwrap();
        app.host.use_os_clipboard = false;
        let cur_pos = app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos;
        assert_eq!(cur_pos.row, 2);

        // 2. Bracket matching (`gotomatch` via `<ctrl ]>`)
        app.handle_event(key("<ctrl home>"));
        // Move to `{` at col 10 on line 1 ("fn foo() {")
        for _ in 0..9 {
            app.handle_event(key("<right>"));
        }
        app.handle_event(key("<ctrl ]>"));
        let matched = app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos;
        assert_eq!(matched.row, 4);

        // 3. Clipboard Copy & Paste (`<grey+>` / `<grey*>` exact KBD.AML+a.asm!)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<grey+>")); // copies line 1: "fn foo() {"
        app.handle_event(key("<down>"));
        app.handle_event(key("<end>"));
        app.handle_event(key("<grey*>"));
        assert!(app.vm.buffers.current().unwrap().get_text(2, 1, None).contains("fn foo() {"));
        app.handle_event(key("<ctrl u>")); // undo paste

        // 4. Incremental search (`<ctrl i>`)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<ctrl i>"));
        for c in "beta".chars() {
            app.handle_event(ch_key(c));
        }
        let isearch_pos = app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos;
        assert_eq!(isearch_pos.row, 3);
        app.handle_event(key("<enter>"));

        // 5. Find & Replace all (`<ctrl g>`, exact KBD.AML!)
        app.handle_event(key("<ctrl g>"));
        // Clear prefilled last_search ("beta") with backspaces
        for _ in 0..4 {
            app.handle_event(key("<backspace>"));
        }
        for c in "alpha".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        for c in "omega".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert!(app.vm.buffers.current().unwrap().get_text(2, 1, None).contains("omega"));
        assert!(app.vm.buffers.current().unwrap().get_text(3, 1, None).contains("omega"));

        // 6. Key Macro Recording (`<ctrl r>` record -> type `//` -> `<ctrl r>` stop -> `<ctrl e>` play, exact KBD.AML!)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<ctrl r>"));
        assert!(app.recording_macro);
        app.handle_event(ch_key('/'));
        app.handle_event(ch_key('/'));
        app.handle_event(key("<ctrl r>"));
        assert!(!app.recording_macro);
        assert_eq!(app.recorded_macro.len(), 2);
        app.handle_event(key("<ctrl e>"));
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with("////fn foo()"));

        // 7. Multi-file SCAN popup
        let hits = crate::extras::scan_directory(&tmp, "alpha_two", "ix", 50);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].line, 1);

        // 8. As-you-type translations (`TRAN.AML`)
        app.translations.insert("teh".into(), "the".into());
        app.translations_enabled = true;
        app.handle_event(key("<ctrl home>"));
        for c in "teh ".chars() {
            app.handle_event(ch_key(c));
        }
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with("the "));

        // 9. Desktop save & restore (`default.dsk`)
        let dsk = tmp.join("test.dsk");
        let saved_cnt = app.save_desktop(&dsk).unwrap();
        assert_eq!(saved_cnt, 1);
        let mut app2 = AuroraApp::boot(&tmp, &tmp, &[], 90, 26).unwrap();
        let restored = app2.load_desktop(&dsk).unwrap();
        assert_eq!(restored, 1);
        assert_eq!(app2.active_window_kind(), Some(WindowKind::Edit));

        // 10. Window cycling (`<ctrl a>`) and Window List popup (`<alt w>`)
        app2.handle_event(key("<ctrl a>"));
        assert_eq!(app2.active_window_kind(), Some(WindowKind::FileManager));
        app2.handle_event(key("<alt w>"));
        assert!(app2.popup.is_some());
        app2.render();
        let pop_snap = app2.host.screen.snapshot_text();
        assert!(pop_snap.iter().any(|l| l.contains("Windows")));
        app2.handle_event(key("<esc>"));
        assert!(app2.popup.is_none());

        // 11. FMGR batch operations (mkdir, copy, rename, delete, sort, filter)
        let mut fm_state = crate::fmgr::FileManagerState::load(&tmp, crate::fmgr::FmgrSort::Name).unwrap();
        let new_dir = fm_state.create_subdir("created_dir").unwrap();
        assert!(new_dir.is_dir());
        let src_entry = fm_state.entries.iter().find(|e| e.name == "other.rs").cloned().unwrap();
        let copied = fm_state.copy_targets(std::slice::from_ref(&src_entry), &new_dir).unwrap();
        assert_eq!(copied, 1);
        assert!(new_dir.join("other.rs").is_file());
        let renamed = fm_state.rename_target(&src_entry, "other_renamed.rs").unwrap();
        assert!(renamed.is_file());
        let del_entry = fm_state.entries.iter().find(|e| e.name == "other_renamed.rs").cloned().unwrap();
        let deleted = fm_state.delete_targets(&[del_entry]).unwrap();
        assert_eq!(deleted, 1);
        assert!(!renamed.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn cli_utility_commands_parse_and_boot_and_lib_aml_functions() {
        let mut vm = AmlVm::new(Path::new("."));
        vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
        let mut host = TuiHost::new(80, 24);
        host.use_os_clipboard = false;
        vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host).unwrap();

        // Test expanded built-ins + LIB.X functions end-to-end!
        let res = vm
            .eval_source(
                "test_builtins.aml",
                r#"
                s = setting "I" ON
                has_i = setting? "I"
                addhistory "find" "hello_world"
                h = gethiststr "find"
                parts = splitstr "," "a,b,c"
                joined = joinstr "-" parts
                assignkey "<f6>" "test_macro"
                pk = playkey "<f6>"
                setclip "clip_data"
                cl = getclip
                d = getdate
                t = gettime
                concat (if? has_i "1" "0") "|" h "|" joined "|" (if? pk "1" "0") "|" cl
                "#,
                &mut host,
            )
            .unwrap();
        assert_eq!(
            res.to_aml_string(),
            "1|hello_world|a-b-c|1|clip_data",
            "prf vars: {:?}, a funcs has assignkey={}, playkey={}",
            vm.objects.get("prf").map(|o| &o.vars),
            vm.resolve_func("a", "assignkey").is_some(),
            vm.resolve_func("a", "playkey").is_some(),
        );

        // Test file I/O built-ins (`openfile`, `writefile`, `readfile`, `filepos`, `closefile`, `scanfile`)
        let tmp_f = std::env::temp_dir().join("aurora_rs_io_builtin_test.txt");
        let p_str = tmp_f.to_string_lossy().replace('\\', "/");
        let io_code = format!(
            r#"
            h = openfile "{p_str}" "w"
            writefile h "line one\nneedle_here\nline three\n"
            closefile h
            ln = scanfile "{p_str}" "needle_here" "i"
            h2 = openfile "{p_str}" "r"
            data = readfile h2 8
            closefile h2
            deletefile "{p_str}"
            concat data "|" ln
            "#
        );
        let io_res = vm.eval_source("test_io.aml", &io_code, &mut host).unwrap();
        assert_eq!(io_res.to_aml_string(), "line one|2");
    }

    #[test]
    fn v030_all_ten_new_features_end_to_end() {
        let tmp = std::env::temp_dir().join("aurora_rs_v030_e2e_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let file_rs = tmp.join("sample.rs");
        let file_v2 = tmp.join("sample_v2.rs");
        std::fs::write(
            &file_rs,
            "fn hello() {\n    let x = 42;\n    println!(\"hi\");\n}\n",
        )
        .unwrap();
        std::fs::write(
            &file_v2,
            "fn hello() {\n    let x = 99;\n    println!(\"hi\");\n    // added\n}\n",
        )
        .unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&file_rs), 100, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Built-in standalone syntax highlighting (without external SYN/*.AML!)
        let top = app.host.wm.top_window().unwrap();
        assert_eq!(
            app.host.wm.get(top).unwrap().syntax_obj.as_deref(),
            Some("builtin:rs")
        );
        assert!(aurora_syntax::builtins::for_extension("py").is_some());
        assert!(aurora_syntax::builtins::for_extension("json").is_some());
        assert!(aurora_syntax::builtins::for_extension("sql").is_some());
        assert!(aurora_syntax::builtins::for_extension("yaml").is_some());

        // 2. Live Palette Picker (6 built-in classic themes + live preview & Esc restore)
        let orig_pal = app.host.wm.palette.clone();
        assert_eq!(aurora_core::AuroraPalette::builtin_themes().len(), 6);
        app.open_palette_picker();
        app.handle_event(key("<down>")); // preview Fluorescent
        assert_ne!(app.host.wm.palette, orig_pal);
        app.handle_event(key("<esc>")); // cancel restores original
        assert_eq!(app.host.wm.palette, orig_pal);
        app.open_palette_picker();
        app.handle_event(key("<down>"));
        app.handle_event(key("<enter>")); // apply Fluorescent
        assert_eq!(app.host.wm.palette, aurora_core::AuroraPalette::fluorescent());
        // Switch back to default for readability checks
        app.host.wm.set_palette(orig_pal);

        // 3. Complete Find/Replace/Sort Form Dialogs with checkboxes
        app.handle_event(key("<ctrl f>"));
        assert!(app.form_dialog.is_some());
        app.render();
        let snap_find = app.host.screen.snapshot_text();
        assert!(snap_find.iter().any(|l| l.contains("Find") && l.contains("─")));
        assert!(snap_find.iter().any(|l| l.contains("Ignore case") && l.contains("Regular expr")));
        for c in "42".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert!(app.form_dialog.is_none());
        let cid = app.vm.buffers.current_cursor_id().unwrap();
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 2);

        // 4. Line Drawing Mode (<ctrl d>) + ASCII/CP437 Chart (<ctrl f11>)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<ctrl d>"));
        assert_eq!(app.line_draw, crate::linedraw::LineDrawStyle::Single);
        app.handle_event(key("<right>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<ctrl d>")); // turn off
        assert_eq!(app.line_draw, crate::linedraw::LineDrawStyle::Off);
        // Cell (1,2) turned a corner right->down into '┐'!
        let row1 = app.vm.buffers.current().unwrap().get_text(1, 1, None);
        assert!(row1.starts_with("─┐"), "Expected CP437 corner '─┐', got: {row1}");
        // ASCII / CP437 Chart (<ctrl f11>) inserts selected glyph '┌' (0xDA)
        app.handle_event(key("<ctrl f11>"));
        assert!(app.ascii_chart.is_some());
        app.render();
        let snap_chart = app.host.screen.snapshot_text();
        assert!(snap_chart.iter().any(|l| l.contains("ASCII / CP437 Chart")));
        app.handle_event(key("<enter>"));
        assert!(app.ascii_chart.is_none());
        let row2 = app.vm.buffers.current().unwrap().get_text(2, 1, None);
        assert!(row2.contains('┌'), "Expected inserted '┌' from CP437 chart, got: {row2}");

        // 5. Split Window + Interactive Toolbar + Mouse drag/resize + Scrollbar
        app.handle_event(key("<ctrl f8>")); // Toolbar ON
        let top_w = app.host.wm.top_window().unwrap();
        assert!(app.host.wm.get(top_w).unwrap().has_toolbar);
        app.render();
        let snap_tb = app.host.screen.snapshot_text();
        assert!(snap_tb.iter().any(|l| l.contains("[New]") && l.contains("[Diff]")));
        app.split_active_window(false); // Split Vertical -> 2 side-by-side windows on same buffer!
        assert_eq!(app.host.wm.window_count(), 2);
        // Resize & Move restored window via mouse events (CornerBottomRight resize + TitleBar drag)
        let w2 = app.host.wm.top_window().unwrap();
        let r0 = app.host.wm.get(w2).unwrap().rect;
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lbutton>".into(),
            x: r0.x2 as u16,
            y: r0.y2 as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lmouse>".into(),
            x: (r0.x2 - 4) as u16,
            y: (r0.y2 - 5) as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lrelease>".into(),
            x: (r0.x2 - 4) as u16,
            y: (r0.y2 - 5) as u16,
        });
        let r_before = app.host.wm.get(w2).unwrap().rect;
        assert_eq!(r_before.y2, r0.y2 - 5);
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lbutton>".into(),
            x: (r_before.x1 + 5) as u16,
            y: r_before.y1 as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lmouse>".into(),
            x: (r_before.x1 + 7) as u16,
            y: (r_before.y1 + 2) as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lrelease>".into(),
            x: (r_before.x1 + 7) as u16,
            y: (r_before.y1 + 2) as u16,
        });
        let r_after = app.host.wm.get(w2).unwrap().rect;
        assert_eq!(r_after.y1, r_before.y1 + 2);

        // 6. Integrated F1 Help browser
        app.handle_event(key("<f1>"));
        assert!(app.popup.is_some());
        app.handle_event(key("<enter>")); // opens [Help] Quick Reference window
        let help_top = app.host.wm.top_window().unwrap();
        assert!(app.host.wm.get(help_top).unwrap().title.contains("[Help]"));

        // 7. Side-by-Side Diff View (`open_diff_files` + `n` next hunk + `Esc`)
        app.open_diff_files(&file_rs, &file_v2).unwrap();
        assert!(app.diff_view.is_some());
        app.render();
        let snap_diff = app.host.screen.snapshot_text();
        assert!(snap_diff[0].contains("Compare:") && snap_diff[0].contains("+1") && snap_diff[0].contains("~1"));
        app.handle_event(ch_key('n'));
        app.handle_event(key("<esc>"));
        assert!(app.diff_view.is_none());

        // 8. File Watcher Auto-Reload
        // Modify `file_rs` externally on disk with different size -> triggers reload confirmation!
        std::fs::write(&file_rs, "// externally updated content on disk!\n").unwrap();
        assert!(app.check_external_file_changes());
        assert!(app.confirm.is_some());
        app.render();
        let snap_reload = app.host.screen.snapshot_text();
        assert!(snap_reload.iter().any(|l| l.contains("changed on disk")));
        app.handle_event(ch_key('y')); // Confirm reload
        assert!(app.confirm.is_none());
        let bid_rs = app.host.wm.get(top).unwrap().buf_id.unwrap();
        assert_eq!(
            app.vm.buffers.get(bid_rs).unwrap().get_text(1, 1, None),
            "// externally updated content on disk!"
        );

        // 9. Lightweight Git integration (queries current repo if inside git tree)
        if let Some(gs) = crate::git::query_dir_status(Path::new(".")) {
            assert!(!gs.branch.is_empty());
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
