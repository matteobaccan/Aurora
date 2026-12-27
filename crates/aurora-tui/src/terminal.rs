// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Driver terminale raw-mode multipiattaforma (Windows Win32 Console API + Unix termios/VT100)
//! senza dipendenze esterne. Supporta tastiera completa, mouse click/move/wheel e resize.

use crate::backend::InputEvent;
use aurora_core::{AuroraError, Result};

/// Parsa una sequenza ANSI/VT100 (CSI/SS3/SGR-1006 mouse/Alt+char) in `InputEvent`.
/// Usata sia sul backend Unix che nei test unitari multipiattaforma.
pub fn parse_ansi_input(bytes: &[u8]) -> Option<(InputEvent, usize)> {
    if bytes.is_empty() {
        return None;
    }
    let b0 = bytes[0];

    // Singolo ESC o sequenza escape
    if b0 == 0x1B {
        if bytes.len() == 1 {
            return Some((
                InputEvent::Key {
                    aml_name: "<esc>".into(),
                    ch: None,
                },
                1,
            ));
        }
        // CSI: ESC [ ...
        if bytes[1] == b'[' {
            // SGR Mouse: ESC [ < Cb ; Cx ; Cy M/m
            if bytes.len() >= 6 && bytes[2] == b'<'
                && let Some(end_idx) = bytes[3..].iter().position(|&b| b == b'M' || b == b'm') {
                    let end = 3 + end_idx;
                    let is_release = bytes[end] == b'm';
                    let body = std::str::from_utf8(&bytes[3..end]).ok()?;
                    let mut parts = body.split(';');
                    let cb: u16 = parts.next()?.parse().ok()?;
                    let cx: u16 = parts.next()?.parse().ok()?;
                    let cy: u16 = parts.next()?.parse().ok()?;
                    let x = cx.saturating_sub(1);
                    let y = cy.saturating_sub(1);
                    let aml_name = if (cb & 64) != 0 {
                        if (cb & 1) == 0 {
                            "<wheelup>"
                        } else {
                            "<wheeldown>"
                        }
                    } else if (cb & 32) != 0 {
                        "<move>"
                    } else {
                        match (cb & 3, is_release) {
                            (0, false) => "<lbutton>",
                            (0, true) => "<lbuttonup>",
                            (1, false) => "<cbutton>",
                            (1, true) => "<cbuttonup>",
                            (2, false) => "<rbutton>",
                            (2, true) => "<rbuttonup>",
                            _ => "<move>",
                        }
                    };
                    return Some((
                        InputEvent::Mouse {
                            aml_name: aml_name.into(),
                            x,
                            y,
                        },
                        end + 1,
                    ));
                }
            // CSI standard: termina con byte 0x40..=0x7E
            if let Some(rel_end) = bytes[2..].iter().position(|&b| (0x40..=0x7E).contains(&b)) {
                let end = 2 + rel_end;
                let final_ch = bytes[end] as char;
                let params = std::str::from_utf8(&bytes[2..end]).unwrap_or("");
                if let Some(name) = decode_csi_key(params, final_ch) {
                    return Some((
                        InputEvent::Key {
                            aml_name: name,
                            ch: None,
                        },
                        end + 1,
                    ));
                }
                return Some((
                    InputEvent::Key {
                        aml_name: "<esc>".into(),
                        ch: None,
                    },
                    end + 1,
                ));
            }
        }
        // SS3: ESC O P/Q/R/S (F1..F4)
        if bytes[1] == b'O' && bytes.len() >= 3 {
            let name = match bytes[2] {
                b'P' => "<f1>",
                b'Q' => "<f2>",
                b'R' => "<f3>",
                b'S' => "<f4>",
                b'H' => "<home>",
                b'F' => "<end>",
                _ => "<esc>",
            };
            return Some((
                InputEvent::Key {
                    aml_name: name.into(),
                    ch: None,
                },
                3,
            ));
        }
        // Alt + carattere stampabile
        if (0x20..=0x7E).contains(&bytes[1]) {
            let c = (bytes[1] as char).to_ascii_lowercase();
            return Some((
                InputEvent::Key {
                    aml_name: format!("<alt {c}>"),
                    ch: None,
                },
                2,
            ));
        }
    }

    // Tasti di controllo ASCII
    match b0 {
        b'\r' | b'\n' => {
            return Some((
                InputEvent::Key {
                    aml_name: "<enter>".into(),
                    ch: None,
                },
                1,
            ));
        }
        b'\t' => {
            return Some((
                InputEvent::Key {
                    aml_name: "<tab>".into(),
                    ch: None,
                },
                1,
            ));
        }
        0x00 => {
            return Some((
                InputEvent::Key {
                    aml_name: "<ctrl space>".into(),
                    ch: None,
                },
                1,
            ));
        }
        0x08 | 0x7F => {
            return Some((
                InputEvent::Key {
                    aml_name: "<backspace>".into(),
                    ch: None,
                },
                1,
            ));
        }
        1..=26 => {
            let letter = (b'a' + (b0 - 1)) as char;
            return Some((
                InputEvent::Key {
                    aml_name: format!("<ctrl {letter}>"),
                    ch: None,
                },
                1,
            ));
        }
        _ => {}
    }

    // Carattere UTF-8 stampabile
    if let Ok(s) = std::str::from_utf8(bytes)
        && let Some(ch) = s.chars().next() {
            return Some((
                InputEvent::Key {
                    aml_name: format!("<{ch}>"),
                    ch: Some(ch),
                },
                ch.len_utf8(),
            ));
        }
    None
}

