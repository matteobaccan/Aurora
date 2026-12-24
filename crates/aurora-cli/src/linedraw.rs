// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Classic Aurora/32 Box & Line Drawing Mode (`Set -> Line Draw` / `Line Style`).
//!
//! Connects adjacent single/double CP437 box-drawing glyphs automatically as the cursor moves.

/// Active line drawing style matching `MENU.AML` -> `LineStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineDrawStyle {
    #[default]
    Off,
    Single,
    DoubleHorz,
    DoubleVert,
    Double,
    Eraser,
}

impl LineDrawStyle {
    pub fn flag_label(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Single => Some("L1"),
            Self::DoubleHorz => Some("Lh"),
            Self::DoubleVert => Some("Lv"),
            Self::Double => Some("L2"),
            Self::Eraser => Some("Le"),
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Single => "Single (┌──┐)",
            Self::DoubleHorz => "Double Horizontal (╒══╕)",
            Self::DoubleVert => "Double Vertical (╓──╖)",
            Self::Double => "Double (╔══╗)",
            Self::Eraser => "Eraser",
        }
    }

    /// Returns `(horz_weight, vert_weight)` where 0 = none, 1 = single, 2 = double.
    pub fn weights(self) -> (u8, u8) {
        match self {
            Self::Off | Self::Eraser => (0, 0),
            Self::Single => (1, 1),
            Self::DoubleHorz => (2, 1),
            Self::DoubleVert => (1, 2),
            Self::Double => (2, 2),
        }
    }
}

/// Direction of a line-draw step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawDir {
    Up,
    Down,
    Left,
    Right,
}

/// 4-arm connection descriptor: `(up, right, down, left)` each in `0..=2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Arms(u8, u8, u8, u8);

fn char_to_arms(ch: char) -> Arms {
    match ch {
        '─' => Arms(0, 1, 0, 1),
        '│' => Arms(1, 0, 1, 0),
        '┌' => Arms(0, 1, 1, 0),
        '┐' => Arms(0, 0, 1, 1),
        '└' => Arms(1, 1, 0, 0),
        '┘' => Arms(1, 0, 0, 1),
        '├' => Arms(1, 1, 1, 0),
        '┤' => Arms(1, 0, 1, 1),
        '┬' => Arms(0, 1, 1, 1),
        '┴' => Arms(1, 1, 0, 1),
        '┼' => Arms(1, 1, 1, 1),
        '═' => Arms(0, 2, 0, 2),
        '║' => Arms(2, 0, 2, 0),
        '╔' => Arms(0, 2, 2, 0),
        '╗' => Arms(0, 0, 2, 2),
        '╚' => Arms(2, 2, 0, 0),
        '╝' => Arms(2, 0, 0, 2),
        '╠' => Arms(2, 2, 2, 0),
        '╣' => Arms(2, 0, 2, 2),
        '╦' => Arms(0, 2, 2, 2),
        '╩' => Arms(2, 2, 0, 2),
        '╬' => Arms(2, 2, 2, 2),
        '╒' => Arms(0, 2, 1, 0),
        '╓' => Arms(0, 1, 2, 0),
        '╕' => Arms(0, 0, 1, 2),
        '╖' => Arms(0, 0, 2, 1),
        '╘' => Arms(1, 2, 0, 0),
        '╙' => Arms(2, 1, 0, 0),
        '╛' => Arms(1, 0, 0, 2),
        '╜' => Arms(2, 0, 0, 1),
        '╞' => Arms(1, 2, 1, 0),
        '╟' => Arms(2, 1, 2, 0),
        '╡' => Arms(1, 0, 1, 2),
        '╢' => Arms(2, 0, 2, 1),
        '╤' => Arms(0, 2, 1, 2),
        '╥' => Arms(0, 1, 2, 1),
        '╧' => Arms(1, 2, 0, 2),
        '╨' => Arms(2, 1, 0, 1),
        '╪' => Arms(1, 2, 1, 2),
        '╫' => Arms(2, 1, 2, 1),
        _ => Arms::default(),
    }
}

