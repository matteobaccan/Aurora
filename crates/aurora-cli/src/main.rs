// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Binario principale `a64` — editor console multipiattaforma compatibile con Aurora/32 v3.3.
//!
//! - Avviato senza argomenti apre il **File Manager** nella cartella corrente (stile classico Aurora).
//! - Avviato con file (anche `file:line`) apre direttamente le finestre **Edit** con syntax highlighting.
//! - Supporta tutte le opzioni CLI documentate:
//!   `--aml-dir`/`--bootpath`, `--run`/`-x`, `--eval`/`-c`, `--boot`, `--parse`, `--parse-dir`,
//!   `--palette`, `--render`/`--preview`, `--desk`/`-p`, `-h`/`--help`, `-v`/`--version`.

mod app;
mod config_hub;
mod extras;
mod fmgr;
mod git;
mod help;
mod linedraw;
mod macros;
mod menu_router;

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
    let mut startup_exprs: Vec<String> = Vec::new();
    let mut startup_macros: Vec<String> = Vec::new();
    let mut force_mono = false;
    let mut no_config = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut render_preview = false;
    let mut render_ansi = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(expr) = arg.strip_prefix("-e") {
            if !expr.is_empty() {
                startup_exprs.push(expr.to_string());
                i += 1;
                continue;
            } else if i + 1 < args.len() {
                startup_exprs.push(args[i + 1].clone());
                i += 2;
                continue;
            }
        }
        if let Some(mac) = arg.strip_prefix("-r") {
            if !mac.is_empty() {
                startup_macros.push(mac.to_string());
                i += 1;
                continue;
            } else if i + 1 < args.len() {
                startup_macros.push(args[i + 1].clone());
                i += 2;
                continue;
            }
        }
        match arg {
            "-k" => {
                no_config = true;
                i += 1;
            }
            "-m" => {
                force_mono = true;
                i += 1;
            }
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
    let effective_boot = if no_config { cwd.clone() } else { bootpath };
    let mut app = match AuroraApp::boot(&effective_boot, &cwd, &files, 100, 30) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Aurora-RS boot error: {e}");
            std::process::exit(1);
        }
    };

    if force_mono
        && let Some(pal) = aurora_core::AuroraPalette::by_name("mono")
    {
        app.host.wm.set_palette(pal.clone());
        app.vm.palette = pal;
    }

    for expr in &startup_exprs {
        if expr.starts_with('<') && expr.ends_with('>') {
            app.handle_event(aurora_tui::InputEvent::Key {
                aml_name: expr.to_ascii_lowercase(),
                ch: None,
            });
        } else {
            let _ = app.vm.eval_source("<cli -e>", expr, &mut app.host);
            app.drain_aml_app_actions();
        }
    }
    for mac in &startup_macros {
        let mp = app.vm.resolve_bootpath(&format!("MACRO\\{mac}.AML"));
        if mp.is_file() {
            let _ = app.vm.eval_file(&mp, &mut app.host);
        } else {
            let direct = PathBuf::from(mac);
            if direct.is_file() {
                let _ = app.vm.eval_file(&direct, &mut app.host);
            } else {
                app.run_named_macro_entry(mac);
            }
        }
    }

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
    println!("Usage: a64 [OPTIONS] [FILES/DIRS...]");
    println!();
    println!("Interactive modes:");
    println!("  a64                        Launch interactive File Manager in current directory");
    println!("  a64 <dir>                  Launch interactive File Manager in <dir>");
    println!("  a64 <file[:line]> [...]    Open one or more files in MDI Edit windows");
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
        app.translations.immediate.insert("teh".into(), "the".into());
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

    #[test]
    fn m10_p0_binary_save_menu_router_syntax_settings_and_chords() {
        use crate::menu_router::{MenuAction, resolve_menu_action};
        use aurora_syntax::{LineLexState, SyntaxDef, SyntaxOptions};

        let tmp = std::env::temp_dir().join("aurora_rs_m10_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. P0 Binary Save Data Loss Fix (`/b16` edit + save + reload)
        let bin_file = tmp.join("data.bin");
        std::fs::write(&bin_file, b"0123456789ABCDEF").unwrap();
        let bin_spec = PathBuf::from(format!("{}/b16", bin_file.display()));
        let mut app_bin = AuroraApp::boot(&tmp, &tmp, &[bin_spec], 90, 26).unwrap();
        app_bin.handle_event(key("<ins>")); // Overstrike mode
        app_bin.handle_event(ch_key('Z')); // Overwrite byte 0 ('0' -> 'Z')
        app_bin.handle_event(key("<f3>")); // Save
        let reloaded_bytes = std::fs::read(&bin_file).unwrap();
        assert_eq!(&reloaded_bytes[..4], b"Z123", "Binary edit must persist on save!");

        // 2. P0 Zero-Collision Exact Menu Router across all 20 menus
        assert_eq!(resolve_menu_action("editFold", " Clo&se All Folds         <alt ]> "), MenuAction::FoldCloseAll);
        assert_eq!(resolve_menu_action("editFile", " Close &All             <alt x> "), MenuAction::CloseAll);
        assert_eq!(resolve_menu_action("editBlock", " S&ave..          <ctrl k><s>  "), MenuAction::BlockSavePrompt);
        assert_eq!(resolve_menu_action("editFile", " &Save                     <f3> "), MenuAction::SaveBuffer);
        assert_eq!(resolve_menu_action("editFile", " &List..                <alt -> "), MenuAction::FileList);
        assert_eq!(resolve_menu_action("editWindow", " &List..              <alt w>  "), MenuAction::WindowList);
        assert_eq!(resolve_menu_action("fmgrCommand", " &Move..              <shift m> "), MenuAction::FmgrMovePrompt);
        assert_eq!(resolve_menu_action("editPrint", " &Print               <ctrl p> "), MenuAction::PrintBuffer);

        // 3. P0 Syntax Highlighting fixes (`rem` word boundary + EOL before block comment)
        let mut syn = SyntaxDef::default();
        syn.options = SyntaxOptions {
            ignore_case: true,
            ..Default::default()
        };
        syn.eol_comment_1 = "rem".into();
        let (spans_word, _) = syn.highlight_line("remember = 1", LineLexState::Normal, aurora_core::ColorAttr(0x1F));
        assert!(
            spans_word.iter().all(|s| s.kind != aurora_syntax::TokenHighlight::EolComment1),
            "`remember` must NOT trigger `rem` EOL comment!"
        );
        let (spans_rem, _) = syn.highlight_line("REM comment here", LineLexState::Normal, aurora_core::ColorAttr(0x1F));
        assert!(spans_rem.iter().any(|s| s.kind == aurora_syntax::TokenHighlight::EolComment1));

        // 4. M10 Editor features: AutoIndent, Backup `.bak`, Trim trailing spaces, Match Char,
        //    Undoable Swap Lines (`<alt 5>`), 2-key `<ctrl k><u>`/`<ctrl k><t>` chords, `<alt 1>`, `<ctrl t>`, relative `<ctrl j>`
        let src = tmp.join("m10.rs");
        std::fs::write(&src, "    line one   \nline two\nhello world\n").unwrap();
        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&src), 90, 26).unwrap();
        app.host.use_os_clipboard = false;
        let top = app.host.wm.top_window().unwrap();

        // AutoIndent on Enter
        app.handle_event(key("<end>"));
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.col, 5);
        app.handle_event(key("<ctrl u>")); // undo split+indent

        // Undoable Swap Lines (`<alt 5>`)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt 5>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "line two");
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "    line one   ");

        // Backup `.bak` + SaveOpt `t` (trim trailing blanks)
        app.host.wm.get_mut(top).unwrap().settings.backup = true;
        app.handle_event(key("<f3>"));
        assert!(tmp.join("m10.bak").is_file(), "Backup .bak file must be created!");
        let saved = std::fs::read_to_string(&src).unwrap();
        assert!(saved.starts_with("    line one\n"), "Trailing spaces must be trimmed by SaveOpt 't'!");

        // Mark word (`<alt 1>`) + 2-key `<ctrl k><u>` Uppercase chord
        app.handle_event(key("<ctrl pgdn>")); // row 3: "hello world"
        app.handle_event(key("<home>"));
        app.handle_event(key("<alt 1>"));
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('u'));
        assert!(app.vm.buffers.current().unwrap().get_text(3, 1, None).starts_with("HELLO"));

        // Relative Go To Line (`+1` / `-2`)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<ctrl j>"));
        app.handle_event(ch_key('+'));
        app.handle_event(ch_key('2'));
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row, 3);

        // Date/Time Stamp chord (`<ctrl k><t>`)
        app.handle_event(key("<end>"));
        let len_before = app.vm.buffers.current().unwrap().get_text(3, 1, None).len();
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('t'));
        assert!(app.vm.buffers.current().unwrap().get_text(3, 1, None).len() > len_before + 10);

        // Match Character (`M`)
        app.host.wm.get_mut(top).unwrap().settings.match_char = true;
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<end>"));
        app.handle_event(ch_key('('));
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).ends_with("()"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m11_folding_bookmarks_multiclip_split_hex_and_print() {
        let tmp = std::env::temp_dir().join("aurora_rs_m11_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let f1 = tmp.join("fold.txt");
        let f2 = tmp.join("second.txt");
        std::fs::write(&f1, "header\nbody 1\nbody 2\nfooter\n").unwrap();
        std::fs::write(&f2, "other file line 1\nother file line 2\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, &[f1.clone(), f2.clone()], 96, 26).unwrap();
        app.host.use_os_clipboard = false;
        // Switch back to f1 (first window)
        app.handle_event(key("<ctrl a>"));
        assert!(app.vm.buffers.current().unwrap().name.ends_with("fold.txt"));

        // 1. Folding: mark lines 1..=3 -> `<alt f>` Fold Block -> render shows `(3)` badge -> `<down>` skips to line 4!
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt f>"));
        app.render();
        let snap_fold = app.host.screen.snapshot_text();
        assert!(snap_fold.iter().any(|l| l.contains("(2)")), "Closed fold must show (2) hidden-lines badge!");
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<down>"));
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row,
            4,
            "Cursor <down> over closed fold must skip hidden lines!"
        );
        // Undo restores unfold cleanly!
        app.handle_event(key("<ctrl u>"));
        assert!(!app.vm.buffers.current().unwrap().line(2).unwrap().flags.hidden);

        // 2. Bookmarks: undo of `<alt f>` (invoked on row 3) restored cursor to row 3 (`USER.DOX` L1531);
        // `<ctrl 2>` quickbook on f1 line 3, switch to f2, `<ctrl 6>` jumps back to f1 line 3!
        app.handle_event(key("<ctrl 2>"));
        app.handle_event(key("<ctrl a>")); // now on f2
        assert!(app.vm.buffers.current().unwrap().name.ends_with("second.txt"));
        app.handle_event(key("<ctrl 6>")); // jumps back to f1 bookmark!
        assert!(app.vm.buffers.current().unwrap().name.ends_with("fold.txt"));
        assert_eq!(app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row, 3);

        // 3. Named Multi-Clipboard: Copy Append (`<ctrl grey+>`) & Paste Over (`<ctrl grey*>`)
        app.handle_event(key("<alt u>")); // clear earlier fold mark
        app.active_clip_name = "alpha".into();
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<grey+>")); // "header"
        app.handle_event(key("<down>"));
        app.handle_event(key("<ctrl grey+>")); // appends "body 1"
        assert_eq!(app.named_clipboards.get("alpha").unwrap().1.len(), 2);

        // 4. Window-level Split Hex View (`<alt h>`, `<tab>` nibble focus, type `41` -> 'A')
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt h>")); // Hex View ON
        app.render();
        let snap_hex = app.host.screen.snapshot_text();
        assert!(snap_hex.iter().any(|l| l.contains("│") && l.contains("68 65")), "Split hex view must show hex of 'he'!");
        app.handle_event(key("<tab>")); // focus hex pane
        app.handle_event(ch_key('4'));
        app.handle_event(ch_key('1')); // 0x41 = 'A'
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with("Aeader"));
        app.handle_event(key("<alt h>")); // Hex View OFF

        // 5. Print pagination engine (`<ctrl p>`)
        let prt_out = tmp.join("printed.txt");
        app.host.print_cfg.device = prt_out.to_string_lossy().to_string();
        app.host.print_cfg.options = "hple".into();
        app.handle_event(key("<ctrl p>"));
        let printed = std::fs::read_to_string(&prt_out).unwrap();
        assert!(printed.contains("Page 1") && printed.contains("1: Aeader") && printed.contains('\x0C'));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m12_prompt_fmgr_mdi_mouse_and_session_persistence() {
        let tmp = std::env::temp_dir().join("aurora_rs_m12_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("dir_src")).unwrap();
        std::fs::create_dir_all(tmp.join("dir_dst")).unwrap();
        let fa = tmp.join("dir_src").join("alpha_file.txt");
        std::fs::write(&fa, "content A\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, &[], 100, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Prompt Editor: cursor Left/Home/Del + `<tab>` filename completion!
        app.handle_event(key("<alt e>"));
        for c in "dir_s".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<tab>"));
        assert!(
            app.prompt.as_ref().unwrap().input.to_ascii_lowercase().starts_with("dir_src"),
            "Tab completion should expand dir_s -> dir_src\\: got {}",
            app.prompt.as_ref().unwrap().input
        );
        app.handle_event(key("<home>"));
        app.handle_event(key("<del>"));
        assert!(app.prompt.as_ref().unwrap().input.starts_with("ir_src"));
        app.handle_event(key("<esc>"));

        // 2. FMGR: `status_right`, recursive directory copy, `move_targets`, `save_file_list`/`load_file_list`, `build_directory_tree`
        let top = app.host.wm.top_window().unwrap();
        assert!(!app.host.wm.get(top).unwrap().fmgr_status_right.is_empty());
        let mut fm = crate::fmgr::FileManagerState::load(&tmp, crate::fmgr::FmgrSort::DefaultOrder).unwrap();
        let src_entry = fm.entries.iter().find(|e| e.name.eq_ignore_ascii_case("dir_src")).unwrap().clone();
        let copied = fm.copy_targets(&[src_entry], &tmp.join("dir_copy")).unwrap();
        assert!(copied >= 1 && tmp.join("dir_copy").join("alpha_file.txt").is_file());
        let moved_src = crate::fmgr::FileManagerState::load(&tmp, crate::fmgr::FmgrSort::Name)
            .unwrap()
            .entries
            .into_iter()
            .find(|e| e.name.eq_ignore_ascii_case("dir_copy"))
            .unwrap();
        let moved = fm.move_targets(&[moved_src], &tmp.join("dir_moved")).unwrap();
        assert!(moved >= 1 && tmp.join("dir_moved").join("alpha_file.txt").is_file());

        let lst = tmp.join("files.lst");
        fm.save_file_list(&lst).unwrap();
        let loaded = fm.load_file_list(&lst).unwrap();
        assert!(loaded >= 1);
        let tree = crate::fmgr::build_directory_tree(&tmp, 3, 50);
        assert!(tree.len() >= 2);

        // 3. MDI: Ruler, Minimize, Keyboard Move/Size (`<ctrl f5>`), Virtual Pan (`<ctrl f6>`)
        let w_edit = app.open_edit_file(&fa).unwrap();
        app.host.wm.get_mut(w_edit).unwrap().settings.show_ruler = true;
        app.render();
        let snap_ruler = app.host.screen.snapshot_text();
        assert!(snap_ruler.iter().any(|l| l.contains("····+····1")), "Ruler row must render!");

        let desk = aurora_tui::Rect { x1: 0, y1: 0, x2: 99, y2: 27 };
        app.host.wm.toggle_minimize(w_edit, desk);
        assert!(app.host.wm.get(w_edit).unwrap().minimized);
        app.host.wm.toggle_minimize(w_edit, desk);
        assert!(!app.host.wm.get(w_edit).unwrap().minimized);

        app.handle_event(key("<ctrl f5>"));
        assert!(app.kbd_move_size_mode);
        app.handle_event(key("<right>"));
        app.handle_event(key("<esc>"));
        assert!(!app.kbd_move_size_mode);

        app.handle_event(key("<ctrl f6>"));
        assert!(app.pan_mode);
        app.handle_event(key("<right>"));
        assert_eq!(app.host.pan_x, 2);
        app.handle_event(key("<home>"));
        assert_eq!(app.host.pan_x, 0);
        app.handle_event(key("<esc>"));

        // 4. Full Session Persistence (`save_desktop` -> `load_desktop` with settings & history)
        let prj = tmp.join("session.prj");
        app.save_desktop(&prj).unwrap();
        let mut app2 = AuroraApp::boot(&tmp, &tmp, &[], 100, 28).unwrap();
        let n = app2.load_desktop(&prj).unwrap();
        assert!(n >= 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m13_aml_builtins_databuf_this_and_real_1998_macros() {
        let boot = if Path::new(r"D:\a\MAIN.AML").exists() {
            PathBuf::from(r"D:\a")
        } else {
            std::env::temp_dir()
        };
        let mut vm = AmlVm::new(&boot);
        vm.embedded_lib_aml = Some(EMBEDDED_LIB_AML.to_string());
        let mut host = TuiHost::new(80, 24);
        vm.eval_source("lib.aml", EMBEDDED_LIB_AML, &mut host).unwrap();

        // 1. Test `databuf` append semantics, `this`, `sub` replace-all, `writetext` cursor advance,
        //    `getcursbuf`, `usemark` slots, `windowflag`, `getregion`, `pan`/`panto`, `getmousex`
        let script = r#"
            databuf "db_test"
              "line_one"
            end
            databuf "db_test"
              "line_two"
            end
            b = findbuf "db_test"
            gotobuf b
            n_lines = getlines
            s_all = sub "a" "X" "banana"
            c = createcursor b
            cb = getcursbuf c
            w = createwindow
            windowflag "+h+z" w
            wf = windowflag "?" w
            panto 4 2
            vx = getvidleft
            vy = getvidtop
            n_lines + "|" + s_all + "|" + (cb == b) + "|" + wf + "|" + vx + "," + vy
        "#;
        let out = vm.eval_source("m13_test.aml", script, &mut host).unwrap().to_aml_string();
        assert_eq!(out, "2|bXnXnX|1|hz|4,2");

        // 2. Test real 1998 macros from `D:\a\MACRO\` when present!
        if Path::new(r"D:\a\MAIN.AML").exists() {
            let b = vm.buffers.create_buf("scratch.txt");
            if let Some(buf) = vm.buffers.get_mut(b) {
                buf.lines.clear();
                buf.lines.push(aurora_buffer::Line::new("alpha   "));
                buf.lines.push(aurora_buffer::Line::new(""));
                buf.lines.push(aurora_buffer::Line::new("beta\tgamma"));
                buf.lines.push(aurora_buffer::Line::new("alpha"));
            }
            let c = vm.buffers.create_cursor(b).unwrap();
            vm.buffers.set_current_cursor(c);

            for mac in ["TRIMLINE.AML", "COUNTWRD.AML", "COUNTCHR.AML", "DELBLANK.AML", "DELDUP.AML", "RULER.AML", "LONGLINE.AML"] {
                let mp = Path::new(r"D:\a\MACRO").join(mac);
                if mp.is_file() {
                    let res = vm.eval_file(&mp, &mut host);
                    assert!(res.is_ok(), "Real 1998 macro {mac} failed: {res:?}");
                }
            }
        }
    }

    #[test]
    fn m14_all_macros_tools_aml_dialog_and_key_styles() {
        let tmp = std::env::temp_dir().join("aurora_rs_m14_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sub")).unwrap();

        let f1 = tmp.join("text.txt");
        let f2 = tmp.join("sub").join("nested.txt");
        std::fs::write(&f1, "hello world   \n\nhello world   \nfoo 10 bar 20\n\nsecond paragraph\n").unwrap();
        std::fs::write(&f2, "foo alpha\nfoo beta\n").unwrap();

        // Boot purely standalone (no D:\a\MACRO needed!)
        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f1), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Text & block processing macros
        app.run_named_macro_entry("Trimline");
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "hello world");

        app.run_named_macro_entry("Deldup");
        app.run_named_macro_entry("Delblank");
        assert_eq!(app.vm.buffers.current().unwrap().line_count(), 3);

        app.run_named_macro_entry("Capital");
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "Hello World");

        app.run_named_macro_entry("Countchr");
        assert!(app.status_hint.contains("Chars:"));
        app.run_named_macro_entry("Countwrd");
        assert!(app.status_hint.contains("Words:"));
        app.run_named_macro_entry("Sumblock");
        assert!(app.status_hint.contains("30.0000"), "Sumblock should sum 10+20=30: {}", app.status_hint);

        app.run_named_macro_entry("Longline");
        app.run_named_macro_entry("Paragrph");
        app.run_named_macro_entry("Ruler");
        assert!(app.vm.buffers.current().unwrap().lines.iter().any(|l| l.text.contains("----+----1")));
        app.handle_event(key("<ctrl u>")); // undo ruler

        app.run_named_macro_entry("Sieve");
        assert!(app.status_hint.contains("1899 primes"));

        // Tabs & Tabs e
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<home>"));
        app.handle_event(key("<tab>"));
        app.run_named_macro_entry("Tabs e");
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with('\t'));
        app.run_named_macro_entry("Tabs");
        assert!(!app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with('\t'));

        // Drawbox around a column mark
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt b>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<down>"));
        for _ in 0..8 {
            app.handle_event(key("<right>"));
        }
        app.handle_event(key("<alt b>"));
        app.run_named_macro_entry("Drawbox");
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).contains('┌'));
        app.handle_event(key("<alt u>"));
        app.handle_event(key("<ctrl u>"));

        // Fillnum & Compress & Sortstr
        app.handle_event(key("<ctrl pgup>"));
        app.run_named_macro_entry("Fillnum");
        app.handle_event(key("<enter>"));
        assert!(app.vm.buffers.current().unwrap().get_text(1, 1, None).contains('1'));
        app.run_named_macro_entry("Longdate");
        assert!(app.status_hint.contains(','));

        // 2. Multi-file macros (`Countlin`, `Where`, `Globrepl`, `Filestat`, `Saveall`)
        app.run_named_macro_entry("Countlin");
        assert!(app.status_hint.contains("Counted"));
        app.handle_event(key("<alt q>")); // close [Count Lines] scratch

        app.run_named_macro_entry("Where");
        for _ in 0..3 {
            app.handle_event(key("<backspace>"));
        }
        for c in "*.txt".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert!(app.popup.is_some());
        app.handle_event(key("<esc>"));

        app.run_named_macro_entry("Globrepl");
        for c in "alpha => omega".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert!(std::fs::read_to_string(&f2).unwrap().contains("omega"));
        app.handle_event(key("<alt q>")); // close [Global Replace]

        // 3. Interactive Visual VGA Tools (`Calcpad`, `Calendar`, `Calen4`, `Clock`, `Clrchart`, `Stopwtch`, `Keycodes`, `Scrsaver`, `ZapEm`)
        app.run_named_macro_entry("Calcpad");
        for c in "(0x10 + 4) * 3".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        app.render();
        let snap_calc = app.host.screen.snapshot_text();
        assert!(snap_calc.iter().any(|l| l.contains("DEC: 60") && l.contains("0x3C")));
        app.handle_event(key("<f2>")); // inserts "60" into active buffer!
        assert!(app.active_tool.is_none());

        for tool_name in ["Calendar", "Calen4", "Clock", "Clrchart", "Stopwtch", "Scrsaver", "ZapEm"] {
            app.run_named_macro_entry(tool_name);
            assert!(app.active_tool.is_some(), "Tool {tool_name} must open!");
            app.render();
            if tool_name == "ZapEm" {
                app.handle_event(ch_key(' ')); // fire laser
            }
            app.handle_event(key("<esc>"));
            assert!(app.active_tool.is_none());
        }

        // Vcursor, Winclock, Status, Template, Logevent, Keydef
        app.run_named_macro_entry("Vcursor");
        app.run_named_macro_entry("Winclock");
        app.run_named_macro_entry("Status");
        app.render();
        let top = app.host.wm.top_window().unwrap();
        assert!(app.host.wm.get(top).unwrap().vcursor_highlight);
        assert!(app.host.wm.get(top).unwrap().win_clock.is_some());

        app.run_named_macro_entry("Template");
        assert!(app.template_enabled);
        app.run_named_macro_entry("Keydef");
        app.handle_event(key("<alt q>"));

        // 4. AML Dialog Builder bridge (`Dlgdemo` -> real `FormDialog`!)
        app.run_named_macro_entry("Dlgdemo");
        assert!(app.form_dialog.is_some());
        assert_eq!(app.form_dialog.as_ref().unwrap().kind, aurora_tui::FormKind::AmlCustom);
        app.render();
        let snap_dlg = app.host.screen.snapshot_text();
        assert!(snap_dlg.iter().any(|l| l.contains("AML Dialog Box Demo")));
        app.handle_event(key("<enter>")); // Field 0 -> Field 1
        app.handle_event(key("<enter>")); // Submit!
        assert!(app.form_dialog.is_none());
        assert_eq!(app.host.last_dialog_values.len(), 2);

        // 5. Keyboard Styles (`Style`: switch to CUA -> Ctrl+A selects all, Ctrl+S saves!)
        app.key_style = crate::macros::EditorKeyStyle::Cua;
        app.handle_event(key("<ctrl a>"));
        assert!(app.vm.buffers.current_mark_id().is_some(), "CUA Ctrl+A must select all lines!");
        app.handle_event(key("<alt u>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m15_config_hub_mouse_marking_fold_reload_and_context_help() {
        let tmp = std::env::temp_dir().join("aurora_rs_m15_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. `aurora.cfg` save & auto-load round-trip
        let cfg = aurora_core::EditorConfig {
            mou_mark: 'k',
            win_border: '2',
            rmargin: 88,
            save_opt: "t".into(), // keep folds on save (omit 'x')
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        let src = tmp.join("fold_rt.aml");
        std::fs::write(&src, "foldblock header\n  inside one\n  inside two\n\npara two find word\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&src), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        assert_eq!(app.config.mou_mark, 'k');
        assert_eq!(app.config.win_border, '2');
        assert_eq!(app.config.rmargin, 88);

        // 2. Interactive Configuration Hub popup + section dialog submit
        app.open_config_hub_popup();
        assert!(app.popup.is_some());
        app.handle_event(key("<enter>")); // opens Section 1 (Default Window Settings)
        assert!(app.form_dialog.is_some());
        app.handle_event(key("<enter>")); // submits section
        assert!(app.form_dialog.is_none());

        // 3. Lossless Fold Save -> Reload round-trip (`FoldSign`)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt f>")); // creates closed fold on lines 1..=3
        app.handle_event(key("<alt u>"));
        app.handle_event(key("<f3>")); // saves WITH `FoldSign` markers because SaveOpt="t" (no 'x')!
        let disk_txt = std::fs::read_to_string(&src).unwrap();
        assert!(disk_txt.contains("[fold]"), "Saved file must persist FoldSign markers!");

        // Re-open in a fresh app -> folds MUST reconstruct automatically!
        let mut app2 = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&src), 96, 28).unwrap();
        let b2 = app2.vm.buffers.current().unwrap();
        assert!(b2.line(1).unwrap().flags.fold_closed, "Line 1 must reload as closed fold!");
        assert!(b2.line(2).unwrap().flags.hidden, "Line 2 must reload hidden inside closed fold!");
        assert!(!b2.line(1).unwrap().text.contains("[fold]"), "Marker comment must be stripped from display!");

        // 4. Full MOUSE.AML: Drag Marking (Column because mou_mark='k'), Double-Click Word, Right-Click Menu, Split Hex Click
        app2.handle_event(key("<alt 0>")); // remove folds so all lines visible
        app2.render();
        let top2 = app2.host.wm.top_window().unwrap();
        let cr = app2.host.wm.get(top2).unwrap().client_rect();
        // Drag from (cr.x1, cr.y1) to (cr.x1 + 5, cr.y1 + 1)
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<lbutton>".into(), x: cr.x1 as u16, y: cr.y1 as u16 });
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<lmouse>".into(), x: (cr.x1 + 5) as u16, y: (cr.y1 + 1) as u16 });
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<lbuttonup>".into(), x: (cr.x1 + 5) as u16, y: (cr.y1 + 1) as u16 });
        let m = app2.vm.buffers.mark(app2.vm.buffers.current_mark_id().unwrap()).unwrap();
        assert_eq!(m.kind, aurora_buffer::MarkType::Column);
        assert!(!m.extending, "Mouse release must stop extending mark!");
        app2.handle_event(key("<alt u>"));

        // Double-click word on line 1 ("foldblock")
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<ldouble>".into(), x: (cr.x1 + 2) as u16, y: cr.y1 as u16 });
        assert!(app2.vm.buffers.current_mark_id().is_some());
        app2.handle_event(key("<alt u>"));

        // Split Hex View right-pane click focuses hex nibble!
        app2.handle_event(key("<alt h>"));
        let hex_text_cols = ((cr.width() as usize).saturating_sub(3) / 4).max(1) as i32;
        let hex_click_x = (cr.x1 + hex_text_cols + 5) as u16;
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<lbutton>".into(), x: hex_click_x, y: cr.y1 as u16 });
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<lbuttonup>".into(), x: hex_click_x, y: cr.y1 as u16 });
        assert_eq!(app2.host.wm.get(top2).unwrap().hex_nibble, Some(0));
        app2.handle_event(key("<alt h>"));

        // Right-click opens menubar!
        app2.handle_event(aurora_tui::InputEvent::Mouse { aml_name: "<rbutton>".into(), x: (cr.x1 + 2) as u16, y: cr.y1 as u16 });
        assert!(app2.host.wm.active_menu.is_some());
        app2.handle_event(key("<esc>"));

        // 5. Count Occurrences & Previous/Next Paragraph & Context-Sensitive Shift+F1 Help!
        app2.run_count_occurrences("inside");
        assert!(app2.status_hint.contains("2 occurrence(s) on 2 line(s)"), "Got: {}", app2.status_hint);

        app2.handle_event(key("<ctrl pgup>"));
        app2.handle_event(key("<ctrl alt down>")); // jump to para 2 (line 5)
        assert_eq!(app2.vm.buffers.cursor(app2.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row, 5);
        app2.handle_event(key("<ctrl alt up>")); // jump back to para 1 (line 1)
        assert_eq!(app2.vm.buffers.cursor(app2.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row, 1);

        // Cursor on "foldblock" at L1:C1 -> Shift+F1 opens `[Help: foldblock]`!
        app2.handle_event(key("<shift f1>"));
        let help_w = app2.host.wm.top_window().unwrap();
        assert_eq!(app2.host.wm.get(help_w).unwrap().title, "[Help: foldblock]");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m16_ext_commands_beautifier_slang_autocomplete_and_alarms() {
        let tmp = std::env::temp_dir().join("aurora_rs_m16_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let target = tmp.join("linked.prg");
        std::fs::write(
            &target,
            "function main()\n   local x := \"local string\"\n   // local comment\n   if empty(x)\n      alert(\"ok\")\n   endif\nreturn nil\n",
        )
        .unwrap();

        let src = tmp.join("work.txt");
        std::fs::write(
            &src,
            "see linked.prg:4 here\nhello world\n   joined   next\n\npara alpha\npara beta\n\nautocomplete_long_identifier\nauto\n",
        )
        .unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&src), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. `openword` (`<ctrl shift o>`): cursor on `linked.prg:4` opens linked.prg at L4!
        app.handle_event(key("<ctrl pgup>"));
        for _ in 0..5 {
            app.handle_event(key("<right>"));
        }
        app.handle_event(key("<ctrl shift o>"));
        assert!(
            app.vm.buffers.current().unwrap().name.ends_with("linked.prg"),
            "openword must open linked.prg!"
        );
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row,
            4,
            "openword must jump to :4!"
        );

        // 2. `BeautyCode` on Clipper/xBase `.prg` (must uppercase keywords, preserve strings & comments!)
        app.run_named_macro_entry("BeautyCode");
        let b_prg = app.vm.buffers.current().unwrap();
        assert_eq!(b_prg.get_text(1, 1, None), "FUNCTION main()");
        assert_eq!(
            b_prg.get_text(2, 1, None),
            "   LOCAL x := \"local string\"",
            "BeautyCode must NOT modify string literals!"
        );
        assert_eq!(
            b_prg.get_text(3, 1, None),
            "   // local comment",
            "BeautyCode must NOT modify comments!"
        );
        assert_eq!(b_prg.get_text(4, 1, None), "   IF EMPTY(x)");
        assert_eq!(b_prg.get_text(6, 1, None), "   ENDIF");

        // 3. Live Syntax Switcher (`Set -> Syntax Language..`)
        app.open_syntax_language_picker();
        assert!(app.popup.is_some());
        app.handle_event(key("<down>")); // Rust
        app.handle_event(key("<enter>"));
        let prg_top = app.host.wm.top_window().unwrap();
        assert_eq!(
            app.host.wm.get(prg_top).unwrap().syntax_obj.as_deref(),
            Some("builtin_lang:rust")
        );
        app.open_syntax_language_picker();
        app.handle_event(key("<enter>")); // None (Plain Text)
        assert!(app.host.wm.get(prg_top).unwrap().syntax_obj.is_none());
        assert!(!app.host.wm.get(prg_top).unwrap().settings.syntax_highlight);

        // Close linked.prg without saving (discard) -> back to work.txt
        app.handle_event(key("<alt q>"));
        if app.confirm.is_some() {
            app.handle_event(ch_key('n'));
        }
        assert!(app.vm.buffers.current().unwrap().name.ends_with("work.txt"));

        // 4. `caseword` (`<ctrl k><w>`): cycles lowercase -> UPPERCASE -> Capitalized -> lowercase
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<down>")); // line 2: "hello world"
        app.handle_event(key("<home>"));
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('w'));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "HELLO world");
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('w'));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "Hello world");
        app.handle_event(key("<ctrl u>")); // undo back to HELLO
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "HELLO world");

        // 5. `joinfixed`: joins line 2 + line 3 ("   joined   next") with single normalized space!
        app.join_line_fixed_cmd();
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(2, 1, None),
            "HELLO world joined   next"
        );

        // 6. `quote` (`<ctrl k><q>`): automatically quotes enclosing paragraph when unmarked!
        app.handle_event(key("<down>")); // line 3 (blank)
        app.handle_event(key("<down>")); // line 4 ("para alpha")
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('q'));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(4, 1, None), ">para alpha");
        assert_eq!(app.vm.buffers.current().unwrap().get_text(5, 1, None), ">para beta");

        // 7. `Slang` on marked line 4 + atomic undo
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt l>"));
        app.run_named_macro_entry("Slang");
        assert!(app.vm.buffers.current().unwrap().get_text(4, 1, None).contains('α'));
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(4, 1, None), ">para alpha");
        app.handle_event(key("<alt u>"));

        // 8. Buffer Word Auto-Completion (`<ctrl space>`) on line 8 ("auto") -> "autocomplete_long_identifier"
        app.handle_event(key("<ctrl pgdn>")); // last line: "auto"
        app.handle_event(key("<end>"));
        app.handle_event(key("<ctrl space>"));
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(8, 1, None),
            "autocomplete_long_identifier"
        );

        // 9. `askrepkey` (`<alt f5>`): record `!`, press `<esc>`, enter `3` -> inserts `!!!`
        app.handle_event(key("<alt f5>"));
        assert!(app.repkey_recording);
        app.handle_event(ch_key('!'));
        app.handle_event(key("<esc>"));
        assert!(app.prompt.is_some());
        app.handle_event(key("<backspace>")); // clear default "2"
        app.handle_event(ch_key('3'));
        app.handle_event(key("<enter>"));
        assert!(
            app.vm.buffers.current().unwrap().get_text(8, 1, None).ends_with("!!!"),
            "askrepkey must repeat captured key 3 times!"
        );

        // 10. `askasave` & `killhist`
        app.run_named_macro_entry("Autosave");
        app.handle_event(key("<backspace>"));
        app.handle_event(ch_key('5'));
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.auto_save_mins, 5);
        assert!(!app.prompt_history.is_empty());
        app.run_named_macro_entry("Killhist");
        assert!(app.prompt_history.is_empty());

        // 11. Real-time Alarm firing (`check_alarms_at`)
        app.alarms.push(("14:30".into(), "Standup meeting".into()));
        assert!(app.check_alarms_at("14:29").is_empty());
        let fired = app.check_alarms_at("14:30");
        assert_eq!(fired.len(), 1);
        assert!(fired[0].contains("Standup meeting"));
        assert!(app.alarms.is_empty());

        // 12. FMGR `fmgr_name_case` ('u') & `fmgr_opt` (Fixed width when 'v' omitted) live refresh!
        app.config.fmgr_name_case = 'u';
        app.config.fmgr_opt = "dfh1".into();
        let fmgr_wid = app.open_file_manager(&tmp).unwrap();
        let fmgr_bid = app.host.wm.get(fmgr_wid).unwrap().buf_id.unwrap();
        let fmgr_lines: Vec<String> = (1..=app.vm.buffers.get(fmgr_bid).unwrap().line_count())
            .map(|r| app.vm.buffers.get(fmgr_bid).unwrap().get_text(r, 1, None))
            .collect();
        assert!(
            fmgr_lines.iter().any(|l| l.starts_with("LINKED.PRG")),
            "Fixed FMGR with fmgr_name_case='u' must place UPPERCASE filename first! Got: {fmgr_lines:?}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m17_defext_modlines_prompt_clip_i18n_history_and_fmgr_keys() {
        let tmp = std::env::temp_dir().join("aurora_rs_m17_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. `DefExt` probing + `BootOpt='n'` + `aurora.hst` persistence + `Language=7` (Italiano) via `aurora.cfg`!
        let prg = tmp.join("demo.prg");
        std::fs::write(&prg, "say 40 + 2\n").unwrap();
        let cfg = aurora_core::EditorConfig {
            boot_opt: 'n',
            language: 7, // Italiano (CONFIG.AML default!)
            ldate_opt: "$D $d $M $y".into(),
            mod_line_high: true,
            save_history: true,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        // Pre-seed `aurora.hst` and verify auto-load on boot!
        let mut seed_hist = std::collections::HashMap::new();
        seed_hist.insert("search".into(), vec!["needle_one".into(), "needle_two".into()]);
        crate::extras::save_prompt_history_file(&seed_hist, &tmp.join("aurora.hst")).unwrap();

        // Boot with no files -> BootOpt='n' opens an Edit window directly (not FMGR)!
        let mut app = AuroraApp::boot(&tmp, &tmp, &[], 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let boot_top = app.host.wm.top_window().unwrap();
        assert_eq!(app.host.wm.get(boot_top).unwrap().kind, aurora_tui::WindowKind::Edit);
        assert_eq!(app.prompt_history.get("search").unwrap().len(), 2);

        // 2. `DefExt`: opening extensionless `demo` resolves to `demo.prg`!
        let bare = tmp.join("demo");
        let wid_prg = app.open_edit_file(&bare).unwrap();
        assert!(
            app.host.wm.get(wid_prg).unwrap().title.ends_with("demo.prg"),
            "DefExt must resolve bare `demo` -> `demo.prg`!"
        );

        // 3. `<shift f10>` Compile Active AML Buffer & `<shift f11>` Run Active AML Buffer!
        app.handle_event(key("<shift f10>"));
        assert!(app.status_hint.contains("AML syntax OK"), "Got: {}", app.status_hint);
        app.handle_event(key("<shift f11>"));
        assert!(app.status_hint.contains("42"), "AML run must print 42, got: {}", app.status_hint);

        // 4. Modified-line tracking + highlighting toggle (`mod_line_high`) + `<ctrl f9>`/`<ctrl f10>`/`<center>`
        app.handle_event(key("<end>"));
        app.handle_event(ch_key(' '));
        let bid_prg = app.host.wm.get(wid_prg).unwrap().buf_id.unwrap();
        assert!(app.vm.buffers.get(bid_prg).unwrap().line(1).unwrap().flags.modified);
        assert!(app.host.wm.get(wid_prg).unwrap().highlight_modified);
        // Add lines so viewport scroll commands move `view_top`
        for i in 0..35 {
            app.vm.buffers.get_mut(bid_prg).unwrap().insert_line_after(1, format!("line {i}"));
        }
        app.goto_line_in_window(wid_prg, 25);
        app.handle_event(key("<ctrl f9>"));
        assert_eq!(app.host.wm.get(wid_prg).unwrap().view_top, 25);
        app.handle_event(key("<center>"));
        assert!(app.host.wm.get(wid_prg).unwrap().view_top < 25);
        app.handle_event(key("<ctrl f10>"));
        assert!(app.host.wm.get(wid_prg).unwrap().view_top <= 25);

        // 5. Prompt Clipboard (`<alt c>` copy mark into prompt, `<grey+>` copy prompt, `<alt .>` ASCII chart)
        app.goto_line_in_window(wid_prg, 1);
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt e>"));
        app.handle_event(key("<alt c>")); // inserts marked line 1 ("say 40 + 2 ") into prompt!
        assert!(app.prompt.as_ref().unwrap().input.starts_with("say 40 + 2"));
        app.handle_event(key("<grey+>")); // copies prompt input to clipboard
        assert!(app.vm.clipboards.get("").unwrap().starts_with("say 40 + 2"));
        app.handle_event(key("<alt .>")); // opens ASCII chart from prompt!
        assert!(app.ascii_chart.is_some());
        app.handle_event(key("<esc>"));
        app.handle_event(key("<esc>"));
        app.handle_event(key("<alt u>"));

        // 6. `<ctrl q><q>` classic `KBD.AML` alias for `askrepkey`!
        app.handle_event(key("<ctrl q>"));
        app.handle_event(ch_key('q'));
        assert!(app.repkey_recording);
        app.handle_event(key("<esc>"));

        // 7. 11-Language International `Longdate` (Italian Language=7 vs English default)
        let it_date = crate::macros::format_long_date_i18n(7, "$D $d $M $y");
        let en_date = crate::macros::format_long_date();
        let it_months = [
            "Gennaio", "Febbraio", "Marzo", "Aprile", "Maggio", "Giugno",
            "Luglio", "Agosto", "Settembre", "Ottobre", "Novembre", "Dicembre",
        ];
        assert!(
            it_months.iter().any(|m| it_date.contains(m)),
            "Italian Longdate must contain Italian month name: {it_date}"
        );
        assert!(!en_date.is_empty());

        // 8. File Manager `<ctrl enter>` (`fopen 'q'`) opens file AND closes File Manager window!
        let fmgr_wid = app.open_file_manager(&tmp).unwrap();
        let row_prg = app
            .fmgr_windows
            .get(&fmgr_wid)
            .unwrap()
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case("demo.prg"))
            .unwrap()
            + 1;
        let fmgr_cid = app.host.wm.get(fmgr_wid).unwrap().cursor_id.unwrap();
        app.vm.buffers.cursor_mut(fmgr_cid).unwrap().move_to(row_prg, 1);
        app.handle_event(key("<ctrl enter>"));
        assert!(
            !app.fmgr_windows.contains_key(&fmgr_wid),
            "FMGR <ctrl enter> (fopen 'q') must close the File Manager window!"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m18_tran_mouse_rac_savemac_trunclength_and_keys() {
        let tmp = std::env::temp_dir().join("aurora_rs_m18_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. Custom `TRAN.AML` (immediate `teh` -> `the`, delimited `ian*` -> `AURORA`, macro `dt`)
        //    + `SaveMac` (`aurora.mac`) + `TruncLength=10` + `MouMarkD='k'` (Column)
        std::fs::write(
            tmp.join("TRAN.AML"),
            "set \"teh\" \"the\"\nset \"ian*\" \"AURORA\"\nfunction dt\nend\n",
        )
        .unwrap();
        let cfg = aurora_core::EditorConfig {
            mou_mark_d: 'k',
            save_mac: true,
            trunc_length: 10,
            con_rpl: true,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        // Pre-seed `aurora.mac` and verify auto-load on boot!
        let mut assigned = std::collections::HashMap::new();
        assigned.insert("<alt f10>".into(), vec![ch_key('Z')]);
        crate::extras::save_key_macros_file(&[ch_key('Q')], &assigned, &tmp.join("aurora.mac")).unwrap();

        // Long single-line file (25 chars) -> `TruncLength=10` must split into 3 lines (10 + 10 + 5)!
        let long_f = tmp.join("long.txt");
        std::fs::write(&long_f, "0123456789ABCDEFGHIJKLMNO\n").unwrap();
        let existing_f = tmp.join("existing.txt");
        std::fs::write(&existing_f, "FIRST LINE\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&long_f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        assert_eq!(app.recorded_macro.len(), 1);
        assert!(app.key_assigned_macros.contains_key("<alt f10>"));

        // Verify TruncLength=10 split 25-char line cleanly without marking dirty!
        let b_long = app.vm.buffers.current().unwrap();
        assert_eq!(b_long.line_count(), 3);
        assert_eq!(b_long.get_text(1, 1, None), "0123456789");
        assert_eq!(b_long.get_text(2, 1, None), "ABCDEFGHIJ");
        assert_eq!(b_long.get_text(3, 1, None), "KLMNO");
        assert!(!b_long.changed);

        // 2. Full `TRAN.AML` engine: immediate expansion (`teh` -> `the` right on `h`),
        //    `*`-delimited (`ian` stays `ian` until space -> `AURORA `)!
        let top = app.host.wm.top_window().unwrap();
        app.host.wm.get_mut(top).unwrap().settings.translate = true;
        app.handle_event(key("<ctrl pgdn>"));
        app.handle_event(key("<end>"));
        app.handle_event(key("<enter>")); // new empty line 4
        for c in "teh".chars() {
            app.handle_event(ch_key(c));
        }
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(4, 1, None),
            "the",
            "Immediate TRAN.AML rule `teh` must expand immediately without waiting for space!"
        );
        app.handle_event(ch_key(' '));
        for c in "ian".chars() {
            app.handle_event(ch_key(c));
        }
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(4, 1, None),
            "the ian",
            "Delimited TRAN.AML rule `ian*` must NOT expand before delimiter!"
        );
        app.handle_event(ch_key(' '));
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(4, 1, None),
            "the AURORA ",
            "Delimited TRAN.AML rule `ian*` must expand on space!"
        );

        // 3. `MOUSE.AML`: `<ldouble>` respects `MouMarkD='k'` (Column), `<ltriple>` marks word!
        app.render();
        let cr = app.host.wm.get(top).unwrap().client_rect();
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<ldouble>".into(),
            x: (cr.x1 + 1) as u16,
            y: cr.y1 as u16,
        });
        let mid_d = app.vm.buffers.current_mark_id().unwrap();
        assert_eq!(app.vm.buffers.mark(mid_d).unwrap().kind, aurora_buffer::MarkType::Column);
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<ltriple>".into(),
            x: (cr.x1 + 1) as u16,
            y: cr.y1 as u16,
        });
        let mid_t = app.vm.buffers.current_mark_id().unwrap();
        assert_eq!(app.vm.buffers.mark(mid_t).unwrap().kind, aurora_buffer::MarkType::Char);
        app.handle_event(key("<alt u>"));

        // 4. `Replace / Append / Cancel` (`rac`) Save Block conflict dialog -> choose `Append` ('a')!
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt l>")); // mark line 1 ("0123456789")
        app.open_prompt(
            crate::app::PromptKind::SaveBlockAs,
            "Save block:",
            &existing_f.to_string_lossy(),
            "save",
        );
        app.handle_event(key("<enter>"));
        assert!(app.confirm.is_some(), "Saving block onto existing file must open Replace/Append/Cancel!");
        assert_eq!(app.confirm.as_ref().unwrap().buttons, vec!["Replace", "Append", "Cancel"]);
        app.handle_event(ch_key('a')); // Append!
        let appended = std::fs::read_to_string(&existing_f).unwrap();
        assert!(
            appended.contains("FIRST LINE") && appended.contains("0123456789"),
            "Append must preserve existing content and append block! Got: {appended:?}"
        );

        // 5. `<shift f12>` (`pickmacro`) & `<ctrl f1>` (`togglemode`) & `TranEdit` hot-reload!
        app.handle_event(key("<shift f12>"));
        assert!(app.popup.is_some());
        app.handle_event(key("<esc>"));
        app.handle_event(key("<ctrl f1>"));
        assert!(app.host.wm.get(top).unwrap().has_toolbar);
        assert!(app.host.wm.get(top).unwrap().settings.show_ruler);

        app.run_named_macro_entry("TranEdit");
        assert!(app.vm.buffers.current().unwrap().name.ends_with("TRAN.AML"));
        app.handle_event(key("<f3>")); // Save triggers hot-reload!
        assert!(app.status_hint.contains("reloaded TRAN.AML"), "Got: {}", app.status_hint);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m19_v100_seven_styles_22_syntaxes_and_config_aml_behaviors() {
        let tmp = std::env::temp_dir().join("aurora_rs_m19_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. Verify all 7/7 classic STYLE/*.AML keyboard profiles & 22 built-in syntax languages!
        assert_eq!(crate::macros::EditorKeyStyle::all().len(), 7);
        assert_eq!(
            crate::macros::EditorKeyStyle::from_name("MultiEdit"),
            Some(crate::macros::EditorKeyStyle::MultiEdit)
        );
        assert_eq!(
            crate::macros::EditorKeyStyle::from_name("WordPerfect"),
            Some(crate::macros::EditorKeyStyle::WordPerfect)
        );
        assert_eq!(aurora_syntax::builtins::supported_languages().len(), 22);
        assert!(aurora_syntax::builtins::for_extension("asm").is_some());
        assert!(aurora_syntax::builtins::for_extension("pas").is_some());
        assert!(aurora_syntax::builtins::for_extension("cbl").is_some());
        assert!(aurora_syntax::builtins::for_extension("f90").is_some());
        assert!(aurora_syntax::builtins::for_extension("lsp").is_some());
        assert!(aurora_syntax::builtins::for_extension("makefile").is_some());

        // 2. `CONFIG.AML` / `aurora.cfg` full behavior flags:
        //    MultCopy=0, CurHigh=0, CopyLine=1, DelLine=1, BakOvl=1, EOTLine, ExitOpen=1, ConTch=1, LineDlm=1E, NameStyle=u
        let cfg = aurora_core::EditorConfig {
            mult_copy: false,
            cur_high: false,
            copy_line: true,
            del_line: true,
            bak_ovl: true,
            eot_line: "=== FIN ===".into(),
            exit_open: true,
            con_tch: true,
            line_dlm: "1E".into(),
            name_style: 'u',
            ..Default::default()
        };
        assert_eq!(cfg.default_line_ending(), aurora_core::LineEnding::Custom1(0x1E));
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        let f1 = tmp.join("alpha.asm");
        std::fs::write(&f1, "MOV AX, 1\nRET\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f1), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let w1 = app.host.wm.top_window().unwrap();

        // Check EOTLine, CurHigh=false, NameStyle='u' (UPPERCASE title), and Assembly syntax loaded!
        assert_eq!(app.host.wm.get(w1).unwrap().eot_string, "=== FIN ===");
        assert!(!app.host.wm.get(w1).unwrap().highlight_cursor_line);
        assert!(app.host.wm.get(w1).unwrap().title.ends_with("ALPHA.ASM"));
        assert!(app.host.wm.get(w1).unwrap().syntax_obj.is_some());

        // 3. `MultCopy=false`: opening `f1` again reuses `w1` instead of creating a duplicate!
        let w1_again = app.open_edit_file(&f1).unwrap();
        assert_eq!(w1_again, w1, "MultCopy=false must focus existing open window!");

        // 4. `CopyLine` (`<alt c>` without mark duplicates line) & `DelLine` (`<alt d>` without mark deletes line)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt c>"));
        assert_eq!(app.vm.buffers.current().unwrap().line_count(), 3);
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "MOV AX, 1");
        app.handle_event(key("<alt d>"));
        assert_eq!(app.vm.buffers.current().unwrap().line_count(), 2);

        // 5. `BakOvl=true` in Overstrike mode replaces previous char with space without shifting left!
        app.handle_event(key("<ins>")); // Overstrike mode
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<right>")); // col 2 (on 'O')
        app.handle_event(key("<backspace>")); // replaces col 1 ('M') with ' ' -> " OV AX, 1"
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), " OV AX, 1");

        // 6. Custom 1-byte `LineDlm` (`0x1E`) applied to newly created buffers!
        let w_new = app.open_new_edit().unwrap();
        let b_new = app.host.wm.get(w_new).unwrap().buf_id.unwrap();
        assert_eq!(app.vm.buffers.get(b_new).unwrap().line_ending, aurora_core::LineEnding::Custom1(0x1E));
        app.handle_event(key("<alt q>")); // close new.txt

        // 7. `ExitOpen=true`: closing the last window opens FMGR + Open Prompt instead of quitting!
        app.handle_event(key("<alt q>"));
        if app.confirm.is_some() {
            app.handle_event(ch_key('n')); // discard edits to alpha.asm
        }
        assert!(!app.should_quit, "ExitOpen=true must NOT quit when last window closes!");
        assert!(app.prompt.is_some(), "ExitOpen=true must open the Open Prompt!");
        app.handle_event(key("<esc>")); // close Open Prompt -> now on FMGR!

        // 8. `ConTch=true`: FMGR `Shift+T` opens Touch confirmation dialog!
        let fmgr_w = app.host.wm.top_window().unwrap();
        let row_asm = app
            .fmgr_windows
            .get(&fmgr_w)
            .unwrap()
            .entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case("alpha.asm"))
            .unwrap()
            + 1;
        let fmgr_cid = app.host.wm.get(fmgr_w).unwrap().cursor_id.unwrap();
        app.vm.buffers.cursor_mut(fmgr_cid).unwrap().move_to(row_asm, 1);
        app.handle_event(ch_key('T'));
        assert!(app.confirm.is_some(), "ConTch=true must prompt before Touch!");
        app.handle_event(ch_key('y'));
        assert!(app.status_hint.contains("Touched 1 file(s)"), "Got: {}", app.status_hint);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m20_paired_comments_enter_modes_angle_match_auto_reformat_openopt_and_tabs() {
        let tmp = std::env::temp_dir().join("aurora_rs_m20_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // Configure `OpenOpt='h'` (horz tile), `TabOpt="ar"` (visible ASCII-9 glyph + real `\t`), `EnterIns='i'`, `EnterOvl='n'`
        let cfg = aurora_core::EditorConfig {
            open_opt: 'h',
            tab_opt: "ar".into(),
            enter_ins: 'i',
            enter_ovl: 'n',
            rmargin: 20,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        let html_f = tmp.join("page.html");
        std::fs::write(
            &html_f,
            "<div>hello</div>\n<p>world</p>\n\nalpha beta gamma delta epsilon zeta\n",
        )
        .unwrap();
        let pas_f = tmp.join("unit.pas");
        std::fs::write(&pas_f, "writeln('ok');\nsecond line\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&html_f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Paired `oncomment` (`<!-- ... -->`) on HTML + auto-advance down + untoggle!
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt f1>"));
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(1, 1, None),
            "<!-- <div>hello</div> -->"
        );
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row,
            2,
            "Single-line <alt f1> must advance cursor down 1 row!"
        );
        app.handle_event(key("<up>"));
        app.handle_event(key("<alt f1>")); // uncomment!
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(1, 1, None),
            "<div>hello</div>"
        );

        // 2. Angle-bracket `gotomatch` (`<alt f3>` on `<` of `<div>` jumps to `>` at col 5!)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt f3>"));
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.col,
            5
        );

        // 3. Auto-paragraph reformat (`<alt r>`) WITHOUT mark (RMargin=20 wraps line 4 into multiple lines!)
        let top = app.host.wm.top_window().unwrap();
        app.goto_line_in_window(top, 4);
        let before_lines = app.vm.buffers.current().unwrap().line_count();
        app.handle_event(key("<alt r>"));
        assert!(
            app.vm.buffers.current().unwrap().line_count() > before_lines,
            "Unmarked <alt r> must auto-reformat enclosing paragraph to RMargin=20!"
        );

        // 4. `TabOpt="ar"`: `<tab>` inserts genuine `\t` AND renders CP437 `'○'` glyph on screen!
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<tab>"));
        assert!(
            app.vm.buffers.current().unwrap().get_text(1, 1, None).starts_with('\t'),
            "TabOpt 'r' must insert genuine '\\t'!"
        );
        app.render();
        let snap = app.host.screen.snapshot_text();
        assert!(
            snap.iter().any(|l| l.contains('○')),
            "TabOpt 'a' must render visible CP437 '○' tab glyph!"
        );

        // 5. `EnterIns='i'` (insert blank line without splitting trailing text!) & `EnterOvl='n'` (move down without modifying!)
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<right>")); // col 2, right before `<div>hello</div>`
        app.handle_event(key("<enter>")); // EnterIns='i': does NOT split line 1!
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(1, 1, None),
            "\t<div>hello</div>"
        );
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "\t");

        // 6. `OpenOpt='h'` tiles horizontally when opening a 2nd Edit window (`unit.pas`) + Pascal `{...}` comment!
        let w2 = app.open_edit_file(&pas_f).unwrap();
        assert!(!app.host.wm.get(w2).unwrap().maximized, "OpenOpt='h' must tile instead of maximizing!");
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<alt f1>"));
        assert_eq!(
            app.vm.buffers.current().unwrap().get_text(1, 1, None),
            "{writeln('ok');}"
        );
        // EnterOvl='n': in Overstrike mode, Enter moves to line 2 without adding/splitting!
        app.handle_event(key("<ins>"));
        app.handle_event(key("<ctrl pgup>"));
        let lc_pas = app.vm.buffers.current().unwrap().line_count();
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.current().unwrap().line_count(), lc_pas);
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row,
            2
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m21_fmgr_intnl_reverse_sort_insabove_formatopt_tabopt_and_config_hub() {
        let tmp = std::env::temp_dir().join("aurora_rs_m21_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. `aurora.cfg` round-trip of `InsAbove` and `ThousandSep` (including space `' '`)
        let cfg = aurora_core::EditorConfig {
            ins_above: true,
            thousand_sep: ',',
            date_opt: "mdy".into(),
            date_sep: '/',
            time_opt: "12".into(),
            time_sep: '.',
            fmgr_opt: "vdf1".into(), // no 'h' => hide dotfiles
            tab_opt: "oh".into(),
            tab_width: 4,
            format_opt: "kr".into(),
            rmargin: 22,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();
        let mut reloaded = aurora_core::EditorConfig::default();
        assert!(reloaded.apply_config_file(&tmp.join("aurora.cfg")));
        assert!(reloaded.ins_above);
        assert_eq!(reloaded.thousand_sep, ',');

        // Space ThousandSep round-trip
        let sp_cfg = aurora_core::EditorConfig {
            thousand_sep: ' ',
            ..Default::default()
        };
        sp_cfg.save_config_file(&tmp.join("space.cfg")).unwrap();
        let mut sp_reloaded = aurora_core::EditorConfig::default();
        assert!(sp_reloaded.apply_config_file(&tmp.join("space.cfg")));
        assert_eq!(sp_reloaded.thousand_sep, ' ');

        // 2. Files for FMGR international formatting, hidden filtering & reverse sort
        let f_alpha = tmp.join("alpha.txt");
        let f_zeta = tmp.join("zeta.txt");
        let f_dot = tmp.join(".secret");
        std::fs::write(&f_alpha, vec![b'a'; 1234]).unwrap();
        std::fs::write(&f_zeta, "z\n").unwrap();
        std::fs::write(&f_dot, "hidden\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, &[], 100, 28).unwrap();
        app.host.use_os_clipboard = false;
        let fw = app.host.wm.top_window().unwrap();
        let fb = app.host.wm.get(fw).unwrap().buf_id.unwrap();
        let lines: Vec<String> = (1..=app.vm.buffers.get(fb).unwrap().line_count())
            .map(|r| app.vm.buffers.get(fb).unwrap().get_text(r, 1, None))
            .collect();
        // ThousandSep=',', DateSep='/', TimeSep='.', 12h ('a'/'p')
        assert!(
            lines.iter().any(|l| l.contains("1,234") && l.contains('/') && l.contains('.')),
            "Expected international FMGR format in {lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains('a') || l.contains('p')),
            "Expected 12-hour am/pm marker in {lines:?}"
        );
        // FmgrOpt without 'h' hides dotfiles (only if read_os_attrs marks dotfiles hidden on this OS)
        if app.fmgr_windows.get(&fw).unwrap().entries.iter().any(|e| e.hidden) {
            panic!("Hidden entry leaked when FmgrOpt lacks 'h'");
        }

        // Toggle reverse sort by triggering Name sort twice
        let first_before = app.fmgr_windows.get(&fw).unwrap().entries.iter().find(|e| !e.is_parent && !e.is_dir).unwrap().name.clone();
        app.handle_event(key("<alt n>")); // Name ascending (or toggles if already Name)
        if !app.fmgr_windows.get(&fw).unwrap().sort_descending {
            app.handle_event(key("<alt n>")); // Name descending
        }
        let fm = app.fmgr_windows.get(&fw).unwrap();
        assert!(fm.sort_descending);
        assert!(fm.status_right().contains("Sort:Name↓"), "Got: {}", fm.status_right());
        let first_after = fm.entries.iter().find(|e| !e.is_parent && !e.is_dir).unwrap().name.clone();
        assert_ne!(first_before, first_after, "Reverse Name sort must flip file order");

        // 3. Edit window: `InsAbove=true` on `<ctrl enter>`, `TabOpt='h'` outdent, `TabOpt='o'` overstrike
        let edit_f = tmp.join("edit.txt");
        std::fs::write(&edit_f, "    hello\n        world\n").unwrap();
        app.open_edit_file(&edit_f).unwrap();
        app.handle_event(key("<ctrl pgup>"));
        // `<ctrl enter>` inserts blank line ABOVE line 1 (AutoIndent ON copies 4 leading spaces!)
        app.handle_event(key("<ctrl enter>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "    ");
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "    hello");

        // Move to line 2 col 5 (4 leading spaces before 'hello') -> `<backspace>` outdents 4 spaces at once!
        app.handle_event(key("<down>"));
        let cid = app.vm.buffers.current_cursor_id().unwrap();
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(2, 5);
        app.handle_event(key("<backspace>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "hello");

        // Overstrike `<tab>` with `TabOpt="oh"` moves without overwriting characters!
        app.handle_event(key("<ins>")); // overstrike
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(2, 1);
        app.handle_event(key("<tab>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "hello");
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.col, 5);

        // Overstrike `<tab>` WITHOUT `'o'` overwrites characters with spaces!
        app.config.tab_opt = "".into();
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(2, 1);
        app.handle_event(key("<tab>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(2, 1, None), "    o");

        // 4. Interactive Config Hub (`CFG_SEC_EDITING2`, `CFG_SEC_DELIM`, `CFG_SEC_INTNL`, `MarginsTabs`)
        let mut form_e2 = config_hub::build_config_section_dialog(config_hub::CFG_SEC_EDITING2, &app.config);
        form_e2.fields[0].value = "i".into(); // EnterIns
        form_e2.fields[2].value = "c".into(); // OpenOpt
        form_e2.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_e2);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.enter_ins, 'i');
        assert_eq!(app.config.open_opt, 'c');

        let mut form_dlm = config_hub::build_config_section_dialog(config_hub::CFG_SEC_DELIM, &app.config);
        form_dlm.fields[0].value = "0A".into();
        form_dlm.fields[2].value = "=== EOT ===".into();
        form_dlm.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_dlm);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.line_dlm, "0A");
        assert_eq!(app.vm.buffers.current().unwrap().line_ending, aurora_core::LineEnding::Lf);
        let top_e = app.host.wm.top_window().unwrap();
        assert_eq!(app.host.wm.get(top_e).unwrap().eot_string, "=== EOT ===");

        // Margins & Tabs dialog updates `TabOpt` & `show_tab_glyph` live
        app.open_margins_tabs_dialog();
        if let Some(ref mut fd) = app.form_dialog {
            fd.fields[4].value = "ar".into();
            fd.fields[5].value = "krj".into();
            fd.focus = aurora_tui::FormFocus::OkButton;
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.tab_opt, "ar");
        assert_eq!(app.config.format_opt, "krj");
        assert!(app.host.wm.get(top_e).unwrap().show_tab_glyph);

        // `CFG_SEC_FMGR` with Show Hidden enabled updates FMGR live!
        let mut form_fm = config_hub::build_config_section_dialog(config_hub::CFG_SEC_FMGR, &app.config);
        form_fm.checks[5].checked = true; // Show hid
        form_fm.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_fm);
        app.handle_event(key("<enter>"));
        assert!(app.config.fmgr_opt.contains('h'));

        // `CFG_SEC_INTNL` updates `thousand_sep` and refreshes FMGR live!
        let mut form_in = config_hub::build_config_section_dialog(config_hub::CFG_SEC_INTNL, &app.config);
        form_in.fields[4].value = "_".into();
        form_in.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_in);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.thousand_sep, '_');
        let lines_after: Vec<String> = (1..=app.vm.buffers.get(fb).unwrap().line_count())
            .map(|r| app.vm.buffers.get(fb).unwrap().get_text(r, 1, None))
            .collect();
        assert!(
            lines_after.iter().any(|l| l.contains("1_234")),
            "CFG_SEC_INTNL must refresh live FMGR thousand_sep! Got: {lines_after:?}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m21_open_empty_fmgr_binary_undo_block_mark_transfer_and_undoable_marks() {
        let tmp = std::env::temp_dir().join("aurora_rs_m21_fixes_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let txt_f = tmp.join("notes.txt");
        std::fs::write(&txt_f, "line1\nline2\nline3\nline4\n").unwrap();
        let bin_f = tmp.join("sample.bin");
        let bin_orig: Vec<u8> = (0u8..32u8).collect();
        std::fs::write(&bin_f, &bin_orig).unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&txt_f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. `<ctrl c>` in Aurora style opens a cascaded COPY of the active Edit window (`copywin`)!
        let w_count_before = app.host.wm.window_count();
        app.handle_event(key("<ctrl c>"));
        assert_eq!(
            app.host.wm.window_count(),
            w_count_before + 1,
            "Aurora <ctrl c> must run copywin (Window -> Copy)!"
        );
        app.handle_event(key("<alt q>")); // close copied window

        // 2. Empty Open Prompt (`<alt e>` -> `<enter>`) opens File Manager (`USER.DOX` L800-806)!
        app.handle_event(key("<alt e>"));
        assert!(app.prompt.is_some());
        app.handle_event(key("<enter>"));
        assert_eq!(app.active_window_kind(), Some(WindowKind::FileManager));
        // Wildcard in Open Prompt (`*.txt`) opens File Manager with filter!
        app.handle_event(key("<alt e>"));
        for c in "*.txt".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        let fw = app.host.wm.top_window().unwrap();
        assert_eq!(
            app.fmgr_windows.get(&fw).unwrap().filter.as_deref(),
            Some("*.txt")
        );
        app.handle_event(key("<alt q>"));
        app.handle_event(key("<alt q>"));

        // 3. Binary file undo/redo restores `raw_bytes` and serialized bytes cleanly!
        let bw = app.open_edit_file_with_options(&bin_f, Some(16)).unwrap();
        let bbid = app.host.wm.get(bw).unwrap().buf_id.unwrap();
        app.handle_event(key("<ins>")); // overstrike
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(ch_key('Z'));
        assert_eq!(app.vm.buffers.get(bbid).unwrap().to_bytes()[0], b'Z');
        app.handle_event(key("<ctrl u>")); // undo!
        assert_eq!(app.vm.buffers.get(bbid).unwrap().to_bytes(), bin_orig);
        app.handle_event(key("<ctrl y>")); // redo!
        assert_eq!(app.vm.buffers.get(bbid).unwrap().to_bytes()[0], b'Z');
        app.handle_event(key("<ctrl u>")); // back to clean
        app.handle_event(key("<alt q>"));
        if app.confirm.is_some() {
            app.handle_event(ch_key('n'));
        }

        // 4. Copy block (`<alt c>`) moves selection onto copied block, and Undo removes ghost mark!
        let top_w = app.host.wm.top_window().unwrap();
        let bid = app.host.wm.get(top_w).unwrap().buf_id.unwrap();
        app.goto_line_in_window(top_w, 1);
        app.handle_event(key("<alt l>")); // open line mark at line 1
        app.handle_event(key("<down>")); // extend to line 2
        app.handle_event(key("<alt l>")); // close line mark 1..=2
        let mid = app.vm.buffers.current_mark_id().unwrap();
        let top_mark = app.vm.buffers.mark(mid).unwrap();
        assert_eq!(
            (top_mark.top(), top_mark.bottom()),
            (1, 2),
            "kind={:?} title={} lines={} cursor={:?} m={:?}",
            app.active_window_kind(),
            app.host.wm.get(top_w).unwrap().title,
            app.vm.buffers.get(bid).unwrap().line_count(),
            app.vm.buffers.cursor(app.host.wm.get(top_w).unwrap().cursor_id.unwrap()).map(|c| c.pos),
            top_mark
        );
        app.goto_line_in_window(top_w, 4);
        app.handle_event(key("<alt c>")); // copy rows 1..=2 after row 4 -> rows 5..=6 selected!
        let m_copied = app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap();
        assert_eq!((m_copied.top(), m_copied.bottom()), (5, 6));

        // Undo copy -> back to 4 lines and mark 1..=2; undo close -> open; undo open -> NO mark!
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.get(bid).unwrap().line_count(), 4);
        let m_undone = app.vm.buffers.mark(app.vm.buffers.current_mark_id().unwrap()).unwrap();
        assert_eq!((m_undone.top(), m_undone.bottom()), (1, 2));
        app.handle_event(key("<ctrl u>")); // undo close mark
        app.handle_event(key("<ctrl u>")); // undo open mark
        assert!(
            app.vm.buffers.current_mark_for_buf(bid).is_none(),
            "Undoing mark creation must clear mark so no ghost selection reappears!"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m22_win32_multimod_kbd_styles_literal_nul_mouse_undo_and_cursor_undo() {
        let tmp = std::env::temp_dir().join("aurora_rs_m22_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let cfg = aurora_core::EditorConfig {
            binary_length: 32,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();
        let f = tmp.join("demo.txt");
        std::fs::write(&f, "alpha\nbeta\ngamma\ndelta\n").unwrap();
        let bf = tmp.join("raw.bin");
        std::fs::write(&bf, b"ABCDEFGH").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. `<alt f10>` reopens last active menu bar index
        app.handle_event(key("<f10>"));
        app.handle_event(key("<right>"));
        app.handle_event(key("<right>")); // bar_index = 2
        app.handle_event(key("<esc>"));
        app.handle_event(key("<alt f10>"));
        assert_eq!(app.host.wm.active_menu.as_ref().unwrap().bar_index, 2);
        app.handle_event(key("<esc>"));

        // 2. `<alt t>` enables toolbar on Edit window
        let top_e = app.host.wm.top_window().unwrap();
        app.handle_event(key("<alt t>"));
        assert!(app.host.wm.get(top_e).unwrap().has_toolbar);

        // 3. `<ctrl v>` in Aurora style opens `Macro Expression:` prompt (`askeval`)
        app.handle_event(key("<ctrl v>"));
        assert_eq!(app.prompt.as_ref().unwrap().kind, app::PromptKind::MacroExpression);
        app.handle_event(key("<esc>"));

        // 4. Cursor restoration on Undo/Redo (`USER.DOX` L1531)
        let cid = app.host.wm.get(top_e).unwrap().cursor_id.unwrap();
        app.goto_line_in_window(top_e, 1);
        app.handle_event(ch_key('X'));
        app.handle_event(ch_key('Y'));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos, aurora_core::Position::new(1, 3));
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos, aurora_core::Position::new(1, 2));
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos, aurora_core::Position::new(1, 1));
        app.handle_event(key("<ctrl y>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos, aurora_core::Position::new(1, 2));
        app.handle_event(key("<ctrl u>")); // clean

        // 5. Undoable mouse double-click mark
        let bid = app.host.wm.get(top_e).unwrap().buf_id.unwrap();
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<ldouble>".into(),
            x: 2,
            y: 3,
        });
        assert!(app.vm.buffers.current_mark_for_buf(bid).is_some());
        app.handle_event(key("<ctrl u>"));
        assert!(
            app.vm.buffers.current_mark_for_buf(bid).is_none(),
            "Undoing mouse double-click mark must clear mark!"
        );

        // 6. Expanded WordStar diamond navigation (`<ctrl e>` Up, `<ctrl x>` Down)
        app.key_style = macros::EditorKeyStyle::WordStar;
        app.goto_line_in_window(top_e, 2);
        app.handle_event(key("<ctrl e>")); // Up -> row 1
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 1);
        app.handle_event(key("<ctrl x>")); // Down -> row 2
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 2);
        app.key_style = macros::EditorKeyStyle::Aurora;

        // 7. Binary `NUL` (`0x00`) literal via `<ctrl [>` + `<shift f1>` in overstrike mode
        let bw = app.open_edit_file_with_options(&bf, Some(8)).unwrap();
        let bbid = app.host.wm.get(bw).unwrap().buf_id.unwrap();
        app.handle_event(key("<ins>")); // overstrike
        app.handle_event(key("<ctrl pgup>"));
        app.handle_event(key("<ctrl [>"));
        app.handle_event(key("<shift f1>"));
        assert_eq!(app.vm.buffers.get(bbid).unwrap().to_bytes()[0], 0x00);
        assert_eq!(app.vm.buffers.get(bbid).unwrap().to_bytes()[1], b'B');

        // 8. `Open Binary..` prefill uses `config.binary_length` (32, not hardcoded 16)
        app.handle_event(key("<alt q>"));
        if app.confirm.is_some() {
            app.handle_event(ch_key('n'));
        }
        let fm_w = app.open_file_manager(&tmp).unwrap();
        app.handle_event(key("<alt t>")); // focus drive bar
        assert!(app.fmgr_drive_focus.is_some());
        app.handle_event(key("<esc>")); // exit drive bar
        let _ = fm_w;
        app.handle_event(ch_key('B'));
        assert!(
            app.prompt.as_ref().unwrap().input.ends_with("/b32"),
            "Expected /b32 prefill, got: {}",
            app.prompt.as_ref().unwrap().input
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m23_live_aml_kbd_config_search_sort_prt_insabove_and_wordstar_chords() {
        let tmp = std::env::temp_dir().join("aurora_rs_m23_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let cfg = aurora_core::EditorConfig {
            search_opt: "i".into(),
            sort_opt: "idn".into(),
            line_style: 2,
            vid_str: ".".into(),
            auto_save_secs: 45,
            ins_above: true,
            prt_dev: "custom_prn.txt".into(),
            prt_pag: 55,
            prt_cop: 3,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();
        let f = tmp.join("ws.txt");
        std::fs::write(&f, "one\ntwo\nthree\nfour\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Remaining `CONFIG.AML` options hydrated & active at boot
        assert!(app.search_opts.ignore_case);
        assert!(!app.search_opts.regexp);
        assert_eq!(app.config.sort_opt, "idn");
        assert_eq!(app.line_draw, linedraw::LineDrawStyle::Double);
        assert_eq!(app.host.wm.bg_char, '.');
        assert_eq!(app.config.auto_save_secs, 45);
        assert_eq!(app.host.print_cfg.device, "custom_prn.txt");
        assert_eq!(app.host.print_cfg.page_lines, 55);
        assert_eq!(app.host.print_cfg.copies, 3);
        app.line_draw = linedraw::LineDrawStyle::Off;

        // 2. Live AML `key <alt f7>` runtime override executes immediately over native binding!
        app.vm
            .eval_source(
                "live_override.aml",
                "object edit\nkey <alt f7>\n    say \"LIVE_KBD_OK\"\nend\n",
                &mut app.host,
            )
            .unwrap();
        assert!(app.vm.has_runtime_key_override("edit", "<alt f7>"));
        app.handle_event(key("<alt f7>"));
        let top_w = app.host.wm.top_window().unwrap();
        assert_eq!(app.host.wm.get(top_w).unwrap().status_msg, "LIVE_KBD_OK");

        // 3. WordStar `<ctrl k>` (`b`/`k`/`c`/`h`) & `InsAbove=true` (`begabove` inserts ABOVE cursor!)
        app.key_style = macros::EditorKeyStyle::WordStar;
        app.goto_line_in_window(top_w, 1);
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('b')); // open line mark at line 1
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('k')); // close line mark on line 1 ("one")
        app.goto_line_in_window(top_w, 3); // on "three"
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('c')); // copy "one" ABOVE "three" because InsAbove=true!
        assert_eq!(app.vm.buffers.current().unwrap().get_text(3, 1, None), "one");
        assert_eq!(app.vm.buffers.current().unwrap().get_text(4, 1, None), "three");
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('h')); // unmark
        assert!(app.vm.buffers.current_mark_id().is_none());

        // WordStar `<ctrl q><r>` (file top) + `<ctrl q><y>` (erase to EOL)
        app.handle_event(key("<ctrl q>"));
        app.handle_event(ch_key('r'));
        assert_eq!(
            app.vm.buffers.cursor(app.vm.buffers.current_cursor_id().unwrap()).unwrap().pos.row,
            1
        );
        app.handle_event(key("<ctrl q>"));
        app.handle_event(ch_key('y'));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "");

        // WordStar `<ctrl q><f>` opens Find dialog
        app.handle_event(key("<ctrl q>"));
        app.handle_event(ch_key('f'));
        assert!(app.form_dialog.is_some());
        app.handle_event(key("<esc>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m24_live_aml_prefix_chords_window_styles_replace_opt_save_dialog_open_flags_and_prompt_words() {
        let tmp = std::env::temp_dir().join("aurora_rs_m24_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let cfg = aurora_core::EditorConfig {
            edit_style: "mtr2".into(),
            fmgr_style: "nsv1".into(),
            search_opt: "ib".into(),
            replace_opt: "iw".into(),
            save_dialog: false,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();
        let f = tmp.join("m24.txt");
        std::fs::write(&f, "alpha\nbeta\ngamma\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Window chrome styles (`EditStyle="mtr2"` and `FmgrStyle="nsv1"`)
        let top_e = app.host.wm.top_window().unwrap();
        {
            let w = app.host.wm.get(top_e).unwrap();
            assert!(w.has_menubar, "EditStyle 'm' must enable menubar");
            assert!(w.has_toolbar, "EditStyle 't' must enable toolbar");
            assert!(w.settings.show_ruler, "EditStyle 'r' must enable ruler");
            assert_eq!(w.border, aurora_tui::BorderStyle::DOUBLE, "EditStyle '2' must set double border");
        }
        let fm_w = app.open_file_manager(&tmp).unwrap();
        {
            let fw = app.host.wm.get(fm_w).unwrap();
            assert!(!fw.has_menubar, "FmgrStyle without 'm' must hide menubar");
            assert!(fw.has_vscroll, "FmgrStyle 'v' must enable vertical scrollbar");
            assert_eq!(fw.border, aurora_tui::BorderStyle::SINGLE, "FmgrStyle '1' must set single border");
        }
        app.handle_event(key("<alt q>")); // back to Edit window

        // 2. `SearchOpt` block flag at boot + `SaveDialog=false` + `ReplaceOpt="iw"`
        assert!(app.search_block_only, "SearchOpt containing 'b' must set search_block_only");
        app.last_search = "old_query".into();
        app.last_replace = "old_repl".into();
        app.open_find_dialog();
        {
            let fd = app.form_dialog.as_ref().unwrap();
            assert_eq!(fd.fields[0].value, "", "SaveDialog=false must clear previous Find field");
            assert!(fd.checks[0].checked, "SearchOpt 'i' must check ignore_case");
            assert!(!fd.checks[1].checked, "SearchOpt without 'x' must uncheck regexp");
            assert!(fd.checks[4].checked, "SearchOpt 'b' must check block_only");
        }
        app.handle_event(key("<esc>"));

        app.open_replace_dialog();
        {
            let rd = app.form_dialog.as_ref().unwrap();
            assert_eq!(rd.fields[0].value, "", "SaveDialog=false must clear previous Replace search");
            assert_eq!(rd.fields[1].value, "", "SaveDialog=false must clear previous Replace value");
            assert!(rd.checks[0].checked, "ReplaceOpt 'i' must check ignore_case");
            assert!(rd.checks[2].checked, "ReplaceOpt 'w' must check whole_word");
            assert!(!rd.checks[4].checked, "ReplaceOpt without 'a' must uncheck Replace All");
        }
        app.handle_event(key("<esc>"));

        // 3. Live AML multi-key prefix chord (`key <ctrl j><z>`)
        app.vm
            .eval_source(
                "live_chord.aml",
                "object edit\nkey <ctrl j><z>\n    say \"LIVE_CHORD_OK\"\nend\n",
                &mut app.host,
            )
            .unwrap();
        assert!(app.vm.has_runtime_prefix_chord("edit", "<ctrl j>"));
        app.handle_event(key("<ctrl j>"));
        assert_eq!(app.pending_prefix.as_deref(), Some("<ctrl j>"));
        app.handle_event(ch_key('z'));
        assert_eq!(app.host.wm.get(top_e).unwrap().status_msg, "LIVE_CHORD_OK");

        // 4. Open Prompt `/r` (reload in place) and `/n` (force new empty buffer)
        std::fs::write(&f, "reloaded_line\n").unwrap();
        app.handle_event(key("<alt e>"));
        for c in format!("{}/r", f.display()).chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "reloaded_line");

        let count_before = app.host.wm.window_count();
        app.handle_event(key("<alt e>"));
        for c in format!("{}/n", f.display()).chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.host.wm.window_count(), count_before + 1);
        assert_eq!(app.vm.buffers.current().unwrap().get_text(1, 1, None), "");

        // 5. Prompt word editing (`<ctrl left>`, `<ctrl right>`, `<ctrl backspace>`, `<ctrl del>`, `<ctrl u>`)
        app.handle_event(key("<alt e>"));
        for c in "one two three".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<ctrl left>")); // before "three"
        assert_eq!(app.prompt.as_ref().unwrap().cursor, 8);
        app.handle_event(key("<ctrl backspace>")); // deletes "two "
        assert_eq!(app.prompt.as_ref().unwrap().input, "one three");
        assert_eq!(app.prompt.as_ref().unwrap().cursor, 4);
        app.handle_event(key("<ctrl left>")); // before "one"
        assert_eq!(app.prompt.as_ref().unwrap().cursor, 0);
        app.handle_event(key("<ctrl right>")); // after "one " -> before "three"
        assert_eq!(app.prompt.as_ref().unwrap().cursor, 4);
        app.handle_event(key("<ctrl del>")); // deletes "three"
        assert_eq!(app.prompt.as_ref().unwrap().input, "one ");
        app.handle_event(key("<ctrl u>")); // clears line
        assert_eq!(app.prompt.as_ref().unwrap().input, "");
        assert_eq!(app.prompt.as_ref().unwrap().cursor, 0);
        app.handle_event(key("<esc>"));

        // 6. Config Hub expanded section `CFG_SEC_SEARCH_STYLE`, `AutoSec`, and `VidStr`
        let mut form_sv = config_hub::build_config_section_dialog(config_hub::CFG_SEC_SAVING, &app.config);
        form_sv.fields[5].value = "90".into();
        form_sv.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_sv);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.auto_save_secs, 90);

        let mut form_dlm = config_hub::build_config_section_dialog(config_hub::CFG_SEC_DELIM, &app.config);
        form_dlm.fields[3].value = "#".into();
        form_dlm.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_dlm);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.vid_str, "#");
        assert_eq!(app.host.wm.bg_char, '#');

        let mut form_ss = config_hub::build_config_section_dialog(config_hub::CFG_SEC_SEARCH_STYLE, &app.config);
        form_ss.fields[0].value = "ix".into();
        form_ss.fields[3].value = "3".into(); // DoubleHorz
        form_ss.fields[4].value = "n".into(); // hide menubar/toolbar
        form_ss.checks[0].checked = true; // Save Dlg
        form_ss.focus = aurora_tui::FormFocus::OkButton;
        app.form_dialog = Some(form_ss);
        app.handle_event(key("<enter>"));
        assert_eq!(app.config.search_opt, "ix");
        assert_eq!(app.line_draw, linedraw::LineDrawStyle::DoubleHorz);
        assert!(app.config.save_dialog);
        assert!(!app.host.wm.get(top_e).unwrap().has_menubar);
        assert!(!app.host.wm.get(top_e).unwrap().has_toolbar);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m25_host_ui_builtins_extended_shift_marks_goto_col_and_fmgr_batch_open() {
        let tmp = std::env::temp_dir().join("aurora_rs_m25_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let sub = tmp.join("sub");
        std::fs::create_dir_all(&sub).unwrap();

        let f1 = tmp.join("alpha.txt");
        let f2 = tmp.join("beta.rs");
        std::fs::write(&f1, "line one\nalpha two\nline three\nalpha four\n").unwrap();
        std::fs::write(&f2, "fn main() {}\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f1), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Real `TuiHost::call_ui_builtin` implementations
        let aml_src = r#"
            object edit
            function test_ui
                w = createwindow 2 2 40 12
                setborder "2"
                b = getborder
                setcolor 1 31
                c = getcolor 1
                setdisplay 0
                setdisplay 1
                setframe "1s"
                hilite 4 5 5 46
                return b + ":" + c
            end
        "#;
        app.vm.eval_source("m25_ui.aml", aml_src, &mut app.host).unwrap();
        let res = app
            .vm
            .invoke_on_object("edit", "test_ui", vec![], &mut app.host)
            .unwrap()
            .unwrap();
        assert_eq!(res.to_aml_string(), "2:31");
        let created_win = app.host.target_win.unwrap();
        {
            let cw = app.host.wm.get(created_win).unwrap();
            assert!(!cw.maximized);
            assert_eq!(cw.rect.x1, 2);
            assert_eq!(cw.rect.y1, 2);
            assert_eq!(cw.rect.x2, 40);
            assert_eq!(cw.rect.y2, 12);
            assert!(cw.has_shadow);
        }
        assert_eq!(app.host.screen.get_cell(5, 5).unwrap().attr.0, 46);
        assert!(app.host.screen.display_enabled);
        app.host.wm.destroy_window(created_win);
        app.host.wm.set_palette(aurora_core::AuroraPalette::default());

        // 2. Extended Shift/Ctrl+Shift stream marks, `<ctrl shift l>` reverse search, and CUA `<ctrl shift z>` Redo
        let top_e = app.host.wm.top_window().unwrap();
        let cid = app.host.wm.get(top_e).unwrap().cursor_id.unwrap();
        app.goto_line_in_window(top_e, 1);
        app.handle_event(key("<ctrl shift right>"));
        assert!(app.vm.buffers.current_mark_id().is_some());
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.col, 6);
        app.handle_event(key("<shift pgdn>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 4);
        app.handle_event(key("<ctrl shift pgup>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos, aurora_core::Position::new(1, 1));
        app.handle_event(key("<alt u>"));

        // Reverse repeat search with `<ctrl shift l>`
        app.last_search = "alpha".into();
        app.search_opts.reverse = false;
        app.goto_line_in_window(top_e, 3);
        app.handle_event(key("<ctrl shift l>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 2);

        // CUA `<ctrl shift z>` Redo
        app.key_style = macros::EditorKeyStyle::Cua;
        app.handle_event(ch_key('X'));
        assert!(app.vm.buffers.current().unwrap().get_text(2, 1, None).contains('X'));
        app.handle_event(key("<ctrl z>")); // Undo
        assert!(!app.vm.buffers.current().unwrap().get_text(2, 1, None).contains('X'));
        app.handle_event(key("<ctrl shift z>")); // Redo
        assert!(app.vm.buffers.current().unwrap().get_text(2, 1, None).contains('X'));
        app.handle_event(key("<ctrl z>")); // restore clean
        app.key_style = macros::EditorKeyStyle::Aurora;

        // 3. `GotoLine` (`<ctrl j>`) with column suffix (`2:4`, `3,2`, `+1`, `-2`)
        for (spec, exp_row, exp_col) in [("2:4", 2, 4), ("3,2", 3, 2), ("+1", 4, 1), ("-2", 2, 1)] {
            app.handle_event(key("<ctrl j>"));
            for c in spec.chars() {
                app.handle_event(ch_key(c));
            }
            app.handle_event(key("<enter>"));
            assert_eq!(
                app.vm.buffers.cursor(cid).unwrap().pos,
                aurora_core::Position::new(exp_row, exp_col),
                "GotoLine '{spec}' mismatch"
            );
        }

        // 4. FMGR batch open (`Enter` on marked files), `Shift+E` (sort ext), `Shift+G` (stats), `<ctrl enter>` on subdir
        let fm_w = app.open_file_manager(&tmp).unwrap();
        let fcid = app.host.wm.get(fm_w).unwrap().cursor_id.unwrap();
        app.handle_event(ch_key('E')); // Sort by Extension
        assert_eq!(app.fmgr_windows.get(&fm_w).unwrap().sort, fmgr::FmgrSort::Extension);

        // Find and mark both files
        let file_rows: Vec<usize> = app
            .fmgr_windows
            .get(&fm_w)
            .unwrap()
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| (!e.is_dir).then_some(i + 1))
            .collect();
        assert_eq!(file_rows.len(), 2);
        let wins_before = app.host.wm.window_count();
        for r in file_rows {
            app.vm.buffers.cursor_mut(fcid).unwrap().move_to(r, 1);
            app.handle_event(ch_key(' '));
        }
        app.handle_event(key("<enter>")); // Batch open both marked files!
        assert_eq!(app.host.wm.window_count(), wins_before + 2);

        // Switch back to FMGR and check `<ctrl enter>` on subdirectory opens a 2nd FMGR window
        app.bring_window_to_front_with_focus(fm_w);
        app.handle_event(key("<alt u>")); // unmark all
        let sub_row = app
            .fmgr_windows
            .get(&fm_w)
            .unwrap()
            .entries
            .iter()
            .position(|e| e.name == "sub")
            .unwrap()
            + 1;
        app.vm.buffers.cursor_mut(fcid).unwrap().move_to(sub_row, 1);
        let fmgr_before = app.fmgr_windows.len();
        app.handle_event(key("<ctrl enter>"));
        assert_eq!(app.fmgr_windows.len(), fmgr_before + 1);

        // `Shift+G` opens FMGR Statistics scratch window
        app.handle_event(ch_key('G'));
        let stat_top = app.host.wm.top_window().unwrap();
        assert!(app.host.wm.get(stat_top).unwrap().title.contains("Statistics"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m26_reverse_search_col1_undoable_cut_search_opts_copywin_tabwidth_and_insabove_insert() {
        let tmp = std::env::temp_dir().join("aurora_rs_m26_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let f = tmp.join("m26.txt");
        let ins_f = tmp.join("snippet.txt");
        std::fs::write(&f, "line one\nalpha two\nALPHA three\nalpha four\n").unwrap();
        std::fs::write(&ins_f, "INS_A\nINS_B\n").unwrap();

        let cfg = aurora_core::EditorConfig {
            tab_width: 8,
            edit_style: "mt".into(),
            tab_opt: "a".into(),
            eot_line: "=== END ===".into(),
            ins_above: true,
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let top_e = app.host.wm.top_window().unwrap();
        let bid = app.host.wm.get(top_e).unwrap().buf_id.unwrap();
        let cid = app.host.wm.get(top_e).unwrap().cursor_id.unwrap();

        // 1. Reverse search from col 1 of row 4 ("alpha four") jumps to row 3 ("ALPHA three") with ignore_case,
        //    then to row 2 ("alpha two"), and at (1, 1) reports "Not found".
        app.last_search = "alpha".into();
        app.search_opts = aurora_regex::SearchOptions::from_aml_flags("i");
        app.goto_line_in_window(top_e, 4);
        app.handle_event(key("<ctrl shift l>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 3);
        app.handle_event(key("<ctrl shift l>"));
        assert_eq!(app.vm.buffers.cursor(cid).unwrap().pos.row, 2);
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(1, 1);
        app.handle_event(key("<ctrl shift l>"));
        assert!(app.host.wm.get(top_e).unwrap().status_msg.contains("Not found"));

        // Case-insensitive reverse `fast_find_literal` must NOT match byte 0 when from_byte < needle.len()
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(2, 1);
        let match_at_1 = app
            .vm
            .buffers
            .get(bid)
            .unwrap()
            .find("line", aurora_core::Position::new(1, 2), app.search_opts, None, false)
            .unwrap();
        assert!(match_at_1.is_none(), "Reverse fast_find_literal must not match past start col");

        // 2. Undoable Cut (`<grey->`) restores BOTH deleted lines AND active mark!
        app.goto_line_in_window(top_e, 2);
        app.handle_event(key("<alt l>")); // open mark row 2
        app.handle_event(key("<alt l>")); // close mark row 2
        assert_eq!(app.vm.buffers.current_mark_for_buf(bid).unwrap().top(), 2);
        app.handle_event(key("<grey->")); // cut marked row 2
        assert_eq!(app.vm.buffers.get(bid).unwrap().line_count(), 3);
        assert!(app.vm.buffers.current_mark_for_buf(bid).is_none());
        app.handle_event(key("<ctrl u>")); // undo cut!
        assert_eq!(app.vm.buffers.get(bid).unwrap().line_count(), 4);
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(2, 1, None), "alpha two");
        assert!(
            app.vm.buffers.current_mark_for_buf(bid).is_some(),
            "Undoing Cut must restore the active mark!"
        );
        app.handle_event(key("<alt u>")); // clear mark

        // 3. `Find Occurrences` (`<ctrl h>`) respects case sensitivity & `search_block_only`
        app.search_opts = aurora_regex::SearchOptions::from_aml_flags(""); // case-sensitive
        app.search_block_only = false;
        app.handle_event(key("<ctrl h>"));
        assert_eq!(
            app.popup.as_ref().unwrap().list.entries.len(),
            2,
            "Case-sensitive Find Occurrences for 'alpha' must match only 2 rows, not 'ALPHA'"
        );
        app.handle_event(key("<esc>"));

        // Block-only Find Occurrences restricted to rows 1..=2 -> 1 hit
        app.goto_line_in_window(top_e, 1);
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<down>"));
        app.handle_event(key("<alt l>"));
        app.search_block_only = true;
        app.handle_event(key("<ctrl h>"));
        assert_eq!(app.popup.as_ref().unwrap().list.entries.len(), 1);
        app.handle_event(key("<esc>"));
        app.handle_event(key("<alt u>"));
        app.search_block_only = false;

        // `Scan Files` (`<ctrl s>`) respects case sensitivity (`ignore_case = false`)
        app.handle_event(key("<ctrl s>"));
        app.handle_event(key("<enter>")); // reuse last_search = "alpha"
        assert_eq!(
            app.popup.as_ref().unwrap().list.entries.len(),
            2,
            "Case-sensitive Scan Files for 'alpha' must find only 2 lines"
        );
        app.handle_event(key("<esc>"));

        // 4. `copy_active_window` (`<ctrl c>`) preserves visual chrome & cursor position
        app.vm.buffers.cursor_mut(cid).unwrap().move_to(3, 4);
        app.handle_event(key("<ctrl c>"));
        let copied_w = app.host.wm.top_window().unwrap();
        assert_ne!(copied_w, top_e);
        {
            let cw = app.host.wm.get(copied_w).unwrap();
            assert!(cw.has_menubar);
            assert!(cw.has_toolbar);
            assert!(cw.show_tab_glyph);
            assert_eq!(cw.eot_string, "=== END ===");
            let ccid = cw.cursor_id.unwrap();
            assert_eq!(
                app.vm.buffers.cursor(ccid).unwrap().pos,
                aurora_core::Position::new(3, 4)
            );
        }
        app.handle_event(key("<alt q>")); // close copied view

        // 5. `tab_width` hydrated at boot (8) and propagated live by `MarginsTabs` (2)
        assert_eq!(app.vm.buffers.get(bid).unwrap().tab_width, 8);
        app.open_margins_tabs_dialog();
        if let Some(ref mut fd) = app.form_dialog {
            fd.fields[2].value = "2".into();
            fd.focus = aurora_tui::FormFocus::OkButton;
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.get(bid).unwrap().tab_width, 2);

        // 6. `insert_file_at_cursor` honors `InsAbove = true` (inserts above current line 2)
        app.goto_line_in_window(top_e, 2);
        app.handle_event(key("<alt i>"));
        for c in ins_f.to_string_lossy().chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(2, 1, None), "INS_A");
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(3, 1, None), "INS_B");
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(4, 1, None), "alpha two");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m27_replace_empty_adjacent_fold_aware_search_rename_syntax_and_macro_space_reload() {
        let tmp = std::env::temp_dir().join("aurora_rs_m27_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let f = tmp.join("m27.txt");
        let mac_f = tmp.join("space_test.mac");
        std::fs::write(&f, "foofoo bar foofoo\nfold_top\nfoo_hidden\nfoo_visible\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let top_e = app.host.wm.top_window().unwrap();
        let bid = app.host.wm.get(top_e).unwrap().buf_id.unwrap();

        // 1. Replace All with empty replacement removes ALL 4 adjacent occurrences ("foofoo bar foofoo" -> " bar ")
        let (cnt, _) = app
            .vm
            .buffers
            .get_mut(bid)
            .unwrap()
            .replace("foo", "", aurora_core::Position::new(1, 1), aurora_regex::SearchOptions::from_aml_flags(""), None, true)
            .unwrap();
        assert_eq!(cnt, 6, "Expected 4 adjacent on row 1 + 1 on row 3 + 1 on row 4");
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(1, 1, None), " bar ");
        // Undo back to original text for fold test
        app.handle_event(key("<ctrl u>"));
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(1, 1, None), "foofoo bar foofoo");

        // 2. Fold-aware Replace All, Find Occurrences, and Count Occurrences skip hidden row 3 ("foo_hidden")
        assert!(app.vm.buffers.get_mut(bid).unwrap().create_fold(2, 3, true));
        assert!(app.vm.buffers.get(bid).unwrap().line(3).unwrap().flags.hidden);
        app.search_skip_folds = true;
        app.search_opts = aurora_regex::SearchOptions::from_aml_flags("");
        app.last_search = "foo".into();

        app.handle_event(key("<ctrl h>")); // Find Occurrences
        assert_eq!(
            app.popup.as_ref().unwrap().list.entries.len(),
            5, // 4 on row 1 + 1 on row 4 (skips hidden row 3!)
            "Find Occurrences with skip_folds must skip hidden folded row 3"
        );
        app.handle_event(key("<esc>"));

        app.run_count_occurrences("foo");
        assert!(
            app.host.wm.get(top_e).unwrap().status_msg.contains("5 occurrence(s)"),
            "Got: {}",
            app.host.wm.get(top_e).unwrap().status_msg
        );

        app.run_replace_with_opts("foo", "", app.search_opts, true);
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(1, 1, None), " bar ");
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(3, 1, None), "foo_hidden");
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(4, 1, None), "_visible");
        app.search_skip_folds = false;

        // 3. `RenameBuffer` (`<alt n>`) applies `NameStyle` and re-resolves Rust syntax highlighting live
        app.config.name_style = 'u';
        let new_rs = tmp.join("renamed.rs");
        app.handle_event(key("<alt n>"));
        // Clear prefilled path and type new `.rs` path
        app.handle_event(key("<ctrl u>"));
        for c in new_rs.to_string_lossy().chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        {
            let w = app.host.wm.get(top_e).unwrap();
            assert!(w.title.ends_with("RENAMED.RS"), "Expected NameStyle 'u' title, got {}", w.title);
            assert!(
                w.syntax_obj.as_deref().is_some_and(|s| s.contains("rs")),
                "Renaming to .rs must activate Rust syntax, got {:?}",
                w.syntax_obj
            );
        }

        // 4. Key macro containing `<space>` survives save + reload (`MacroSaveFile` / `MacroOpenFile`) and replays verbatim
        app.vm.buffers.get_mut(bid).unwrap().add_line("");
        let target_r = app.vm.buffers.get(bid).unwrap().line_count();
        app.goto_line_in_window(top_e, target_r);
        app.recorded_macro = vec![
            aurora_tui::InputEvent::Key { aml_name: "<a>".into(), ch: Some('a') },
            aurora_tui::InputEvent::Key { aml_name: "<space>".into(), ch: Some(' ') },
            aurora_tui::InputEvent::Key { aml_name: "<b>".into(), ch: Some('b') },
        ];
        app.open_prompt(app::PromptKind::MacroSaveFile, "Save macro:", &mac_f.to_string_lossy(), "mac");
        app.handle_event(key("<enter>"));
        app.recorded_macro.clear();
        app.open_prompt(app::PromptKind::MacroOpenFile, "Open macro:", &mac_f.to_string_lossy(), "mac");
        app.handle_event(key("<enter>"));
        assert_eq!(app.recorded_macro.len(), 3);
        app.handle_event(key("<ctrl e>"));
        assert_eq!(app.vm.buffers.get(bid).unwrap().get_text(target_r, 1, None), "a b");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m28_binary_case_sort_sync_save_all_backup_quit_dedup_save_as_syntax_and_isearch_next() {
        let tmp = std::env::temp_dir().join("aurora_rs_m28_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. Binary `case_block` & `sort_block` keep `raw_bytes` / `to_bytes()` in sync
        let bin_f = tmp.join("b28.bin");
        std::fs::write(&bin_f, b"zzz\naaa\n").unwrap();
        let mut app = AuroraApp::boot(&tmp, &tmp, &[], 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let bw = app.open_edit_file_with_options(&bin_f, Some(4)).unwrap();
        let bbid = app.host.wm.get(bw).unwrap().buf_id.unwrap();
        {
            let b = app.vm.buffers.get_mut(bbid).unwrap();
            let mut m = aurora_buffer::Mark::new(
                aurora_core::MarkId::new(1),
                bbid,
                aurora_buffer::MarkType::Line,
                aurora_core::Position::new(1, 1),
            );
            m.end = aurora_core::Position::new(2, 1);
            b.case_block(&m, aurora_buffer::CaseMode::Upper);
            b.sort_block(&m, aurora_buffer::SortOptions::default());
            assert_eq!(b.to_bytes(), b"AAA\nZZZ\n");
        }
        app.handle_event(key("<alt q>"));
        if app.confirm.is_some() {
            app.handle_event(ch_key('n'));
        }

        // 2. `save_all_modified_buffers` creates `.bak` when window `backup` setting is ON
        let txt_f = tmp.join("notes.txt");
        std::fs::write(&txt_f, "hit one\nhit two\nhit three\n").unwrap();
        let ew = app.open_edit_file(&txt_f).unwrap();
        let ebid = app.host.wm.get(ew).unwrap().buf_id.unwrap();
        app.host.wm.get_mut(ew).unwrap().settings.backup = true;
        app.vm.buffers.get_mut(ebid).unwrap().line_ending = aurora_core::LineEnding::CrLf;
        app.vm.buffers.get_mut(ebid).unwrap().insert_text(1, 1, "!");
        app.save_all_modified_buffers();
        let bak_f = tmp.join("notes.bak");
        assert!(bak_f.is_file(), "save_all_modified_buffers must create .bak when backup=true");

        // 3. `request_quit` deduplicates a single modified buffer shared across 2 copied windows
        app.vm.buffers.get_mut(ebid).unwrap().insert_text(1, 1, "?");
        app.handle_event(key("<ctrl c>")); // copy view
        assert!(app.host.wm.window_count() >= 2);
        app.request_quit();
        let msg = app.confirm.as_ref().unwrap().message.clone();
        assert!(
            msg.contains("notes.txt") && !msg.contains("2 modified"),
            "Shared buffer must be deduplicated in quit prompt, got: {msg}"
        );
        app.confirm = None;
        app.handle_event(key("<alt q>")); // close copied view

        // 4. `Save As` applies `NameStyle`, activates Rust syntax, and append preserves CrLf
        app.config.name_style = 'u';
        let app_f = tmp.join("appended.txt");
        app.perform_save_as(&app_f, true);
        let raw_app = std::fs::read(&app_f).unwrap();
        assert!(
            raw_app.windows(2).any(|w| w == b"\r\n"),
            "Save As append must preserve buffer CrLf line endings"
        );
        let rs_f = tmp.join("saved.rs");
        app.perform_save_as(&rs_f, false);
        {
            let w = app.host.wm.get(ew).unwrap();
            assert!(w.title.ends_with("SAVED.RS"), "Expected uppercase title, got {}", w.title);
            assert!(
                w.syntax_obj.as_deref().is_some_and(|s| s.contains("rs")),
                "Save As .rs must activate Rust syntax, got {:?}",
                w.syntax_obj
            );
        }

        // 5. Incremental Search `<ctrl i>` / `<ctrl l>` advances to next matches without closing I-Search
        let ecid = app.host.wm.get(ew).unwrap().cursor_id.unwrap();
        app.goto_line_in_window(ew, 1);
        app.handle_event(key("<ctrl i>"));
        for c in "hit".chars() {
            app.handle_event(ch_key(c));
        }
        assert_eq!(app.vm.buffers.cursor(ecid).unwrap().pos.row, 1);
        app.handle_event(key("<ctrl i>"));
        assert!(app.prompt.is_some(), "I-Search must stay open on <ctrl i>");
        assert_eq!(app.vm.buffers.cursor(ecid).unwrap().pos.row, 2);
        app.handle_event(key("<ctrl l>"));
        assert!(app.prompt.is_some(), "I-Search must stay open on <ctrl l>");
        assert_eq!(app.vm.buffers.cursor(ecid).unwrap().pos.row, 3);
        app.handle_event(key("<esc>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m29_nested_aml_modal_dialogs_hot_reload_live_mouse_south_bar_and_paint_event() {
        let tmp = std::env::temp_dir().join("aurora_rs_m29_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let f = tmp.join("m29.txt");
        std::fs::write(&f, "hello\nworld\n").unwrap();
        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&f), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let top_e = app.host.wm.top_window().unwrap();
        let bid = app.host.wm.get(top_e).unwrap().buf_id.unwrap();

        // 1. Nested interactive AML modal loops (`askbox`, `yncbox`, `dialog` + `getdialog (ref a) (ref b)`)
        let script = [
            // For `askbox`: type "Aurora" + Enter
            ch_key('A'), ch_key('u'), ch_key('r'), ch_key('o'), ch_key('r'), ch_key('a'), key("<enter>"),
            // For `yncbox`: press 'n' -> "No"
            ch_key('n'),
            // For `getdialog`: field 0 has "", type "Alice", Enter advances to field 1, type "ProjX", Enter submits "Ok"
            ch_key('A'), ch_key('l'), ch_key('i'), ch_key('c'), ch_key('e'), key("<enter>"),
            ch_key('P'), ch_key('r'), ch_key('o'), ch_key('j'), ch_key('X'), key("<enter>"),
        ];
        app.host.modal_scripted_events.extend(script);
        let aml_modal = r#"
            object edit
            function run_modals
                name = askbox "Name?" "Test" ""
                ans = yncbox "Sure?" "Confirm"
                dialog "Form" 50 12
                field "User:" 2 2 20 ""
                field "Proj:" 2 4 20 ""
                u = ""
                p = ""
                btn = getdialog (ref u) (ref p)
                return name + "|" + ans + "|" + btn + "|" + u + "|" + p
            end
        "#;
        app.vm.eval_source("m29_modal.aml", aml_modal, &mut app.host).unwrap();
        let modal_res = app
            .vm
            .invoke_on_object("edit", "run_modals", vec![], &mut app.host)
            .unwrap()
            .unwrap();
        assert_eq!(modal_res.to_aml_string(), "Aurora|No|Ok|Alice|ProjX");

        // 2. `<alt f2>` live hot-reload reloads modified `aurora.cfg` & `TRAN.AML` onto open windows
        let cfg = aurora_core::EditorConfig {
            tab_width: 6,
            vid_str: "+".into(),
            edit_style: "s".into(),
            ..Default::default()
        };
        cfg.save_config_file(&tmp.join("aurora.cfg")).unwrap();
        std::fs::write(tmp.join("TRAN.AML"), "set \"brb\" \"be right back\"\n").unwrap();
        app.handle_event(key("<alt f2>"));
        assert_eq!(app.config.tab_width, 6);
        assert_eq!(app.vm.buffers.get(bid).unwrap().tab_width, 6);
        assert_eq!(app.host.wm.bg_char, '+');
        assert_eq!(
            app.translations.immediate.get("brb").map(String::as_str),
            Some("be right back")
        );

        // 3. `EditStyle = "s"` places the maximized Title & Status Bar on the south (bottom) row
        assert!(app.host.wm.get(top_e).unwrap().south_status);
        app.render();
        let bottom_row_char = app.host.screen.get_cell(94, 27).unwrap().ch;
        assert_eq!(bottom_row_char, '▼', "South status bar triangle must render on bottom row 27");

        // 4. Live AML `MOUSE.AML` runtime override intercepts `<rbutton>` & fallback dispatches `<mbutton>`
        app.vm
            .eval_source(
                "m29_mouse.aml",
                "object edit\nkey <rbutton>\n    say \"AML_RCLICK\"\nend\nkey <mbutton>\n    say \"AML_MCLICK\"\nend\n",
                &mut app.host,
            )
            .unwrap();
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<rbutton>".into(),
            x: 10,
            y: 5,
        });
        assert_eq!(app.host.wm.get(top_e).unwrap().status_msg, "AML_RCLICK");
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<mbutton>".into(),
            x: 10,
            y: 5,
        });
        assert_eq!(app.host.wm.get(top_e).unwrap().status_msg, "AML_MCLICK");

        // 5. Custom AML `<paint>` event fires during `app.render()` when `windowflag "+p"` is set
        app.vm
            .eval_source(
                "m29_paint.aml",
                "object edit\nkey <paint>\n    say \"PAINT_FIRED\"\nend\n",
                &mut app.host,
            )
            .unwrap();
        app.host.wm.get_mut(top_e).unwrap().flag_paint_event = true;
        app.render();
        assert_eq!(app.host.wm.get(top_e).unwrap().status_msg, "PAINT_FIRED");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m30_nested_aml_popup_pickfile_and_draggable_modal_dialogs() {
        let tmp = std::env::temp_dir().join("aurora_rs_m30_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let fa = tmp.join("a.txt");
        let fb = tmp.join("b.txt");
        std::fs::write(&fa, "alpha\n").unwrap();
        std::fs::write(&fb, "beta\n").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&fa), 96, 28).unwrap();
        app.host.use_os_clipboard = false;

        // 1. Nested interactive AML `pickfile` (`a.txt`, `b.txt`; `<down>` + `<enter>` -> `b.txt`)
        app.host
            .modal_scripted_events
            .extend([key("<down>"), key("<enter>")]);
        let mask = tmp.join("*.txt").to_string_lossy().replace('\\', "/");
        let aml_pick = format!(
            "object edit\nfunction run_pick\n    return pickfile \"{mask}\" \"Pick\"\nend\n"
        );
        app.vm
            .eval_source("m30_pick.aml", &aml_pick, &mut app.host)
            .unwrap();
        let picked = app
            .vm
            .invoke_on_object("edit", "run_pick", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert!(
            picked.ends_with("b.txt"),
            "Expected pickfile to select b.txt, got: {picked}"
        );

        // 2. Nested interactive AML `popup "editFile"` (`<down>` + `<enter>` -> 2nd non-separator item)
        let expected_second = app
            .host
            .wm
            .menus
            .get("editFile")
            .unwrap()
            .items
            .iter()
            .filter(|it| !it.parsed.is_separator)
            .nth(1)
            .unwrap()
            .parsed
            .display
            .clone();
        app.host
            .modal_scripted_events
            .extend([key("<down>"), key("<enter>")]);
        app.vm
            .eval_source(
                "m30_popup.aml",
                "object edit\nfunction run_pop\n    return popup \"editFile\" 0 0\nend\n",
                &mut app.host,
            )
            .unwrap();
        let popped = app
            .vm
            .invoke_on_object("edit", "run_pop", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(popped, expected_second);

        // 3. Mouse-draggable `FormDialog` (`Find`): drag title bar (+4, +2) and click shifted Cancel
        app.handle_event(key("<ctrl f>"));
        assert!(app.form_dialog.is_some());
        let (sw, sh) = (96i32, 28i32);
        let form = app.form_dialog.as_ref().unwrap();
        let box_w = 56.min(sw - 4);
        let box_h = (4 + (form.fields.len() as i32) * 2 + form.checks.len().div_ceil(2) as i32 + 3)
            .min(sh - 2);
        let x1 = (sw - box_w) / 2;
        let y1 = (sh - box_h) / 2;
        let y2 = y1 + box_h - 1;
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lbutton>".into(),
            x: (x1 + 10) as u16,
            y: y1 as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lmouse>".into(),
            x: (x1 + 14) as u16,
            y: (y1 + 2) as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lrelease>".into(),
            x: (x1 + 14) as u16,
            y: (y1 + 2) as u16,
        });
        assert_eq!(app.modal_offset, (4, 2));
        app.render();
        assert_eq!(
            app.host.screen.get_cell((x1 + 4) as u16, (y1 + 2) as u16).unwrap().ch,
            '┌'
        );
        // Click shifted Cancel button (`can_x = x1 + box_w / 2 + 2`, `btn_y = y2 - 2`, shifted by +4,+2)
        let can_x = x1 + (box_w / 2) + 2 + 4;
        let btn_y = y2 - 2 + 2;
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lbutton>".into(),
            x: (can_x + 2) as u16,
            y: btn_y as u16,
        });
        assert!(
            app.form_dialog.is_none(),
            "Clicking shifted Cancel button must close dragged Find dialog"
        );
        app.render();
        assert_eq!(app.modal_offset, (0, 0));

        // 4. Mouse-draggable `PopupList`: drag title bar (-3, +1)
        let pop_entries = vec![
            aurora_tui::PopupEntry {
                label: "First".into(),
                payload: "1".into(),
            },
            aurora_tui::PopupEntry {
                label: "Second".into(),
                payload: "2".into(),
            },
            aurora_tui::PopupEntry {
                label: "Third".into(),
                payload: "3".into(),
            },
        ];
        app.popup = Some(app::ActivePopup {
            action: app::PopupAction::WindowList,
            list: aurora_tui::PopupList::new("Windows", pop_entries, "Enter=Go"),
        });
        app.render();
        let pop_list = &app.popup.as_ref().unwrap().list;
        let max_label = pop_list.entries.iter().map(|e| e.label.chars().count()).max().unwrap_or(28);
        let p_box_w = ((max_label
            .max(pop_list.title.chars().count() + 6)
            .max(pop_list.footer.chars().count() + 2)
            + 4) as i32)
            .clamp(40, sw - 4);
        let p_vis_rows = pop_list.entries.len().clamp(3, (sh - 6).max(3) as usize) as i32;
        let p_box_h = p_vis_rows + 3;
        let px1 = (sw - p_box_w) / 2;
        let py1 = (sh - p_box_h) / 2;
        assert_eq!(app.host.screen.get_cell(px1 as u16, py1 as u16).unwrap().ch, '┌');
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lbutton>".into(),
            x: (px1 + 6) as u16,
            y: py1 as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lmouse>".into(),
            x: (px1 + 3) as u16,
            y: (py1 + 1) as u16,
        });
        app.handle_event(aurora_tui::InputEvent::Mouse {
            aml_name: "<lrelease>".into(),
            x: (px1 + 3) as u16,
            y: (py1 + 1) as u16,
        });
        assert_eq!(app.modal_offset, (-3, 1));
        app.render();
        assert_eq!(
            app.host.screen.get_cell((px1 - 3) as u16, (py1 + 1) as u16).unwrap().ch,
            '┌'
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m31_libx_bridge_dialog_listbox_buttons_callbacks_win_fmgr_and_key_macros() {
        let tmp = std::env::temp_dir().join("aurora_rs_m31_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let sub = tmp.join("sub");
        std::fs::create_dir_all(&sub).unwrap();

        let fa = tmp.join("a.txt");
        let fb = sub.join("alpha.txt");
        let fc = sub.join("beta.txt");
        std::fs::write(&fa, "").unwrap();
        std::fs::write(&fb, "small").unwrap();
        std::fs::write(&fc, "a much larger file payload").unwrap();

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&fa), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let edit_wid = app.host.wm.top_window().unwrap();
        let edit_bid = app.host.wm.get(edit_wid).unwrap().buf_id.unwrap();

        // 1. AML Dialog Builder: `field` + buffer-backed `listbox` + custom `button` + `whenselect`/`whenenter`
        let lb_bid = app.vm.buffers.create_buf("lb_items");
        {
            let b = app.vm.buffers.get_mut(lb_bid).unwrap();
            b.lines[0].text = "One".into();
            b.add_line("Two");
            b.add_line("Three");
        }
        app.host.modal_scripted_events.extend([
            ch_key('B'),
            ch_key('o'),
            ch_key('b'),
            key("<tab>"),   // -> Listbox ("One")
            key("<down>"),  // -> Listbox ("Two")
            key("<tab>"),   // -> Button(0) ("Apply")
            key("<enter>"), // -> submit "Apply"
        ]);
        let aml_dlg = format!(
            r#"
            object edit
            function on_sel (val)
                say "SEL:" + val
            end
            function on_ent (btn)
                say "ENT:" + btn
            end
            function run_m31_dlg
                dialog "M31 Dialog" 50 14
                field "Name:" 2 2 20 ""
                listbox 2 4 30 3 {}
                button "Apply" 10 10 10
                button "Abort" 24 10 10
                whenselect "on_sel"
                whenenter "on_ent"
                fval = ""
                lval = ""
                btn = getdialog (ref fval) (ref lval)
                return btn + "|" + fval + "|" + lval
            end
        "#,
            lb_bid.as_u32()
        );
        app.vm
            .eval_source("m31_dlg.aml", &aml_dlg, &mut app.host)
            .unwrap();
        let dlg_res = app
            .vm
            .invoke_on_object("edit", "run_m31_dlg", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(dlg_res, "Apply|Bob|Two");
        assert!(app.host.messages.iter().any(|m| m == "SEL:Bob"));
        assert!(app.host.messages.iter().any(|m| m == "ENT:Apply"));

        // 2. Window & menu control directly on `WindowManager`
        let fmgr_wid = app.open_file_manager(&sub).unwrap();
        assert_ne!(fmgr_wid, edit_wid);
        app.host.target_win = Some(edit_wid);
        let aml_win = r#"
            object edit
            function run_m31_win
                maximize
                m1 = max?
                minimize
                m2 = min?
                restore
                m3 = max?
                m4 = min?
                tb = toolbar "on"
                gm = gotomenu "editFile"
                return (m1 + "") + "|" + (m2 + "") + "|" + (m3 + "") + "|" + (m4 + "") + "|" + (tb + "") + "|" + (gm + "")
            end
        "#;
        app.vm
            .eval_source("m31_win.aml", aml_win, &mut app.host)
            .unwrap();
        let win_res = app
            .vm
            .invoke_on_object("edit", "run_m31_win", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(win_res, "1|1|0|0|1|1");
        assert!(app.host.wm.get(edit_wid).unwrap().has_toolbar);
        assert!(app.host.wm.active_menu.is_some());
        app.host.wm.active_menu = None;
        // Interactive `winlist` modal switch
        app.host
            .modal_scripted_events
            .extend([key("<down>"), key("<enter>")]);
        let switched = app
            .vm
            .eval_source("m31_winlist.aml", "return winlist\n", &mut app.host)
            .unwrap()
            .to_int();
        assert!(switched > 0);
        assert_eq!(app.host.wm.top_window().unwrap().as_u32() as i32, switched);

        // 3. File Manager bridge (`fgetfile`, `fmark`, `fmark?`, `fsort`, `fgetsort`, `fup`, `fupdate`)
        app.host.wm.bring_to_front(fmgr_wid);
        app.sync_fmgr_mirror();
        let fget = app
            .vm
            .invoke_on_object("fmgr", "fgetfile", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert!(!fget.is_empty());
        app.vm
            .invoke_on_object("fmgr", "fmark", vec![AmlValue::Str("a".into())], &mut app.host)
            .unwrap();
        app.drain_aml_app_actions();
        let marked = app
            .vm
            .invoke_on_object("fmgr", "fmark?", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_int();
        assert_eq!(marked, 1);
        app.vm
            .invoke_on_object("fmgr", "fsort", vec![AmlValue::Str("s".into())], &mut app.host)
            .unwrap();
        app.drain_aml_app_actions();
        let sort_code = app
            .vm
            .invoke_on_object("fmgr", "fgetsort", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(sort_code, "s");
        assert_eq!(
            app.fmgr_windows.get(&fmgr_wid).unwrap().sort,
            crate::fmgr::FmgrSort::Size
        );
        app.vm
            .invoke_on_object("fmgr", "fup", vec![], &mut app.host)
            .unwrap();
        app.drain_aml_app_actions();
        assert_eq!(
            app.fmgr_windows.get(&fmgr_wid).unwrap().dir,
            crate::fmgr::clean_display_path(std::fs::canonicalize(&tmp).unwrap_or_else(|_| tmp.clone()))
        );
        app.vm
            .invoke_on_object("fmgr", "fupdate", vec![], &mut app.host)
            .unwrap();
        app.drain_aml_app_actions();

        // 4. Key macro bridge (`assignkey`, `savekey`, `erasekey`, `openkey`, `playkey`)
        app.host.wm.bring_to_front(edit_wid);
        let key_file = tmp.join("m31.key").to_string_lossy().replace('\\', "/");
        let aml_key = format!(
            r#"
            object edit
            function run_m31_keys
                assignkey "<f9>" "HI"
                s = savekey "{key_file}"
                erasekey "<f9>"
                p0 = playkey "<f9>"
                o = openkey "{key_file}"
                p1 = playkey "<f9>"
                return (s + "") + "|" + (p0 + "") + "|" + (o + "") + "|" + (p1 + "")
            end
        "#
        );
        app.vm
            .eval_source("m31_keys.aml", &aml_key, &mut app.host)
            .unwrap();
        let k_res = app
            .vm
            .invoke_on_object("edit", "run_m31_keys", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(k_res, "1|0|1|1");
        app.drain_aml_app_actions();
        assert!(
            app.vm.buffers.get(edit_bid).unwrap().lines[0]
                .text
                .contains("HI")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn m32_final_libx_tail_history_desktop_sizekey_pankey_setdraw_and_submenu() {
        let tmp = std::env::temp_dir().join("aurora_rs_m32_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let fa = tmp.join("a.txt");
        let fb = tmp.join("b.txt");
        std::fs::write(&fa, "alpha\n").unwrap();
        std::fs::write(&fb, "beta\n").unwrap();
        let desk = tmp.join("m32.prj");
        let desk_str = desk.to_string_lossy().replace('\\', "/");

        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&fa), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        let _ = app.open_edit_file(&fb);
        assert_eq!(app.host.wm.window_count(), 2);

        // 1. Prompt history (`addhistory`, `nexthist`, `prevhist`, `askhistory`, `pophistory`)
        app.host
            .modal_scripted_events
            .extend([key("<down>"), key("<enter>")]);
        let aml_hist = r#"
            object edit
            function run_m32_hist
                addhistory "m32h" "first"
                addhistory "m32h" "second"
                addhistory "m32h" "third"
                n1 = nexthist "m32h"
                n2 = nexthist "m32h"
                p1 = prevhist "m32h"
                ask = askhistory "m32h" "History"
                pop1 = pophistory "m32h"
                top = gethiststr "m32h"
                return n1 + "|" + n2 + "|" + p1 + "|" + ask + "|" + pop1 + "|" + top
            end
        "#;
        app.vm
            .eval_source("m32_hist.aml", aml_hist, &mut app.host)
            .unwrap();
        let hist_res = app
            .vm
            .invoke_on_object("edit", "run_m32_hist", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_aml_string();
        assert_eq!(hist_res, "third|second|third|second|third|second");

        // 2. `sizekey`, `pankey`, `setdraw 2`, `submenu "editBlock"`
        let aml_ui = r#"
            object edit
            function run_m32_ui
                sizekey
                pankey
                setdraw 2
                return submenu "editBlock"
            end
        "#;
        app.vm
            .eval_source("m32_ui.aml", aml_ui, &mut app.host)
            .unwrap();
        let sub_ok = app
            .vm
            .invoke_on_object("edit", "run_m32_ui", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_int();
        assert_eq!(sub_ok, 1);
        app.drain_aml_app_actions();
        assert!(app.kbd_move_size_mode);
        assert!(app.pan_mode);
        assert_eq!(app.line_draw, crate::linedraw::LineDrawStyle::Double);
        assert_eq!(
            app.host
                .wm
                .active_menu
                .as_ref()
                .and_then(|m| m.active_menu_name.as_deref()),
            Some("editBlock")
        );

        // 3. Multi-window desktop round-trip (`savedesk` / `opendesk` / `restoredesk`)
        let aml_desk = format!(
            r#"
            object edit
            function run_save
                return savedesk "{desk_str}"
            end
            function run_open
                return opendesk "{desk_str}"
            end
            function run_restore
                return restoredesk "{desk_str}"
            end
        "#
        );
        app.vm
            .eval_source("m32_desk.aml", &aml_desk, &mut app.host)
            .unwrap();
        let s_ok = app
            .vm
            .invoke_on_object("edit", "run_save", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_int();
        assert_eq!(s_ok, 1);
        app.drain_aml_app_actions();
        assert!(desk.is_file());

        // Close all windows, then restore via `restoredesk`
        for wid in app.host.wm.z_order_ids().to_vec() {
            app.host.wm.destroy_window(wid);
        }
        assert_eq!(app.host.wm.window_count(), 0);
        let r_ok = app
            .vm
            .invoke_on_object("edit", "run_restore", vec![], &mut app.host)
            .unwrap()
            .unwrap()
            .to_int();
        assert_eq!(r_ok, 1);
        app.drain_aml_app_actions();
        assert_eq!(app.host.wm.window_count(), 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn aurora32_clipboard_parity_caret_colon_clipview_and_isolation() {
        let tmp = std::env::temp_dir().join("aurora_rs_clip_parity_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("work.txt");
        std::fs::write(&src, "row1\nrow2\nrow3\n").unwrap();

        let key = |name: &str| aurora_tui::InputEvent::Key {
            aml_name: name.to_string(),
            ch: None,
        };
        let ch_key = |c: char| aurora_tui::InputEvent::Key {
            aml_name: format!("<{c}>"),
            ch: Some(c),
        };

        // 1. Alt+E -> `^:` opens OS clipboard in editable Edit buffer; edit & F3 writes back and clears `changed`.
        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&src), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        app.host.fallback_clipboard = "clip line 1\nclip line 2".to_string();

        app.handle_event(key("<alt e>"));
        for c in "^:".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        let clip_wid = app.host.wm.top_window().unwrap();
        let clip_bid = app.host.wm.get(clip_wid).unwrap().buf_id.unwrap();
        assert_eq!(app.vm.buffers.get(clip_bid).unwrap().name, "^:");
        assert_eq!(app.vm.buffers.get(clip_bid).unwrap().get_text(1, 1, None), "clip line 1");
        assert_eq!(app.vm.buffers.get(clip_bid).unwrap().get_text(2, 1, None), "clip line 2");
        app.handle_event(key("<end>"));
        for c in " edited".chars() {
            app.handle_event(ch_key(c));
        }
        assert!(app.vm.buffers.get(clip_bid).unwrap().changed);
        app.handle_event(key("<f3>"));
        assert!(!app.vm.buffers.get(clip_bid).unwrap().changed);
        assert_eq!(app.host.fallback_clipboard, "clip line 1 edited\nclip line 2");

        // 2. CLI boot with `^:c` opens the OS clipboard directly.
        let mut app_cli = AuroraApp::boot(&tmp, &tmp, &[PathBuf::from("^:c")], 96, 28).unwrap();
        app_cli.host.use_os_clipboard = false;
        assert_eq!(app_cli.vm.buffers.current().unwrap().name, "^:c");

        // 3. Alt+I -> `^:` and Alt+E -> `^:/i` insert OS clipboard lines into active buffer.
        let src_wid = app.host.wm.z_order_ids().iter().copied().find(|&w| w != clip_wid).unwrap();
        app.host.wm.bring_to_front(src_wid);
        app.sync_active_cursor();
        let src_bid = app.host.wm.get(src_wid).unwrap().buf_id.unwrap();
        app.goto_line_in_window(src_wid, 1);
        app.host.fallback_clipboard = "INS_A\nINS_B".to_string();
        app.handle_event(key("<alt i>"));
        for c in "^:".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.get(src_bid).unwrap().get_text(2, 1, None), "INS_A");
        assert_eq!(app.vm.buffers.get(src_bid).unwrap().get_text(3, 1, None), "INS_B");

        app.handle_event(key("<alt e>"));
        for c in "^:/i".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.vm.buffers.get(src_bid).unwrap().get_text(2, 1, None), "INS_A");
        assert_eq!(app.vm.buffers.get(src_bid).unwrap().line_count(), 7);

        // 4. Save As -> `^:` and Save Block (`<ctrl k><s>` -> `^:`) write buffer/block to OS clipboard.
        let save_buf_bid = app.vm.buffers.get(src_bid).unwrap().id;
        app.perform_save_as(Path::new("^:"), false);
        assert!(app.host.fallback_clipboard.contains("row1"));
        assert!(!app.vm.buffers.get(save_buf_bid).unwrap().changed);
        // Restore buffer name so subsequent ops stay neat
        app.vm.buffers.get_mut(save_buf_bid).unwrap().name = src.to_string_lossy().to_string();

        app.goto_line_in_window(src_wid, 1);
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<alt l>"));
        app.handle_event(key("<ctrl k>"));
        app.handle_event(ch_key('s'));
        for c in "^:".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.host.fallback_clipboard, "row1");

        // 5. AML VM `loadbuf "^:c"`, `savebuf "^:c"`, `saveblock "^:c"`, `insertbuf "^:c"`, `qualify "^:c"`.
        app.host.fallback_clipboard = "VM_L1\nVM_L2".to_string();
        let aml_clip = r#"
            q = qualify "^:c"
            cb = loadbuf "^:c"
            got1 = gettext 1 20 1
            got2 = gettext 1 20 2
            ins_ok = insertbuf "^:c"
            sb_ok = savebuf "^:c"
            markline 1 1
            sbl_ok = saveblock "^:c"
            q + "|" + got1 + "|" + got2 + "|" + ins_ok + "|" + sb_ok + "|" + sbl_ok
        "#;
        let out = app
            .vm
            .eval_source("clip_vm_test.aml", aml_clip, &mut app.host)
            .unwrap()
            .to_aml_string();
        assert_eq!(out, "^:c|VM_L1|VM_L2|1|1|1");
        assert_eq!(app.host.fallback_clipboard, "VM_L1");
        // Return focus to editor window
        app.sync_active_cursor();

        // 6. Copy to Windows (`<ctrl k><grey+>`) does NOT overwrite internal `named_clipboards["clip"]`.
        app.host.wm.bring_to_front(src_wid);
        app.sync_active_cursor();
        app.handle_event(key("<alt u>"));
        app.goto_line_in_window(src_wid, 1);
        app.handle_event(key("<grey+>")); // internal "clip" = "row1"
        assert_eq!(
            app.named_clipboards.get("clip").unwrap().1,
            vec!["row1".to_string()]
        );
        app.goto_line_in_window(src_wid, 2);
        app.handle_event(key("<ctrl k>"));
        app.handle_event(key("<grey+>")); // OS clipboard only = "INS_A"
        assert_eq!(app.host.fallback_clipboard, "INS_A");
        assert_eq!(
            app.named_clipboards.get("clip").unwrap().1,
            vec!["row1".to_string()]
        );

        // 7. Clear (`<ctrl grey/>`) followed by Paste (`<grey*>`) reports "Nothing to paste";
        //    switching to empty named clipboard "beta" also reports "Nothing to paste".
        app.handle_event(key("<ctrl grey/>"));
        app.handle_event(key("<grey*>"));
        assert_eq!(app.status_hint, "Nothing to paste");

        let edit_clip = app.host.wm.menus.get("editClip").unwrap();
        let cur_clip_idx = edit_clip
            .items
            .iter()
            .position(|it| it.parsed.display.to_ascii_lowercase().contains("current clipboard"))
            .unwrap();
        let clip_view_idx = edit_clip
            .items
            .iter()
            .position(|it| it.parsed.display.to_ascii_lowercase().contains("clipboard viewer"))
            .unwrap();
        app.execute_menu_action("editClip", cur_clip_idx);
        app.handle_event(key("<home>"));
        app.handle_event(key("<f6>"));
        for c in "beta".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<enter>"));
        assert_eq!(app.active_clip_name, "beta");
        app.handle_event(key("<grey*>"));
        assert_eq!(app.status_hint, "Nothing to paste");

        // 8. Interactive `Clipview`: empty state, multi-line render/scroll, Ctrl+V switch to `^:c`,
        //    Ctrl+P paste, Ctrl+E edit `^:c`, Ctrl+C clear.
        app.execute_menu_action("editClip", clip_view_idx);
        assert!(matches!(app.active_tool, Some(crate::macros::InteractiveTool::ClipView(_))));
        app.render();
        let snap_empty = app.host.screen.snapshot_text();
        assert!(snap_empty.iter().any(|l| l.contains("(Clipboard is empty)")));
        app.handle_event(key("<esc>"));
        assert!(app.active_tool.is_none());

        app.host.fallback_clipboard = (1..=16)
            .map(|i| format!("os_line_{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        app.execute_menu_action("editClip", clip_view_idx);
        app.handle_event(key("<ctrl v>")); // opens switcher popup with `^:c` first
        assert!(app.popup.is_some());
        app.handle_event(key("<enter>")); // view `^:c`
        if let Some(crate::macros::InteractiveTool::ClipView(st)) = &app.active_tool {
            assert!(st.is_os);
            assert_eq!(st.lines.len(), 16);
        } else {
            panic!("Expected ClipView for ^:c");
        }
        app.handle_event(key("<ctrl pgdn>"));
        if let Some(crate::macros::InteractiveTool::ClipView(st)) = &app.active_tool {
            assert_eq!(st.cursor_row, 15);
            assert!(st.scroll_row > 0);
        } else {
            panic!("Expected ClipView after scroll");
        }
        app.render();
        let snap_os = app.host.screen.snapshot_text();
        assert!(snap_os.iter().any(|l| l.contains("os_line_16")));
        app.handle_event(key("<ctrl c>")); // clear OS clipboard from viewer
        assert!(app.host.fallback_clipboard.is_empty());
        app.handle_event(key("<esc>"));

        // Ctrl+E on `^:c` opens editable buffer
        app.host.fallback_clipboard = "EDIT_ME".to_string();
        app.open_clipview("^:c", true);
        app.handle_event(key("<ctrl e>"));
        assert_eq!(app.vm.buffers.current().unwrap().name, "^:c");

        // Ctrl+P paste from named clipboard via ClipView
        app.host.wm.bring_to_front(src_wid);
        app.sync_active_cursor();
        app.active_clip_name = "gamma".to_string();
        app.named_clipboards.insert(
            "gamma".to_string(),
            (aurora_buffer::MarkType::Stream, vec!["GAMMA_TXT".to_string()]),
        );
        app.goto_line_in_window(src_wid, 1);
        app.open_clipview("gamma", false);
        app.handle_event(key("<ctrl p>"));
        assert!(
            app.vm
                .buffers
                .get(src_bid)
                .unwrap()
                .get_text(1, 1, None)
                .contains("GAMMA_TXT")
        );

        // 9. Prompt clipboard (`<grey+>` writes `named_clipboards[active_clip_name]`, `<grey*>` pastes it).
        app.active_clip_name = "pmt".to_string();
        app.handle_event(key("<alt e>"));
        for c in "hello.rs".chars() {
            app.handle_event(ch_key(c));
        }
        app.handle_event(key("<grey+>"));
        assert_eq!(
            app.named_clipboards.get("pmt").unwrap().1,
            vec!["hello.rs".to_string()]
        );
        app.handle_event(key("<home>"));
        app.handle_event(key("<f6>")); // clear prompt line
        app.host.fallback_clipboard = "OTHER_OS".to_string();
        app.handle_event(key("<grey*>"));
        assert!(app.prompt.as_ref().unwrap().input.contains("hello.rs"));
        app.handle_event(key("<esc>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn binary_opened_as_text_renders_cleanly_and_cli_wildcards_prompt_keys() {
        let tmp = std::env::temp_dir().join("aurora_rs_bin_text_and_cli_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        // 1. Fake binary opened WITHOUT /b (text mode) must not leak any control chars into screen.
        let bin_path = tmp.join("fake.exe");
        std::fs::write(&bin_path, b"MZ\x00\x01\x07\x08\x0B\x0C\x0E\x1B[31m\x7F\x90\xFF").unwrap();
        let mut app = AuroraApp::boot(&tmp, &tmp, std::slice::from_ref(&bin_path), 96, 28).unwrap();
        app.host.use_os_clipboard = false;
        assert!(app.vm.buffers.current().unwrap().binary_len.is_none());
        app.render();
        let snap = app.host.screen.snapshot_text();
        for row in &snap {
            for c in row.chars() {
                assert!(!c.is_control(), "Control char leaked into rendered screen: {c:?}");
            }
        }
        assert!(snap[1].contains('←'), "ESC (0x1B) should render as CP437 '←', got: {}", snap[1]);
        assert!(snap[1].contains('⌂'), "DEL (0x7F) should render as CP437 '⌂', got: {}", snap[1]);

        // 2. CLI wildcard `*.rs` opens File Manager filtered to `*.rs` (not literal file `*.rs`).
        std::fs::write(tmp.join("a.rs"), "fn main() {}\n").unwrap();
        std::fs::write(tmp.join("b.txt"), "hello\n").unwrap();
        let mut app_wc =
            AuroraApp::boot(&tmp, &tmp, &[PathBuf::from("*.rs")], 96, 28).unwrap();
        app_wc.host.use_os_clipboard = false;
        assert_eq!(app_wc.active_window_kind(), Some(WindowKind::FileManager));
        let top_fm = app_wc.host.wm.top_window().unwrap();
        assert_eq!(app_wc.fmgr_windows.get(&top_fm).unwrap().filter.as_deref(), Some("*.rs"));

        // 3. Prompt `<alt q>` cancels prompt and `<ctrl [>` + `<tab>` inserts literal '\t'.
        app.handle_event(key("<alt e>"));
        assert!(app.prompt.is_some());
        app.handle_event(key("<alt q>"));
        assert!(app.prompt.is_none());

        app.handle_event(key("<alt e>"));
        app.handle_event(key("<ctrl [>"));
        app.handle_event(key("<tab>"));
        assert_eq!(app.prompt.as_ref().unwrap().input, "\t");
        app.handle_event(key("<alt q>"));

        // 4. Help -> Info replaces Ordering Information and opens multi-line confirmation popup.
        let edit_help = app.host.wm.menus.get("editHelp").unwrap();
        assert!(!edit_help.items.iter().any(|it| it.parsed.display.to_ascii_lowercase().contains("ordering information")));
        let info_idx = edit_help
            .items
            .iter()
            .position(|it| it.parsed.display.replace('&', "").trim().eq_ignore_ascii_case("info"))
            .unwrap();
        app.execute_menu_action("editHelp", info_idx);
        assert!(app.confirm.is_some());
        let cf_msg = app.confirm.as_ref().unwrap().message.clone();
        assert!(cf_msg.contains("Matteo Baccan"));
        assert!(cf_msg.contains("https://github.com/matteobaccan/Aurora"));
        app.render();
        let snap_info = app.host.screen.snapshot_text();
        assert!(snap_info.iter().any(|l| l.contains("Matteo Baccan")));
        assert!(snap_info.iter().any(|l| l.contains("https://github.com/matteobaccan/Aurora")));
        app.handle_event(key("<enter>"));
        assert!(app.confirm.is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