fn decode_csi_key(params: &str, final_ch: char) -> Option<String> {
    let mut parts = params.split(';');
    let p1 = parts.next().unwrap_or("");
    let p2 = parts.next().unwrap_or("");
    let mod_prefix = match p2 {
        "2" => "shift ",
        "3" => "alt ",
        "4" => "shift alt ",
        "5" => "ctrl ",
        "6" => "ctrl shift ",
        "7" => "ctrl alt ",
        "8" => "ctrl shift alt ",
        _ => "",
    };
    let base = match final_ch {
        'A' => "up",
        'B' => "down",
        'C' => "right",
        'D' => "left",
        'H' => "home",
        'F' => "end",
        'P' => "f1",
        'Q' => "f2",
        'R' => "f3",
        'S' => "f4",
        'Z' => return Some("<shift tab>".into()),
        '~' => match p1 {
            "1" | "7" => "home",
            "2" => "ins",
            "3" => "del",
            "4" | "8" => "end",
            "5" => "pgup",
            "6" => "pgdn",
            "11" => "f1",
            "12" => "f2",
            "13" => "f3",
            "14" => "f4",
            "15" => "f5",
            "17" => "f6",
            "18" => "f7",
            "19" => "f8",
            "20" => "f9",
            "21" => "f10",
            "23" => "f11",
            "24" => "f12",
            _ => return None,
        },
        _ => return None,
    };
    Some(format!("<{mod_prefix}{base}>"))
}