fn arms_to_char(a: Arms) -> char {
    let Arms(u, r, d, l) = a;
    // Normalize horizontal pair & vertical pair to compatible CP437 box glyphs.
    let h = r.max(l);
    let v = u.max(d);
    let ru = if u > 0 { v } else { 0 };
    let rd = if d > 0 { v } else { 0 };
    let rr = if r > 0 { h } else { 0 };
    let rl = if l > 0 { h } else { 0 };
    match (ru, rr, rd, rl) {
        (0, 1, 0, 0) | (0, 0, 0, 1) | (0, 1, 0, 1) => '─',
        (1, 0, 0, 0) | (0, 0, 1, 0) | (1, 0, 1, 0) => '│',
        (0, 1, 1, 0) => '┌',
        (0, 0, 1, 1) => '┐',
        (1, 1, 0, 0) => '└',
        (1, 0, 0, 1) => '┘',
        (1, 1, 1, 0) => '├',
        (1, 0, 1, 1) => '┤',
        (0, 1, 1, 1) => '┬',
        (1, 1, 0, 1) => '┴',
        (1, 1, 1, 1) => '┼',
        (0, 2, 0, 0) | (0, 0, 0, 2) | (0, 2, 0, 2) => '═',
        (2, 0, 0, 0) | (0, 0, 2, 0) | (2, 0, 2, 0) => '║',
        (0, 2, 2, 0) => '╔',
        (0, 0, 2, 2) => '╗',
        (2, 2, 0, 0) => '╚',
        (2, 0, 0, 2) => '╝',
        (2, 2, 2, 0) => '╠',
        (2, 0, 2, 2) => '╣',
        (0, 2, 2, 2) => '╦',
        (2, 2, 0, 2) => '╩',
        (2, 2, 2, 2) => '╬',
        (0, 2, 1, 0) => '╒',
        (0, 1, 2, 0) => '╓',
        (0, 0, 1, 2) => '╕',
        (0, 0, 2, 1) => '╖',
        (1, 2, 0, 0) => '╘',
        (2, 1, 0, 0) => '╙',
        (1, 0, 0, 2) => '╛',
        (2, 0, 0, 1) => '╜',
        (1, 2, 1, 0) => '╞',
        (2, 1, 2, 0) => '╟',
        (1, 0, 1, 2) => '╡',
        (2, 0, 2, 1) => '╢',
        (0, 2, 1, 2) => '╤',
        (0, 1, 2, 1) => '╥',
        (1, 2, 0, 2) => '╧',
        (2, 1, 0, 1) => '╨',
        (1, 2, 1, 2) => '╪',
        (2, 1, 2, 1) => '╫',
        _ => ' ',
    }
}

/// Computes the merged box-drawing glyph for a cell given its 4 neighbors `(up, right, down, left)`
/// and the newly drawn arm direction `dir`.
pub fn merge_with_neighbors(
    up_ch: char,
    right_ch: char,
    down_ch: char,
    left_ch: char,
    dir: DrawDir,
    style: LineDrawStyle,
) -> char {
    if style == LineDrawStyle::Eraser {
        return ' ';
    }
    let (hw, vw) = style.weights();
    let mut a = Arms(
        char_to_arms(up_ch).2,
        char_to_arms(right_ch).3,
        char_to_arms(down_ch).0,
        char_to_arms(left_ch).1,
    );
    match dir {
        DrawDir::Up => a.0 = vw,
        DrawDir::Right => a.1 = hw,
        DrawDir::Down => a.2 = vw,
        DrawDir::Left => a.3 = hw,
    }
    arms_to_char(a)
}

/// Opposite direction (the incoming arm into the destination cell).
pub fn opposite(dir: DrawDir) -> DrawDir {
    match dir {
        DrawDir::Up => DrawDir::Down,
        DrawDir::Down => DrawDir::Up,
        DrawDir::Left => DrawDir::Right,
        DrawDir::Right => DrawDir::Left,
    }
}
