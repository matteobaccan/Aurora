// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Integrated F1 Help topics and classic Aurora/32 `DOC/*.DOX` loader.

use std::path::Path;

/// A single help topic with title and full text body.
#[derive(Debug, Clone)]
pub struct HelpTopic {
    pub id: String,
    pub title: String,
    pub body: String,
}

/// Returns all built-in help topics plus any classic `DOC/*.DOX` files found under `bootpath`.
pub fn load_help_topics(bootpath: &Path) -> Vec<HelpTopic> {
    let mut topics = vec![
        HelpTopic {
            id: "quickstart".into(),
            title: "Quick Reference & Navigation".into(),
            body: HELP_QUICKREF.into(),
        },
        HelpTopic {
            id: "kbd".into(),
            title: "Classic KBD.AML Keyboard Shortcuts".into(),
            body: HELP_KBD.into(),
        },
        HelpTopic {
            id: "regexp".into(),
            title: "Aurora RegExp Syntax & Options".into(),
            body: HELP_REGEXP.into(),
        },
        HelpTopic {
            id: "features".into(),
            title: "Binary /bN, Line Draw, Split, Diff & Git".into(),
            body: HELP_FEATURES.into(),
        },
        HelpTopic {
            id: "aml".into(),
            title: "AML Macro Engine & LIB.X Reference".into(),
            body: HELP_AML.into(),
        },
    ];

    // Also include authentic Aurora/32 DOC/*.DOX manuals if present in bootpath/DOC
    let doc_dir = bootpath.join("DOC");
    for (file, title) in [
        ("USER.DOX", "Aurora/32 User's Guide (DOC/USER.DOX)"),
        ("QUICKREF.DOX", "Aurora/32 Quick Reference (DOC/QUICKREF.DOX)"),
        ("REGEXP.DOX", "Aurora/32 RegExp Manual (DOC/REGEXP.DOX)"),
        ("LANGUAGE.DOX", "Aurora/32 AML Language Reference (DOC/LANGUAGE.DOX)"),
        ("TIPS.DOX", "Aurora/32 User Tips (DOC/TIPS.DOX)"),
    ] {
        let p = doc_dir.join(file);
        if let Ok(bytes) = std::fs::read(&p) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            topics.push(HelpTopic {
                id: format!("doc:{file}"),
                title: title.into(),
                body: text,
            });
        }
    }

    topics
}

const HELP_QUICKREF: &str = "\
AURORA-RS v1.8.0 (a64) — QUICK REFERENCE
========================================================================

WINDOW LAYOUT
  Row 0 : Combined live Title & Status Bar (T A U  I  [XX]  C.. L.. of..)
  Row 1 : Pull-down Menubar (F10 or Esc toggles; Alt+letter or mouse)
  Row 2 : Optional Toolbar (Window -> Tool Bar / Ctrl+F8)
          and Drive Bar in File Manager (<♦> <C> <D> ...)

ESSENTIAL KEYS
  F1           Open this integrated Help browser
  F3           Save current file
  F4           Open File Manager window
  F10 / Esc    Activate / close Menubar
  Alt+E        Open File / Binary Prompt (Up/Down scrolls history)
  Alt+F2       Live hot-reload MAIN.AML, aurora.cfg, TRAN.AML & palette
  Alt+Q        Close current window (prompts Yes/No/Cancel if unsaved)
  Alt+X        Exit Aurora-RS (prompts Yes/No/Cancel if unsaved)
  Ctrl+A       Cycle open MDI windows
  Alt+W        Open Window List popup
  Ctrl+F12     Open Macro List (74 macros)
";

const HELP_KBD: &str = "\
CLASSIC KBD.AML KEYBOARD SHORTCUTS
========================================================================

NAVIGATION
  Arrows             Move cursor 1 char / line
  Ctrl+Left / Right  Jump 5 characters left / right (Aurora/32 classic)
  Home / End         Start / End of line
  PgUp / PgDn        Page up / Page down
  Ctrl+PgUp / PgDn   Top / Bottom of file
  Ctrl+J             Go to Line..
  Alt+F3 / Ctrl+]    Jump to matching bracket () [] {} <>

TWO-PRESS BLOCK MARKING
  Alt+L              Mark Line   (1st press opens, 2nd press closes)
  Alt+B              Mark Column (1st press opens, 2nd press closes)
  Alt+A              Mark Char   (1st press opens, 2nd press closes)
  Alt+U              Unmark current block
  Alt+C / Alt+M      Copy / Move marked block
  Alt+D              Delete marked block
  Shift+F8 / F7      Indent / Unindent marked block

