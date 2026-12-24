// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Preprocessore, Lexer, Parser, AST, Compilatore e VM per Aurora Macro Language (AML).

pub mod ast;
pub mod parser;
pub mod token;
pub mod value;
pub mod vm;

pub use aurora_core::{AuroraError, ObjId, Result};
pub use parser::{parse_bytes, parse_source};
pub use value::AmlValue;
pub use vm::{AmlEvent, AmlObject, AmlVm, HeadlessHost, HostUi, RuntimeMenuItem};

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::{AuroraPalette, ColorAttr, PALETTE_LEN, palette_slot};
    use std::path::Path;

    const MINIMAL_LIB_AML: &str = r#"
        object prf
        object a (prf)
        function onopen (f) end
        function onclose return 1 end
        function about say ("About Aurora-RS " + getversion) end
        object mon (a)
        object win (a mon)
        function restore return 1 end
        function maximize return 1 end
        function minimize return 1 end
        function tile (o) return 1 end
        function cascade return 1 end
        function nextwindow return 1 end
        function prevwindow return 1 end
        function copywin return 1 end
        function splitwin (o) return 1 end
        function toolbar return 1 end
        function winlist return 1 end
        object prompt (win)
        object popup (win)
        object edit_fmgr (a win)
        function open (f o)
            if file? f then return loadbuf f else return createbuf f end
        end
        function opennew (f)
            return createbuf (if? f f "new.txt")
        end
        function save (f) return if? f (savebuf f) (savebuf) end
        function close return destroybuf end
        object fmgr (a edit_fmgr)
        object edit (a prompt edit_fmgr)
        object a
    "#;

    #[test]
    fn parse_all_147_real_aurora_aml_files() {
        let root = Path::new(r"D:\a");
        if !root.join("MAIN.AML").exists() {
            return;
        }
        let mut files = Vec::new();
        collect_aml(root, &mut files);
        assert!(files.len() >= 140);

        let mut failures = Vec::new();
        for f in &files {
            // `MACRO\EXAMPLE.AML` è un file di esempio pseudocodice con `:` placeholder.
            if f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("EXAMPLE.AML")) {
                continue;
            }
            let bytes = std::fs::read(f).unwrap();
            let name = f.to_string_lossy().to_string();
            if let Err(e) = parse_bytes(&name, &bytes) {
                failures.push(format!("{e}"));
            }
        }
        assert!(
            failures.is_empty(),
            "Failed to parse {}/{} real AML files:\n{}",
            failures.len(),
            files.len(),
            failures.join("\n")
        );
    }

    #[test]
    fn color_aml_all_74_palette_slots_100_percent_exact() {
        let color_path = Path::new(r"D:\a\COLOR.AML");
        let define_path = Path::new(r"D:\a\DEFINE.AML");
        if !color_path.exists() || !define_path.exists() {
            return;
        }
        let mut vm = AmlVm::new(r"D:\a");
        let mut host = HeadlessHost::new();
        // Reset palette a zero per provare che OGNI singolo slot viene caricato dal vero COLOR.AML!
        vm.palette.set_range(1, &[0u8; PALETTE_LEN]);

        vm.eval_file(define_path, &mut host).unwrap();
        vm.eval_file(color_path, &mut host).unwrap();

        let expected = AuroraPalette::default_blue_green();
        for slot in 1..=PALETTE_LEN {
            assert_eq!(
                vm.palette.get(slot),
                expected.get(slot),
                "Palette mismatch at COLOR.AML slot {slot}: got 0x{:02X}, expected 0x{:02X}",
                vm.palette.get(slot).0,
                expected.get(slot).0
            );
            // Verifica anche `getpalette slot` via AML!
            let from_aml = vm
                .eval_source("pal_check", &format!("getpalette {slot}"), &mut host)
                .unwrap();
            assert_eq!(from_aml, AmlValue::Int(expected.get(slot).0 as i32));
        }
    }

    #[test]
    fn all_5_real_palette_aml_files_load_74_slots_cleanly() {
        let pal_dir = Path::new(r"D:\a\PALETTE");
        let define_path = Path::new(r"D:\a\DEFINE.AML");
        if !pal_dir.exists() || !define_path.exists() {
            return;
        }
        let mut count = 0;
        for entry in std::fs::read_dir(pal_dir).unwrap().flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("aml")) {
                let mut vm = AmlVm::new(r"D:\a");
                let mut host = HeadlessHost::new();
                vm.palette.set_range(1, &[0xFFu8; PALETTE_LEN]);
                vm.eval_file(define_path, &mut host).unwrap();
                vm.eval_file(&p, &mut host).unwrap();
                assert_eq!(vm.palette.len(), PALETTE_LEN);
                // Slot 1..27 non devono essere tutti 0xFF
                assert_ne!(vm.palette.get(palette_slot::EDIT_TEXT), ColorAttr(0xFF));
                assert_ne!(vm.palette.get(palette_slot::EDIT_MENU), ColorAttr(0xFF));
                count += 1;
            }
        }
        assert_eq!(count, 5, "Expected all 5 PALETTE/*.AML themes");
    }

    #[test]
    fn menu_aml_exact_structure_and_live_action_execution() {
        let menu_path = Path::new(r"D:\a\MENU.AML");
        let define_path = Path::new(r"D:\a\DEFINE.AML");
        if !menu_path.exists() || !define_path.exists() {
            return;
        }
        let mut vm = AmlVm::new(r"D:\a");
        let mut host = HeadlessHost::new();
        vm.eval_file(define_path, &mut host).unwrap();
        vm.eval_source("lib.aml", MINIMAL_LIB_AML, &mut host).unwrap();
        vm.eval_file(menu_path, &mut host).unwrap();

        // Invoca EditMen sull'oggetto `edit` e FmgrMen sull'oggetto `fmgr` esattamente come Aurora/32!
        vm.invoke_on_object("edit", "EditMen", vec![], &mut host).unwrap();
        vm.invoke_on_object("fmgr", "FmgrMen", vec![], &mut host).unwrap();

        // 1. Verifica esattamente gli 11 menu della barra Edit (`menubar "" 1`)
        let bar = vm.objects["edit"].menubars.get("__bar_1").expect("EditMen menubar 1");
        let bar_labels: Vec<&str> = bar.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(
            bar_labels,
            vec![
                "&File", "&Window", "&Block", "&Search", "F&old", "&Edit", "&Clip", "&Print",
                "Se&t", "M&acro", "&Help"
            ]
        );
        // Verifica anche i 9 menu della barra File Manager (`fmgr`)
        let fbar = vm.objects["fmgr"].menubars.get("__bar_1").expect("FmgrMen menubar 1");
        let fbar_labels: Vec<&str> = fbar.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(
            fbar_labels,
            vec![
                "&File", "&Window", "&Mark", "&Command", "&Sort", "&Print", "Se&t", "M&acro",
                "&Help"
            ]
        );
        let bar_targets: Vec<Option<&str>> = bar.iter().map(|i| i.submenu.as_deref()).collect();
        assert_eq!(
            bar_targets,
            vec![
                Some("editFile"),
                Some("editWindow"),
                Some("editBlock"),
                Some("editSearch"),
                Some("editFold"),
                Some("editEdit"),
                Some("editClip"),
                Some("editPrint"),
                Some("editSet"),
                Some("editMacro"),
                Some("editHelp"),
            ]
        );

        // 2. Verifica esattamente i 15 pulsanti della toolbar (`menubar "" 2`)
        let toolbar = vm.objects["edit"].menubars.get("__bar_2").expect("EditMen toolbar 2");
        assert_eq!(toolbar.len(), 15);

        // 3. Verifica che TUTTI i 23 menu di MENU.AML siano presenti e non vuoti!
        let required_menus = [
            "editFile", "editWindow", "editMark", "editBlock", "editSearch", "editFold",
            "editEdit", "editClip", "editPrint", "editSet", "LineStyle", "editMacro", "editHelp",
            "fmgrFile", "fmgrWindow", "fmgrMark", "fmgrCommand", "fmgrSort", "fmgrSet",
            "fmgrPrint", "ync", "ok", "rac",
        ];
        for mname in required_menus {
            let (_, items) = vm
                .find_menu("edit", mname)
                .unwrap_or_else(|| panic!("Missing menu '{mname}' from MENU.AML"));
            assert!(!items.is_empty(), "Menu '{mname}' should not be empty");
        }

        // 4. Esecuzione LIVE delle azioni reali definite in `MENU.AML`!
        // `editFile` voce 0: `item " &New <ctrl n>" opennew`
        let (_, edit_file) = vm.find_menu("edit", "editFile").unwrap();
        assert!(edit_file[0].label.contains("&New"));
        vm.exec_menu_item("edit", "editFile", 0, &mut host).unwrap();
        assert_eq!(vm.buffers.current().unwrap().name, "new.txt");

        // Inseriamo testo nel nuovo buffer e testiamo le voci di `editMark` e `editEdit`!
        vm.eval_source("ed", r#"instext "hello aurora""#, &mut host).unwrap();
        assert_eq!(vm.buffers.current().unwrap().get_text(1, 1, None), "hello aurora");

        // `editMark` voce 0: `Mark &Line` -> attiva realmente la marcatura sul buffer!
        vm.exec_menu_item("edit", "editMark", 0, &mut host).unwrap();
        assert!(vm.buffers.current_mark_id().is_some());

        // `editEdit` voce 0: `&Undo` -> annulla l'inserimento nel buffer!
        let (_, edit_edit) = vm.find_menu("edit", "editEdit").unwrap();
        let undo_idx = edit_edit.iter().position(|i| i.label.contains("&Undo")).unwrap();
        let redo_idx = edit_edit.iter().position(|i| i.label.contains("&Redo")).unwrap();
        vm.exec_menu_item("edit", "editEdit", undo_idx, &mut host).unwrap();
        assert_eq!(vm.buffers.current().unwrap().get_text(1, 1, None), "");
        vm.exec_menu_item("edit", "editEdit", redo_idx, &mut host).unwrap();
        assert_eq!(vm.buffers.current().unwrap().get_text(1, 1, None), "hello aurora");

        // `editFile` ultima voce: `Abo&ut..` -> esegue `about`!
        let about_idx = edit_file.iter().position(|i| i.label.contains("Abo&ut")).unwrap();
        vm.exec_menu_item("edit", "editFile", about_idx, &mut host).unwrap();
        assert!(host.messages.iter().any(|m| m.contains("Aurora-RS")));
    }

    #[test]
    fn boot_real_main_aml_end_to_end() {
        let main_path = Path::new(r"D:\a\MAIN.AML");
        if !main_path.exists() {
            return;
        }
        let mut vm = AmlVm::new(r"D:\a");
        vm.embedded_lib_aml = Some(MINIMAL_LIB_AML.to_string());
        let mut host = HeadlessHost::new();
        vm.eval_file(main_path, &mut host)
            .expect("Real D:\\a\\MAIN.AML must boot cleanly");

        // 1. Palette da COLOR.AML carica tutti i 74 slot esatti!
        assert_eq!(vm.palette, AuroraPalette::default_blue_green());
        // 2. Menu da MENU.AML caricati!
        assert!(vm.find_menu("edit", "editFile").is_some());
        assert!(vm.find_menu("edit", "editBlock").is_some());
        // 3. Keybinding da KBD.AML registrati su `edit_fmgr` / `edit`!
        assert!(vm.resolve_func("edit", "<ctrl n>").is_some());
        assert!(vm.resolve_func("edit", "<alt q>").is_some());
        assert!(vm.resolve_func("edit", "<ctrl k><q>").is_some());
        // 4. Oggetti syntax pre-caricati da SYNTAX.AML (`xc`, `xaml`, `xdox`, `xword`)!
        assert!(vm.objects["xc"].syntax.as_ref().unwrap().keyword_count() >= 50);
        assert!(vm.objects["xaml"].syntax.as_ref().unwrap().keyword_count() >= 50);
        // 5. Funzioni reali di EXT.AML eseguibili su oggetto `a`!
        let ext = vm
            .eval_source("ext_check", "object a\ngetext \"c:\\\\src\\\\main.rs\"", &mut host)
            .unwrap();
        assert_eq!(ext, AmlValue::Str(".rs".into()));
        let name = vm
            .eval_source("name_check", "getname \"c:\\\\src\\\\main.rs\"", &mut host)
            .unwrap();
        assert_eq!(name, AmlValue::Str("main.rs".into()));
    }

    #[test]
    fn all_26_real_syn_aml_files_load_cleanly_into_vm() {
        let syn_dir = Path::new(r"D:\a\SYN");
        if !syn_dir.exists() {
            return;
        }
        let mut loaded = 0;
        for entry in std::fs::read_dir(syn_dir).unwrap().flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("aml")) {
                let obj_name = p.file_stem().unwrap().to_string_lossy().to_lowercase();
                let mut vm = AmlVm::new(r"D:\a");
                let mut host = HeadlessHost::new();
                vm.eval_source("obj", &format!("object {obj_name}"), &mut host).unwrap();
                vm.eval_file(&p, &mut host)
                    .unwrap_or_else(|e| panic!("Failed loading {}: {e}", p.display()));
                assert!(
                    vm.objects
                        .get(&obj_name)
                        .and_then(|o| o.syntax.as_ref())
                        .is_some(),
                    "{} did not populate SyntaxDef",
                    p.display()
                );
                loaded += 1;
            }
        }
        assert!(loaded >= 25, "Expected >= 25 SYN/*.AML files, loaded {loaded}");
    }

    #[test]
    fn vm_runs_real_1998_sieve_and_trimline_macros() {
        // 1. SIEVE.AML (1998): calcola tutti i 1.863 numeri primi <= 16.001
        let sieve_path = Path::new(r"D:\a\MACRO\SIEVE.AML");
        if sieve_path.exists() {
            let mut vm = AmlVm::new(r"D:\a");
            let mut host = HeadlessHost::new();
            vm.eval_source(
                "hook.aml",
                r#"
                object a
                function popup (buf title)
                    say ("primes=" + getlines + ",first=" + (gettext 1 10 1) + ",last=" + (gettext 1 10 (getlines)))
                    return 0
                end
                "#,
                &mut host,
            )
            .unwrap();
            vm.eval_file(sieve_path, &mut host).unwrap();
            assert_eq!(host.messages, vec!["primes=1863,first=2,last=16001"]);
        }

        // 2. TRIMLINE.AML (1998): rimuove spazi e tab finali con RegExp `{ |\x09}+$`!
        let trim_path = Path::new(r"D:\a\MACRO\TRIMLINE.AML");
        if trim_path.exists() {
            let mut vm = AmlVm::new(r"D:\a");
            let mut host = HeadlessHost::new();
            vm.eval_source("lib", MINIMAL_LIB_AML, &mut host).unwrap();
            vm.eval_source(
                "setup",
                r#"
                object edit
                seteventobj "edit"
                function shortbox (m) say m end
                createbuf "trim.txt"
                instext "hello   \t  "
                addline "world  "
                addline "clean"
                gotopos 1 1
                "#,
                &mut host,
            )
            .unwrap();
            vm.eval_file(trim_path, &mut host).unwrap();
            assert_eq!(vm.buffers.current().unwrap().get_text(1, 1, None), "hello");
            assert_eq!(vm.buffers.current().unwrap().get_text(2, 1, None), "world");
            assert_eq!(vm.buffers.current().unwrap().get_text(3, 1, None), "clean");
            assert!(host.messages.iter().any(|m| m.contains("2 lines trimmed")));
        }
    }

    #[test]
    fn vm_executes_aml_oop_inheritance_pass_ref_and_format() {
        let mut vm = AmlVm::new(r"D:\a");
        let mut host = HeadlessHost::new();
        let code = r#"
            object base
            function greet (who)
                return "Hello " + who
            end

            object child (base)
            function greet (who)
                return (pass who) + "!"
            end
            function swap_inc (a b)
                a = a + 10
                b = b + 20
            end

            x = 5
            y = 7
            child.swap_inc ref x ref y
            say (child.greet "Aurora")
            say ((x + y) : 5 : '0')
        "#;
        vm.eval_source("oop.aml", code, &mut host).unwrap();
        assert_eq!(host.messages, vec!["Hello Aurora!", "00042"]);
    }

    fn collect_aml(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        if dir.file_name().is_some_and(|n| n == "aurora-rs") {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_aml(&p, out);
            } else if p
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("aml"))
            {
                out.push(p);
            }
        }
    }
}
