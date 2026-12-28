// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Virtual Screen, finestre MDI sovrapponibili, bordi, ombre, scrollbar, menu/menubar,
//! rendering buffer/hex/syntax con coerenza al 100% su `AuroraPalette` e backend terminale.

pub mod backend;
pub mod clipboard;
pub mod default_menus;
pub mod dialog;
pub mod menu;
pub mod screen;
pub mod terminal;
pub mod window;

pub use aurora_core::{AuroraPalette, ColorAttr, WinId, palette_slot};
pub use backend::{
    AnsiTerminalBackend, HeadlessBackend, InputEvent, TerminalBackend, format_present_ansi,
    vga_attr_to_sgr, vga_attr_to_truecolor_sgr,
};
pub use clipboard::{get_system_clipboard, osc52_sequence, set_system_clipboard};
pub use default_menus::{default_edit_menubar, default_fmgr_menubar, default_menus};
pub use dialog::{
    AsciiChartDialog, DiffViewState, FormCheck, FormDialog, FormField, FormFocus, FormKind,
    FormListbox, PopupEntry, PopupList, PromptHit, hit_test_confirm_dialog, hit_test_form_dialog,
    hit_test_popup_list, hit_test_prompt_dialog, is_on_form_titlebar, is_on_popup_titlebar,
    is_on_prompt_titlebar, render_ascii_chart, render_confirm_dialog,
    render_confirm_dialog_buttons, render_diff_view, render_form_dialog, render_form_dialog_at,
    render_popup_list, render_popup_list_at, render_prompt_dialog, render_prompt_dialog_styled,
    render_prompt_dialog_styled_at,
};
pub use menu::{
    ActiveMenuState, MenuColors, ParsedMenuLabel, UiMenu, UiMenuItem, parse_menu_label,
    render_menubar, render_pulldown,
};
pub use screen::{
    Cell, CellDiff, VirtualScreen, normalize_border_char, sanitize_display_char,
};
pub use terminal::{RawTerminal, map_win32_key, parse_ansi_input};
pub use window::{BorderStyle, Rect, Window, WindowKind, WindowManager, WindowRegion};

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_buffer::{BufferManager, MarkType};
    use aurora_core::Position;
    use aurora_syntax::{SyntaxDef, SyntaxOptions};

    #[test]
    fn palette_exact_colors_on_every_window_component() {
        let pal = AuroraPalette::default_blue_green();
        let mut buffers = BufferManager::new();
        let b1 = buffers.create_buf("hello.c");
        let c1 = buffers.create_cursor(b1).unwrap();
        {
            let b = buffers.get_mut(b1).unwrap();
            b.insert_text(1, 1, "cursor line");
            b.add_line("normal line");
            b.add_line("fold head");
            b.add_line("fold hidden");
            b.lines[1].flags.modified = false;
            b.create_fold(3, 4, true);
        }
        // Marca "normal" sulla riga 2 (col 1..=6)
        let mid = buffers.start_mark(b1, MarkType::Column, Position::new(2, 1));
        buffers.mark_mut(mid).unwrap().end = Position::new(2, 6);

        let mut wm = WindowManager::new();
        wm.set_palette(pal.clone());

        // Finestra inattiva sotto (FileManager)
        let w_bg = wm.create_window_of_kind(Rect { x1: 0, y1: 0, x2: 18, y2: 6 }, WindowKind::FileManager);
        wm.get_mut(w_bg).unwrap().title = "C:\\*.*".into();

        // Finestra attiva sopra (Edit)
        let w_ed = wm.create_window_of_kind(Rect { x1: 2, y1: 1, x2: 45, y2: 10 }, WindowKind::Edit);
        {
            let win = wm.get_mut(w_ed).unwrap();
            win.title = "hello.c".into();
            win.buf_id = Some(b1);
            win.cursor_id = Some(c1);
        }

        let mut screen = VirtualScreen::new(60, 14);
        wm.render(&mut screen, &buffers, &|_| None);

        // 1. Sfondo schermo = slot 1 (brightblue on gray)
        assert_eq!(screen.get_cell(55, 0).unwrap().attr, pal.get(palette_slot::SCREEN_BG));
        // 2. Angolo finestra edit attiva = slot 15 (gray on darkgray)
        assert_eq!(screen.get_cell(2, 1).unwrap().attr, pal.get(palette_slot::EDIT_CORNER));
        // 3. Controllo chiusura `[■]` = slot 17 (yellow on black)
        assert_eq!(screen.get_cell(3, 1).unwrap().attr, pal.get(palette_slot::EDIT_CONTROLS));
        // 4. Titolo finestra attiva = slot 16 (brightcyan on brightblue)
        assert_eq!(screen.get_cell(8, 1).unwrap().attr, pal.get(palette_slot::EDIT_TITLE));
        // 5. Bordo superiore finestra attiva = slot 13 (darkgray on gray)
        assert_eq!(screen.get_cell(30, 1).unwrap().attr, pal.get(palette_slot::EDIT_BORDER));
        // 6. Scrollbar finestra attiva = slot 22 (black on gray)
        assert_eq!(screen.get_cell(45, 2).unwrap().attr, pal.get(palette_slot::EDIT_SCROLL));
        // 7. Riga cursore (riga 1 buffer -> y=2) = slot 4/5 (yellow on blue)
        assert_eq!(screen.get_cell(3, 2).unwrap().attr, pal.get(palette_slot::EDIT_CURSOR_LINE));
        // 8. Testo marcato (riga 2 buffer -> y=3, col 1..=6 -> x=3..=8) = slot 6 (white on cyan)
        assert_eq!(screen.get_cell(3, 3).unwrap().attr, pal.get(palette_slot::EDIT_MARK));
        // 9. Testo normale non marcato (riga 2 buffer, col 8 -> x=10) = slot 2 (white on blue)
        assert_eq!(screen.get_cell(10, 3).unwrap().attr, pal.get(palette_slot::EDIT_TEXT));
        // 10. Fold chiuso (riga 3 buffer -> y=4) = slot 10 (brightgreen on blue)
        assert_eq!(screen.get_cell(3, 4).unwrap().attr, pal.get(palette_slot::EDIT_CLOSED_FOLD));
        // 11. Riga 4 nascosta dal fold, quindi y=5 è EOT = slot 7 (brightcyan on blue)
        assert_eq!(screen.get_cell(3, 5).unwrap().attr, pal.get(palette_slot::EDIT_EOT));
        // 12. Finestra FileManager inattiva a (0,0) = slot 46 (fmgr inactive corner)
        assert_eq!(screen.get_cell(0, 0).unwrap().attr, pal.get(palette_slot::FMGR_INACTIVE_CORNER));
    }

    #[test]
    fn menu_label_parsing_navigation_and_exact_colors() {
        // Verifica parsing hotkey `&`, literal `&&` (toolbar!) e separatori `-` / `Ä` / `─`
        let f = parse_menu_label("&File");
        assert_eq!(f.display, "File");
        assert_eq!(f.hotkey_index, Some(0));
        assert_eq!(f.hotkey_char, Some('f'));
        assert!(!f.is_separator);

        let fold = parse_menu_label("F&old");
        assert_eq!(fold.display, "Fold");
        assert_eq!(fold.hotkey_index, Some(1));
        assert_eq!(fold.hotkey_char, Some('o'));

        let tb = parse_menu_label("<&&s>");
        assert_eq!(tb.display, "<&s>");
        assert_eq!(tb.hotkey_index, None);

        assert!(parse_menu_label("-").is_separator);
        assert!(parse_menu_label("Ä").is_separator);
        assert!(parse_menu_label("─").is_separator);

        // Costruisci menubar e pulldown `editFile` identici a `MENU.AML`
        let bar = UiMenu::new(
            "__bar_1",
            vec![
                UiMenuItem::new("&File", Some("editFile".into()), 0),
                UiMenuItem::new("&Window", Some("editWindow".into()), 1),
            ],
        );
        let file_menu = UiMenu::new(
            "editFile",
            vec![
                UiMenuItem::new(" &New                  <ctrl n>", None, 0),
                UiMenuItem::new(" &Open..                <alt e>", None, 1),
                UiMenuItem::new("-", None, 2),
                UiMenuItem::new(" &Close                 <alt q>", None, 3),
            ],
        );

        // Navigazione salta il separatore (indice 2) e wrappa
        let mut st = ActiveMenuState {
            bar_index: 0,
            pulldown_open: true,
            item_index: 0,
            active_menu_name: Some("editFile".into()),
        };
        st.move_down(&file_menu);
        assert_eq!(st.item_index, 1);
        st.move_down(&file_menu);
        assert_eq!(st.item_index, 3); // salta separatore 2!
        st.move_down(&file_menu);
        assert_eq!(st.item_index, 0); // wrap!
        st.move_up(&file_menu);
        assert_eq!(st.item_index, 3); // wrap inverso!
        assert_eq!(st.select_by_hotkey(&file_menu, 'o'), Some(1));

        // Verifica colori esatti del menubar e pulldown da `AuroraPalette`
        let pal = AuroraPalette::default_blue_green();
        let mut wm = WindowManager::new();
        wm.set_palette(pal.clone());
        wm.edit_menubar = Some(bar);
        wm.menus.insert("editFile".into(), file_menu);
        wm.active_menu = Some(st);

        let w = wm.create_window_of_kind(Rect { x1: 0, y1: 0, x2: 50, y2: 14 }, WindowKind::Edit);
        wm.get_mut(w).unwrap().has_menubar = true;

        let buffers = BufferManager::new();
        let mut screen = VirtualScreen::new(55, 16);
        wm.render(&mut screen, &buffers, &|_| None);

        // Menubar riga y=1: `&File` selezionato (slot 21: black on brightgreen), hotkey `F` = red on brightgreen!
        let f_cell = screen.get_cell(2, 1).unwrap();
        assert_eq!(f_cell.ch, 'F');
        assert_eq!(f_cell.attr, ColorAttr::from_fg_bg(4, 10));
        let i_cell = screen.get_cell(3, 1).unwrap();
        assert_eq!(i_cell.ch, 'i');
        assert_eq!(i_cell.attr, pal.get(palette_slot::EDIT_MENU_HILITE));

        // Voce selezionata nel pulldown (`&Open..` -> indice 1 -> riga y=4): hotkey `O` = red on brightgreen!
        let snap = screen.snapshot_text();
        assert!(snap[3].contains("New"));
        assert!(snap[4].contains("Open.."));
        assert!(snap[5].contains("├────"));
        assert!(snap[6].contains("Close"));
    }

    #[test]
    fn vga_truecolor_sgr_matches_classic_vga_rgb() {
        // white (255,255,255) on deep Aurora navy blue (0,0,128)
        assert_eq!(
            vga_attr_to_truecolor_sgr(ColorAttr::from_fg_bg(15, 1)),
            "\x1b[38;2;255;255;255;48;2;0;0;128m"
        );
        // yellow (255,255,0) on black (0,0,0)
        assert_eq!(
            vga_attr_to_truecolor_sgr(ColorAttr::from_fg_bg(14, 0)),
            "\x1b[38;2;255;255;0;48;2;0;0;0m"
        );
    }

    #[test]
    fn mdi_windows_render_diff_hit_test_and_syntax() {
        let mut buffers = BufferManager::new();
        let b1 = buffers.create_buf("hello.c");
        let c1 = buffers.create_cursor(b1).unwrap();
        {
            let b = buffers.get_mut(b1).unwrap();
            b.insert_text(1, 1, "int main() { return 0; }");
        }

        let mut syn = SyntaxDef::new("xc");
        syn.options = SyntaxOptions::from_aml_flags("bcfn");
        syn.symbol_set_1 = "(){};".into();
        syn.add_keywords(["int", "return"]);

        let mut wm = WindowManager::new();
        let w1 = wm.create_window(Rect { x1: 2, y1: 1, x2: 40, y2: 10 });
        {
            let win = wm.get_mut(w1).unwrap();
            win.title = "hello.c".into();
            win.buf_id = Some(b1);
            win.cursor_id = Some(c1);
            win.syntax_obj = Some("xc".into());
        }

        let mut screen = VirtualScreen::new(60, 15);
        wm.render(&mut screen, &buffers, &|name| if name == "xc" { Some(&syn) } else { None });

        let snap = screen.snapshot_text();
        assert!(snap[1].contains("hello.c"));
        assert!(snap[2].contains("int main() { return 0; }"));
        assert!(snap[3].contains("------ End of Text ------"));

        // Diff incrementale
        let mut backend = HeadlessBackend::new(60, 15);
        let d1 = screen.compute_diff();
        assert_eq!(d1.len(), 60 * 15);
        backend.present(&d1, screen.cursor_pos).unwrap();
        assert_eq!(screen.compute_diff().len(), 0);

        // Hit-test
        assert_eq!(wm.window_at(4, 1), Some((w1, WindowRegion::CloseButton)));
        assert_eq!(wm.window_at(10, 1), Some((w1, WindowRegion::TitleBar)));
        assert_eq!(wm.window_at(10, 3), Some((w1, WindowRegion::Client)));
        assert_eq!(wm.window_at(40, 3), Some((w1, WindowRegion::ScrollVert)));
    }

    #[test]
    fn binary_control_chars_never_corrupt_screen_or_ansi_output() {
        let mut screen = VirtualScreen::new(20, 3);
        let attr = ColorAttr::from_fg_bg(15, 1);
        let raw = ['\x00', '\x07', '\x08', '\x0B', '\x0C', '\x0E', '\x1B', '\x7F', '\u{009B}'];
        for (i, &c) in raw.iter().enumerate() {
            screen.set_cell(i as i32, 0, c, attr);
        }
        let snap = screen.snapshot_text();
        let row0: Vec<char> = snap[0].chars().take(raw.len()).collect();
        assert_eq!(row0, vec![' ', '•', '◘', '♂', '♀', '♫', '←', '⌂', '·']);
        for ch in snap.join("").chars() {
            assert!(!ch.is_control(), "raw control char leaked into screen: {ch:?}");
        }

        let diffs = screen.compute_diff();
        let ansi = format_present_ansi(&diffs, None);
        // Strip intentional CSI sequences (`ESC [ ... final`) and assert no stray control chars remain
        let mut stripped = String::new();
        let mut it = ansi.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\x1b' && it.peek() == Some(&'[') {
                it.next();
                for sc in it.by_ref() {
                    if ('\x40'..='\x7e').contains(&sc) {
                        break;
                    }
                }
            } else {
                stripped.push(c);
            }
        }
        for c in stripped.chars() {
            assert!(!c.is_control(), "raw control char leaked into ANSI stream: {c:?}");
        }
        assert!(stripped.contains('←'));
        assert!(stripped.contains('⌂'));
        assert!(stripped.contains('·'));
    }
}
