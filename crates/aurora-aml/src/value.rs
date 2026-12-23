// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Valori dinamici di AML (`Null`, `Int(i32)`, `Str(String)`, `Array`) con conversioni fedeli ad Aurora/32.

use std::fmt;

/// Costante AML `TO_END = -1` per slicing `s[i..TO_END]`.
pub const TO_END: i32 = -1;
/// Costante AML `LAST_CHAR = 0` per slicing `s[i..LAST_CHAR]`.
pub const LAST_CHAR: i32 = 0;

#[derive(Debug, Clone, PartialEq)]
pub enum AmlValue {
    Null,
    Int(i32),
    Str(String),
    Array(Vec<AmlValue>),
}

impl Default for AmlValue {
    fn default() -> Self {
        Self::Null
    }
}

impl AmlValue {
    #[inline]
    pub fn from_bool(b: bool) -> Self {
        Self::Int(if b { 1 } else { 0 })
    }

    /// Regola di verità AML (`LANGUAGE.DOX`): FALSE se `Null`, `0`, o stringa vuota `""`.
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Int(n) => *n != 0,
            Self::Str(s) => !s.is_empty(),
            Self::Array(v) => !v.is_empty(),
        }
    }

    /// Verifica se il valore è numerico (`numeric?` di Aurora/32).
    pub fn is_numeric(&self) -> bool {
        match self {
            Self::Int(_) => true,
            Self::Str(s) => parse_aml_int(s).is_some(),
            _ => false,
        }
    }

    /// Conversione implicita a `i32` per contesti aritmetici/bitwise.
    pub fn to_int(&self) -> i32 {
        match self {
            Self::Null => 0,
            Self::Int(n) => *n,
            Self::Str(s) => parse_aml_int(s).unwrap_or(0),
            Self::Array(v) => v.len() as i32,
        }
    }

    /// Conversione implicita a stringa per contesti stringa (`+`, `[]`, `length`, `:`).
    pub fn to_aml_string(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Int(n) => n.to_string(),
            Self::Str(s) => s.clone(),
            Self::Array(v) => format!("[array:{}]", v.len()),
        }
    }

    /// Lunghezza stringa o numero di elementi di un array (`length`).
    pub fn aml_length(&self) -> i32 {
        match self {
            Self::Null => 0,
            Self::Int(n) => n.to_string().len() as i32,
            Self::Str(s) => s.chars().count() as i32,
            Self::Array(v) => v.len() as i32,
        }
    }

    /// Operatore `+` in AML: somma se entrambi interi/numerici (non stringa letterale), altrimenti concatenazione.
    pub fn add(&self, rhs: &Self) -> Self {
        match (self, rhs) {
            (Self::Int(a), Self::Int(b)) => Self::Int(a.wrapping_add(*b)),
            (Self::Int(a), Self::Null) | (Self::Null, Self::Int(a)) => Self::Int(*a),
            (Self::Null, Self::Null) => Self::Null,
            _ => {
                let mut out = self.to_aml_string();
                out.push_str(&rhs.to_aml_string());
                Self::Str(out)
            }
        }
    }

    /// Operatore `==` in AML.
    pub fn aml_eq(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Null, Self::Null) => true,
            (Self::Null, Self::Int(0)) | (Self::Int(0), Self::Null) => true,
            (Self::Null, Self::Str(s)) | (Self::Str(s), Self::Null) => s.is_empty(),
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Str(a), Self::Str(b)) => a == b,
            (Self::Int(a), Self::Str(b)) | (Self::Str(b), Self::Int(a)) => {
                parse_aml_int(b).is_some_and(|n| n == *a) || b == &a.to_string()
            }
            (Self::Array(a), Self::Array(b)) => a == b,
            _ => false,
        }
    }

    /// Operatore `<` in AML (numerico se entrambi numerici, altrimenti lessicografico).
    pub fn aml_cmp(&self, rhs: &Self) -> std::cmp::Ordering {
        if self.is_numeric() && rhs.is_numeric() {
            self.to_int().cmp(&rhs.to_int())
        } else {
            self.to_aml_string().cmp(&rhs.to_aml_string())
        }
    }

    /// Operatore format `val : width [: pad]` (`LANGUAGE.DOX`).
    pub fn format_field(&self, width: i32, pad: Option<&str>) -> String {
        let s = self.to_aml_string();
        let left_align = width < 0;
        let w = width.unsigned_abs() as usize;
        let cur_len = s.chars().count();
        if cur_len >= w {
            return s.chars().take(w).collect();
        }
        let need = w - cur_len;
        let pad_str = pad.filter(|p| !p.is_empty()).unwrap_or(" ");
        let padding: String = pad_str.chars().cycle().take(need).collect();
        if left_align {
            format!("{s}{padding}")
        } else {
            format!("{padding}{s}")
        }
    }

    /// Lettura subscript 1-based su stringa o array (`s[i]`, `s[i..j]`, `s[i:len]`).
    pub fn index_single(&self, idx_1: i32) -> AmlValue {
        match self {
            Self::Array(v) => {
                if idx_1 >= 1 && (idx_1 as usize) <= v.len() {
                    v[(idx_1 - 1) as usize].clone()
                } else {
                    Self::Null
                }
            }
            _ => {
                let s = self.to_aml_string();
                let chars: Vec<char> = s.chars().collect();
                let pos = resolve_pos_1based(idx_1, chars.len());
                if pos >= 1 && pos <= chars.len() {
                    Self::Str(chars[pos - 1].to_string())
                } else {
                    Self::Str(String::new())
                }
            }
        }
    }

    pub fn slice_range(&self, start_1: i32, end_1: i32) -> AmlValue {
        let s = self.to_aml_string();
        let chars: Vec<char> = s.chars().collect();
        let len = chars.len();
        if len == 0 {
            return Self::Str(String::new());
        }
        let s_pos = resolve_pos_1based(start_1, len);
        let e_pos = if end_1 == TO_END || end_1 == LAST_CHAR {
            len
        } else {
            resolve_pos_1based(end_1, len).min(len)
        };
        if s_pos == 0 || s_pos > e_pos || s_pos > len {
            return Self::Str(String::new());
        }
        Self::Str(chars[(s_pos - 1)..e_pos].iter().collect())
    }

    pub fn slice_len(&self, start_1: i32, count: i32) -> AmlValue {
        if count <= 0 {
            return Self::Str(String::new());
        }
        let s = self.to_aml_string();
        let chars: Vec<char> = s.chars().collect();
        let len = chars.len();
        let s_pos = resolve_pos_1based(start_1, len);
        if s_pos == 0 || s_pos > len {
            return Self::Str(String::new());
        }
        let end = (s_pos - 1 + count as usize).min(len);
        Self::Str(chars[(s_pos - 1)..end].iter().collect())
    }
}

fn resolve_pos_1based(idx: i32, len: usize) -> usize {
    if idx > 0 {
        idx as usize
    } else if idx == 0 {
        len
    } else {
        // Indici negativi contano dalla fine (`-1` = TO_END / ultimo carattere).
        let back = idx.unsigned_abs() as usize;
        len.saturating_sub(back.saturating_sub(1))
    }
}

pub fn parse_aml_int(s: &str) -> Option<i32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u32::from_str_radix(hex, 16).ok().map(|v| v as i32);
    }
    if let Some(hex) = t.strip_suffix('h').or_else(|| t.strip_suffix('H')) {
        if hex.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return u32::from_str_radix(hex, 16).ok().map(|v| v as i32);
        }
    }
    t.parse::<i64>().ok().map(|v| v as i32)
}

impl fmt::Display for AmlValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_aml_string())
    }
}