/// Converte un Win32 Virtual-Key code + stato modificatori + Unicode char nel nome evento AML esatto.
pub fn map_win32_key(vk: u16, unicode_char: u16, ctrl: bool, alt: bool, shift: bool) -> Option<InputEvent> {
    // Ignora i tasti modificatori isolati (Shift, Ctrl, Alt, CapsLock, NumLock)
    if matches!(vk, 0x10 | 0x11 | 0x12 | 0x14 | 0x90 | 0x91 | 0x5B | 0x5C) {
        return None;
    }

    // Distinguish European AltGr (`ctrl && alt` producing a printable Unicode char)
    // from true `Ctrl+Alt` shortcuts (`<ctrl alt up>`, `<ctrl alt f>`, `<ctrl alt c>`, etc.).
    let is_altgr = ctrl && alt && unicode_char >= 0x20;
    let mut mod_prefix = String::new();
    if !is_altgr {
        if ctrl {
            mod_prefix.push_str("ctrl ");
        }
        if alt {
            mod_prefix.push_str("alt ");
        }
        if shift {
            mod_prefix.push_str("shift ");
        }
    }

    // Handle `Ctrl+Space` / `Alt+Space` BEFORE printable char fallback (`<ctrl space>` completion!)
    if !is_altgr && (ctrl || alt) && vk == 0x20 {
        return Some(InputEvent::Key {
            aml_name: format!("<{mod_prefix}space>"),
            ch: None,
        });
    }

    let special = match vk {
        0x08 => Some("backspace"),
        0x09 => Some("tab"),
        0x0C => Some("center"), // VK_CLEAR (numpad 5 -> `adjustrow`)
        0x0D => Some("enter"),
        0x1B => Some("esc"),
        0x21 => Some("pgup"),
        0x22 => Some("pgdn"),
        0x23 => Some("end"),
        0x24 => Some("home"),
        0x25 => Some("left"),
        0x26 => Some("up"),
        0x27 => Some("right"),
        0x28 => Some("down"),
        0x2C => Some("prtsc"), // VK_SNAPSHOT
        0x2D => Some("ins"),
        0x2E => Some("del"),
        0x6A => Some("grey*"), // VK_MULTIPLY (a.asm line 5306 -> Paste)
        0x6B => Some("grey+"), // VK_ADD      (a.asm line 5306 -> Copy)
        0x6D => Some("grey-"), // VK_SUBTRACT (a.asm line 5306 -> Cut)
        0x6F => Some("grey/"), // VK_DIVIDE   (a.asm line 5306 -> Clear)
        0x70 => Some("f1"),
        0x71 => Some("f2"),
        0x72 => Some("f3"),
        0x73 => Some("f4"),
        0x74 => Some("f5"),
        0x75 => Some("f6"),
        0x76 => Some("f7"),
        0x77 => Some("f8"),
        0x78 => Some("f9"),
        0x79 => Some("f10"),
        0x7A => Some("f11"),
        0x7B => Some("f12"),
        _ => None,
    };

    if let Some(name) = special {
        return Some(InputEvent::Key {
            aml_name: format!("<{mod_prefix}{name}>"),
            ch: None,
        });
    }

    // Ctrl+simbolo / Alt+simbolo (`KBD.AML`: <ctrl ->, <alt ->, <alt [>, <alt ]>, <alt \>, <ctrl ]>, <ctrl \>)
    if !is_altgr && (ctrl || alt) {
        let sym = match vk {
            0xBD => Some("-"),
            0xBB => Some("="),
            0xDB => Some("["),
            0xDC => Some("\\"),
            0xDD => Some("]"),
            0xBE => Some("."),
            _ => None,
        };
        if let Some(s) = sym {
            return Some(InputEvent::Key {
                aml_name: format!("<{mod_prefix}{s}>"),
                ch: None,
            });
        }
    }

    // Ctrl+lettera / Alt+lettera / multi-modificatore (es. <ctrl shift o>, <ctrl alt f>, <ctrl alt c>)
    if !is_altgr && (ctrl || alt) && (0x41..=0x5A).contains(&vk) {
        let letter = (vk as u8 as char).to_ascii_lowercase();
        return Some(InputEvent::Key {
            aml_name: format!("<{mod_prefix}{letter}>"),
            ch: None,
        });
    }
    if !is_altgr && (ctrl || alt) && (0x30..=0x39).contains(&vk) {
        let digit = vk as u8 as char;
        return Some(InputEvent::Key {
            aml_name: format!("<{mod_prefix}{digit}>"),
            ch: None,
        });
    }

    // Carattere stampabile (inclusi simboli AltGr e Unicode)
    if unicode_char >= 0x20
        && let Some(ch) = char::from_u32(unicode_char as u32) {
            return Some(InputEvent::Key {
                aml_name: format!("<{ch}>"),
                ch: Some(ch),
            });
        }

    None
}