EDITING & CLIPBOARD
  Ctrl+U / Ctrl+Y    Undo / Redo (unlimited grouped stack)
  Grey+ / Ctrl+C     Copy (OS clipboard + internal clipboard)
  Grey- / Ctrl+X     Cut
  Grey* / Ctrl+V     Paste
  Ctrl+D             Toggle Line Drawing Mode (arrows draw CP437 boxes)
  Alt+= / Ctrl+F11   Open 256-character ASCII / CP437 Chart

SEARCH, REPLACE & MACROS
  Ctrl+F / F5        Find dialog (Ignore case, RegExp, Whole word, Reverse, Block)
  Ctrl+G             Find & Replace dialog (with Replace All option)
  Ctrl+L             Repeat last Find
  Ctrl+I             Live Incremental Search
  Ctrl+H             Find Occurrences popup
  Ctrl+S             Multi-file recursive SCAN
  Ctrl+R / Ctrl+E    Record / Play Key Macro
";

const HELP_REGEXP: &str = "\
AURORA REGULAR EXPRESSION DIALECT
========================================================================

METACHARACTERS
  ^  $          Start / End of line
  .             Any single character
  [abc]         Character class (ranges a-z supported)
  [~abc]        Negated character class (Aurora uses ~ instead of ^)
  ?             0 or 1 occurrence
  *  +          LAZY (shortest match) 0+ / 1+ closure
  @  #          GREEDY (longest match) 0+ / 1+ closure
  a|b           Local-precedence alternation
  {...}         Tagged capture group (referenced as \\0..\\9 in Replace)
  \\xHH          Hexadecimal byte literal

SEARCH OPTIONS
  i             Case-insensitive
  x             Enable Aurora RegExp engine
  w             Whole words only
  r             Reverse search
  b             Restrict search to current marked block
  a             Replace all occurrences
";

const HELP_FEATURES: &str = "\
BINARY /bN, LINE DRAW, SPLIT, DIFF, WATCHER & GIT
========================================================================

FIXED-RECORD BINARY MODE (/bN)
  Open any file with /b<N> suffix via CLI or Alt+E Prompt:
      aurora README.md/b16
  Displays fixed N-byte records with visible DOS CP437 control glyphs.
  Use Set -> Hex View for classic hexadecimal inspection.

COLOR PALETTES (LIVE PREVIEW)
  Set -> Color Palette.. cycles all 5 classic Aurora/32 palettes
  (Blue-Green, Fluorescent, Green Chrome, Red-Blue, Wimbledon) plus
  Monochrome with instant live preview on Up/Down.

LINE DRAWING MODE & ASCII CHART
  Set -> Line Draw (Ctrl+D) and Set -> Line Style choose Single, Double,
  Double Horizontal, Double Vertical, or Eraser. Moving with Arrows
  auto-joins corners and intersections (┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ ╔ ╗ ╚ ╝).
  Edit -> Ascii Chart.. (Alt+= or Ctrl+F11) opens the 16x16 CP437 grid.

SPLIT WINDOWS, TOOLBAR & MOUSE
  Window -> Split Horz (Alt+H) / Split Vert (Alt+V) split views.
  Window -> Tool Bar (Ctrl+F8) toggles clickable toolbar buttons.
  In restored/tiled windows: drag title bar to move, drag bottom-right
  corner to resize, click scrollbar to jump.

SIDE-BY-SIDE DIFF
  CLI: aurora --diff file1 file2
  Menu: File -> Compare Files.. or File Manager -> Compare Marked Files.
  Keys inside Diff: Arrows/PgUp/PgDn scroll, n/p jump next/prev hunk, Esc closes.

FILE WATCHER & GIT
  Open files are automatically checked for external disk modifications
  and offer a Yes/No reload confirmation dialog.
  Inside Git repos, File Manager shows the active branch and file flags
  (M, A, ?, D), and Edit -> File -> Git Diff / Git Blame open live views.
";

const HELP_AML: &str = "\
AML MACRO LANGUAGE & LIB.X ENGINE
========================================================================

CLI UTILITIES
  aurora --run MACRO/SIEVE.AML     Execute an AML macro
  aurora --eval \"upcase 'aurora'\"  Evaluate an inline AML expression
  aurora --boot /path/to/aurora    Boot a full Aurora/32 AML directory
  aurora --parse FILE.AML          Parse-check an AML script
  aurora --parse-dir DIR           Parse-check all .AML files in DIR
  aurora --palette COLOR.AML       Inspect all 74 VGA palette slots
  aurora --diff A B                Launch side-by-side Diff view

BUILT-IN LIB.X RECONSTRUCTION
  Aurora-RS embeds a clean-room open-source reconstruction of LIB.X
  (lib.aml) with the full 10-object hierarchy (prf, a, mon, win, prompt,
  popup, dialog, edit_fmgr, fmgr, edit), all 15 on* hooks, file I/O,
  buffer/cursor/mark/block/fold APIs, timers, clipboard and OS shell.
";
