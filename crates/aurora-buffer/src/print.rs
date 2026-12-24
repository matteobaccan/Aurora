// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Zero-dependency page-formatted printing & export engine (`CONFIG.AML` `Prt*` options).

/// Aurora/32 printer configuration (`CONFIG.AML` §Print).
#[derive(Debug, Clone)]
pub struct PrintConfig {
    pub device: String,
    pub page_lines: usize,
    pub line_spacing: usize,
    pub copies: usize,
    pub init_seq: String,
    pub top_margin: usize,
    pub bottom_margin: usize,
    pub left_margin: usize,
    pub right_margin: usize,
    pub header: String,
    pub footer: String,
    /// Flags: `h` header, `f` footer, `p` page numbers, `l` line numbers, `e` eject (`\x0C`), `s` separator rule.
    pub options: String,
}

impl Default for PrintConfig {
    fn default() -> Self {
        Self {
            device: "aurora-print.txt".into(),
            page_lines: 60,
            line_spacing: 1,
            copies: 1,
            init_seq: String::new(),
            top_margin: 1,
            bottom_margin: 1,
            left_margin: 0,
            right_margin: 80,
            header: String::new(),
            footer: String::new(),
            options: "hpe".into(),
        }
    }
}

impl PrintConfig {
    pub fn has_opt(&self, flag: char) -> bool {
        self.options
            .chars()
            .any(|c| c.eq_ignore_ascii_case(&flag))
    }
}

/// Formats `lines` into paginated plain text honoring margins, spacing, headers, footers,
/// page numbers, line numbers, separator rules, copies, and formfeeds (`\x0C`).
pub fn format_print_pages(title: &str, lines: &[&str], cfg: &PrintConfig) -> String {
    let mut out = String::new();
    let copies = cfg.copies.max(1);
    let page_lines = cfg.page_lines.max(6);
    let spacing = cfg.line_spacing.max(1);
    let left_pad = " ".repeat(cfg.left_margin);
    let width = cfg.right_margin.saturating_sub(cfg.left_margin).max(20);
    let show_hdr = cfg.has_opt('h');
    let show_ftr = cfg.has_opt('f');
    let show_page = cfg.has_opt('p');
    let show_lnum = cfg.has_opt('l');
    let show_sep = cfg.has_opt('s');
    let eject = cfg.has_opt('e');

    let overhead = cfg.top_margin
        + cfg.bottom_margin
        + if show_hdr || show_page { 1 + usize::from(show_sep) } else { 0 }
        + if show_ftr { 1 + usize::from(show_sep) } else { 0 };
    let body_capacity = page_lines.saturating_sub(overhead).max(1);
    let lines_per_page = (body_capacity / spacing).max(1);

    for _copy in 0..copies {
        if !cfg.init_seq.is_empty() {
            out.push_str(&cfg.init_seq);
        }
        let total_pages = lines.len().max(1).div_ceil(lines_per_page);
        for page_idx in 0..total_pages {
            let page_num = page_idx + 1;
            for _ in 0..cfg.top_margin {
                out.push('\n');
            }
            if show_hdr || show_page {
                let hdr_left = if cfg.header.is_empty() {
                    title.to_string()
                } else {
                    cfg.header.clone()
                };
                if show_page {
                    let pg = format!("Page {page_num}");
                    let gap = width.saturating_sub(hdr_left.chars().count() + pg.len()).max(1);
                    out.push_str(&format!("{left_pad}{hdr_left}{}{pg}\n", " ".repeat(gap)));
                } else {
                    out.push_str(&format!("{left_pad}{hdr_left}\n"));
                }
                if show_sep {
                    out.push_str(&format!("{left_pad}{}\n", "-".repeat(width)));
                }
            }

            let start = page_idx * lines_per_page;
            let end = (start + lines_per_page).min(lines.len());
            for (offset, &line) in lines[start..end].iter().enumerate() {
                let lnum = start + offset + 1;
                if show_lnum {
                    out.push_str(&format!("{left_pad}{lnum:>5}: {line}\n"));
                } else {
                    out.push_str(&format!("{left_pad}{line}\n"));
                }
                for _ in 1..spacing {
                    out.push('\n');
                }
            }

            if show_ftr {
                if show_sep {
                    out.push_str(&format!("{left_pad}{}\n", "-".repeat(width)));
                }
                out.push_str(&format!("{left_pad}{}\n", cfg.footer));
            }
            for _ in 0..cfg.bottom_margin {
                out.push('\n');
            }
            if eject {
                out.push('\x0C');
            }
        }
    }
    out
}