// ---------------------------------------------------------------------------
// Backend nativo Windows (Win32 Console API via kernel32.dll)
// ---------------------------------------------------------------------------
#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;

    const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    const ENABLE_WINDOW_INPUT: u32 = 0x0008;
    const ENABLE_MOUSE_INPUT: u32 = 0x0010;
    const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;

    const KEY_EVENT: u16 = 0x0001;
    const MOUSE_EVENT: u16 = 0x0002;
    const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;

    const RIGHT_ALT_PRESSED: u32 = 0x0001;
    const LEFT_ALT_PRESSED: u32 = 0x0002;
    const RIGHT_CTRL_PRESSED: u32 = 0x0004;
    const LEFT_CTRL_PRESSED: u32 = 0x0008;
    const SHIFT_PRESSED: u32 = 0x0010;

    const MOUSE_MOVED: u32 = 0x0001;
    const DOUBLE_CLICK: u32 = 0x0002;
    const MOUSE_WHEELED: u32 = 0x0004;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Coord {
        x: i16,
        y: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct SmallRect {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }

    #[repr(C)]
    struct ConsoleScreenBufferInfo {
        dw_size: Coord,
        dw_cursor_position: Coord,
        w_attributes: u16,
        sr_window: SmallRect,
        dw_maximum_window_size: Coord,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyEventRecord {
        b_key_down: i32,
        w_repeat_count: u16,
        w_virtual_key_code: u16,
        w_virtual_scan_code: u16,
        unicode_char: u16,
        dw_control_key_state: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseEventRecord {
        dw_mouse_position: Coord,
        dw_button_state: u32,
        dw_control_key_state: u32,
        dw_event_flags: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WindowBufferSizeRecord {
        dw_size: Coord,
    }

    #[repr(C)]
    union InputEventUnion {
        key_event: KeyEventRecord,
        mouse_event: MouseEventRecord,
        window_buffer_size_event: WindowBufferSizeRecord,
    }

    #[repr(C)]
    struct InputRecord {
        event_type: u16,
        _pad: u16,
        event: InputEventUnion,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> Handle;
        fn GetConsoleMode(h_console: Handle, lp_mode: *mut u32) -> i32;
        fn SetConsoleMode(h_console: Handle, dw_mode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(
            h_console_output: Handle,
            lp_info: *mut ConsoleScreenBufferInfo,
        ) -> i32;
        fn ReadConsoleInputW(
            h_console_input: Handle,
            lp_buffer: *mut InputRecord,
            n_length: u32,
            lp_number_of_events_read: *mut u32,
        ) -> i32;
        fn SetConsoleOutputCP(w_code_page_id: u32) -> i32;
    }

    pub struct RawTerminal {
        h_in: Handle,
        h_out: Handle,
        orig_in_mode: u32,
        orig_out_mode: u32,
        active: bool,
        last_mouse_buttons: u32,
    }

    impl RawTerminal {
        pub fn enter() -> Result<Self> {
            unsafe {
                let h_in = GetStdHandle(STD_INPUT_HANDLE);
                let h_out = GetStdHandle(STD_OUTPUT_HANDLE);
                let mut orig_in = 0u32;
                let mut orig_out = 0u32;
                if GetConsoleMode(h_in, &mut orig_in) == 0 || GetConsoleMode(h_out, &mut orig_out) == 0 {
                    return Err(AuroraError::Io("Not attached to a Windows console".into()));
                }
                let _ = SetConsoleOutputCP(65001); // UTF-8 output
                let new_in = ENABLE_WINDOW_INPUT | ENABLE_MOUSE_INPUT | ENABLE_EXTENDED_FLAGS;
                let new_out = orig_out | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
                SetConsoleMode(h_in, new_in);
                SetConsoleMode(h_out, new_out);
                Ok(Self {
                    h_in,
                    h_out,
                    orig_in_mode: orig_in,
                    orig_out_mode: orig_out,
                    active: true,
                    last_mouse_buttons: 0,
                })
            }
        }

        pub fn size(&self) -> (u16, u16) {
            unsafe {
                let mut info = std::mem::zeroed::<ConsoleScreenBufferInfo>();
                if GetConsoleScreenBufferInfo(self.h_out, &mut info) != 0 {
                    let w = (info.sr_window.right - info.sr_window.left + 1).max(20) as u16;
                    let h = (info.sr_window.bottom - info.sr_window.top + 1).max(10) as u16;
                    return (w, h);
                }
            }
            (80, 25)
        }

        pub fn read_event(&mut self) -> Result<InputEvent> {
            loop {
                let mut rec = unsafe { std::mem::zeroed::<InputRecord>() };
                let mut read = 0u32;
                let ok = unsafe { ReadConsoleInputW(self.h_in, &mut rec, 1, &mut read) };
                if ok == 0 || read == 0 {
                    return Err(AuroraError::Io("ReadConsoleInputW failed".into()));
                }
                match rec.event_type {
                    KEY_EVENT => {
                        let ke = unsafe { rec.event.key_event };
                        if ke.b_key_down == 0 {
                            continue;
                        }
                        let ctrl = (ke.dw_control_key_state & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED)) != 0;
                        let alt = (ke.dw_control_key_state & (LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED)) != 0;
                        let shift = (ke.dw_control_key_state & SHIFT_PRESSED) != 0;
                        if let Some(ev) = map_win32_key(ke.w_virtual_key_code, ke.unicode_char, ctrl, alt, shift) {
                            return Ok(ev);
                        }
                    }
                    MOUSE_EVENT => {
                        let me = unsafe { rec.event.mouse_event };
                        let x = me.dw_mouse_position.x.max(0) as u16;
                        let y = me.dw_mouse_position.y.max(0) as u16;
                        if (me.dw_event_flags & MOUSE_WHEELED) != 0 {
                            let delta = (me.dw_button_state >> 16) as i16;
                            let name = if delta > 0 { "<wheelup>" } else { "<wheeldown>" };
                            return Ok(InputEvent::Mouse { aml_name: name.into(), x, y });
                        }
                        if (me.dw_event_flags & DOUBLE_CLICK) != 0 {
                            return Ok(InputEvent::Mouse { aml_name: "<ldouble>".into(), x, y });
                        }
                        if (me.dw_event_flags & MOUSE_MOVED) != 0 {
                            continue;
                        }
                        let prev = self.last_mouse_buttons;
                        self.last_mouse_buttons = me.dw_button_state;
                        if (me.dw_button_state & 1) != 0 && (prev & 1) == 0 {
                            return Ok(InputEvent::Mouse { aml_name: "<lbutton>".into(), x, y });
                        }
                        if (me.dw_button_state & 1) == 0 && (prev & 1) != 0 {
                            return Ok(InputEvent::Mouse { aml_name: "<lbuttonup>".into(), x, y });
                        }
                        if (me.dw_button_state & 2) != 0 && (prev & 2) == 0 {
                            return Ok(InputEvent::Mouse { aml_name: "<rbutton>".into(), x, y });
                        }
                    }
                    WINDOW_BUFFER_SIZE_EVENT => {
                        let (cols, rows) = self.size();
                        return Ok(InputEvent::Resize { cols, rows });
                    }
                    _ => {}
                }
            }
        }
    }

    impl Drop for RawTerminal {
        fn drop(&mut self) {
            if self.active {
                unsafe {
                    SetConsoleMode(self.h_in, self.orig_in_mode);
                    SetConsoleMode(self.h_out, self.orig_out_mode);
                }
                self.active = false;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Backend nativo Unix (Linux / macOS via stty + stdin + ANSI/SGR parser)
// ---------------------------------------------------------------------------
#[cfg(unix)]
mod platform {
    use super::*;
    use std::io::Read;
    use std::process::Command;

    pub struct RawTerminal {
        saved_stty: Option<String>,
        buf: Vec<u8>,
    }

    impl RawTerminal {
        pub fn enter() -> Result<Self> {
            let saved = Command::new("stty")
                .arg("-g")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            let _ = Command::new("stty").args(["raw", "-echo"]).status();
            Ok(Self {
                saved_stty: saved,
                buf: Vec::new(),
            })
        }

        pub fn size(&self) -> (u16, u16) {
            if let Ok(out) = Command::new("stty").arg("size").output() {
                let s = String::from_utf8_lossy(&out.stdout);
                let mut parts = s.split_whitespace();
                if let (Some(r), Some(c)) = (parts.next(), parts.next()) {
                    if let (Ok(rows), Ok(cols)) = (r.parse::<u16>(), c.parse::<u16>()) {
                        return (cols.max(20), rows.max(10));
                    }
                }
            }
            (80, 25)
        }

        pub fn read_event(&mut self) -> Result<InputEvent> {
            let mut stdin = std::io::stdin().lock();
            loop {
                if let Some((ev, consumed)) = parse_ansi_input(&self.buf) {
                    self.buf.drain(0..consumed);
                    return Ok(ev);
                }
                let mut tmp = [0u8; 32];
                let n = stdin
                    .read(&mut tmp)
                    .map_err(|e| AuroraError::Io(e.to_string()))?;
                if n == 0 {
                    return Err(AuroraError::Io("EOF on stdin".into()));
                }
                self.buf.extend_from_slice(&tmp[..n]);
            }
        }
    }

    impl Drop for RawTerminal {
        fn drop(&mut self) {
            if let Some(ref s) = self.saved_stty {
                let _ = Command::new("stty").arg(s).status();
            } else {
                let _ = Command::new("stty").arg("sane").status();
            }
        }
    }
}

pub use platform::RawTerminal;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_input_parser_decodes_keys_and_sgr_mouse() {
        let (ev, n) = parse_ansi_input(b"\x1b[A").unwrap();
        assert_eq!(n, 3);
        assert_eq!(ev, InputEvent::Key { aml_name: "<up>".into(), ch: None });

        let (ev, n) = parse_ansi_input(b"\x1b[21~").unwrap();
        assert_eq!(n, 5);
        assert_eq!(ev, InputEvent::Key { aml_name: "<f10>".into(), ch: None });

        let (ev, n) = parse_ansi_input(b"\x1bf").unwrap();
        assert_eq!(n, 2);
        assert_eq!(ev, InputEvent::Key { aml_name: "<alt f>".into(), ch: None });

        let (ev, n) = parse_ansi_input(b"\x0e").unwrap();
        assert_eq!(n, 1);
        assert_eq!(ev, InputEvent::Key { aml_name: "<ctrl n>".into(), ch: None });

        let (ev, _) = parse_ansi_input(b"\x1b[<0;12;5M").unwrap();
        assert_eq!(ev, InputEvent::Mouse { aml_name: "<lbutton>".into(), x: 11, y: 4 });

        let (ev, _) = parse_ansi_input(b"\x1b[<64;10;10M").unwrap();
        assert_eq!(ev, InputEvent::Mouse { aml_name: "<wheelup>".into(), x: 9, y: 9 });
    }

    #[test]
    fn win32_key_mapping_matches_aurora_key_names() {
        assert_eq!(
            map_win32_key(0x79, 0, false, false, false),
            Some(InputEvent::Key { aml_name: "<f10>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x51, 0, false, true, false),
            Some(InputEvent::Key { aml_name: "<alt q>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x4E, 14, true, false, false),
            Some(InputEvent::Key { aml_name: "<ctrl n>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x41, 'A' as u16, false, false, true),
            Some(InputEvent::Key { aml_name: "<A>".into(), ch: Some('A') })
        );
        // AltGr (`ctrl && alt`) produce il carattere stampabile `@`
        assert_eq!(
            map_win32_key(0x32, '@' as u16, true, true, false),
            Some(InputEvent::Key { aml_name: "<@>".into(), ch: Some('@') })
        );
        // Multi-modifier Win32 combos & `<ctrl space>`
        assert_eq!(
            map_win32_key(0x20, 0, true, false, false),
            Some(InputEvent::Key { aml_name: "<ctrl space>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x4F, 0, true, false, true),
            Some(InputEvent::Key { aml_name: "<ctrl shift o>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x26, 0, true, true, false),
            Some(InputEvent::Key { aml_name: "<ctrl alt up>".into(), ch: None })
        );
        assert_eq!(
            map_win32_key(0x46, 0, true, true, false),
            Some(InputEvent::Key { aml_name: "<ctrl alt f>".into(), ch: None })
        );
        // Unix ANSI `Ctrl+Space` (`0x00`) and `Ctrl+Alt+Up` (`ESC [ 1 ; 7 A`)
        assert_eq!(
            parse_ansi_input(b"\x00").unwrap().0,
            InputEvent::Key { aml_name: "<ctrl space>".into(), ch: None }
        );
        assert_eq!(
            parse_ansi_input(b"\x1b[1;7A").unwrap().0,
            InputEvent::Key { aml_name: "<ctrl alt up>".into(), ch: None }
        );
    }
}
