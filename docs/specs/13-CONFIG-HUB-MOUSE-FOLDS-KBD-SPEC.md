# Aurora-RS — Specification 13: Interactive Configuration Hub (`CFG/*.AML`), Full `MOUSE.AML` Marking, Automatic Fold Loading & Context Help (Milestone M15 / v0.6.0)

**Scope**: Close the final remaining classic Aurora/32 v3.3 features documented in `FEATURES.DOC`, `MOUSE.AML`, `CFG/*.AML`, and `DOC/USER.DOX`.

---

## 1. Persistent Configuration (`aurora.cfg`) & Interactive Configuration Hub (`CFGMAIN.AML`)

### 1.1 `EditorConfig` Extensions (`aurora-core/src/settings.rs`)
Add the remaining `CFG/*.AML` options and zero-dependency key=value persistence (`aurora.cfg`):
- `mou_mark: char` — default mouse-drag mark type (`'s'` Stream, `'k'` Column, `'l'` Line; matches `MOUSE.AML` `_MouMark`).
- `win_border: char` — restored MDI window border style (`'1'` Single, `'2'` Double, `'n'` None).
- `fmgr_name_case: char` — File Manager filename display case (`'o'` Original, `'l'` lowercase, `'u'` UPPERCASE, `'c'` Capitalized — `FEATURES.DOC`).
- `auto_load_folds: bool` — automatically reconstruct folds from `FoldSign` markers when loading files (`FEATURES.DOC`).
- `save_config_file(path, &EditorConfig)` & `load_config_file(path) -> EditorConfig` (auto-loaded at boot if `aurora.cfg` exists in `bootpath` or `start_dir`, saved by `Set -> Save Configuration`).

### 1.2 Interactive Configuration Hub (`crates/aurora-cli/src/config_hub.rs`)
Selecting **`Set -> Configuration and Setup..`** opens a classic Aurora/32 category selector popup (`Configuration and Setup`) mirroring `D:\a\CFG\CFGMAIN.AML`:
1. **Default Settings (`DefaultSet`)** — toggle defaults for new windows (AutoIndent, Backup, Insert, LiveWrap, MatchChar, SmartTabs, Translate, Undo, VarTabs, WordWrap, Syntax).
2. **Margins & Tabs (`CFGMARG.AML`)** — LMargin, RMargin, TabWidth, VarTabs.
3. **Editing Behavior (`CFGEDIT1/2.AML`)** — DelJoin, BakJoin, UndoSize, BinaryLength, ClipName, FoldSign.
4. **Saving & Backups (`CFGSAVE.AML`)** — SaveOpt (`t/e/x/z`), BackupDir, BackupExt, AutoSave minutes, AutoLoadFolds.
5. **Line Delimiters (`CFGLDLM.AML`)** — cycle/choose CRLF, LF, CR.
6. **File Manager (`CFGFMGR.AML`)** — Confirm Delete, Confirm Replace, Quit on Open, Default Sort, Filename Case.
7. **Mouse & Prompts (`CFGMOUSE/CFGPROM.AML`)** — Mouse Mark Mode (`s`/`k`/`l`), PromptStyle (`d`/`c`/`1`/`2`), HistSize, SaveHistory, SavePosition.
8. **International Date/Time (`CFGINTNL.AML`)** — DateOpt (`dmy`/`mdy`/`ymd`), DateSep, TimeOpt (`24`/`12`), TimeSep.
9. **Printer Settings (`CFGPRINT.AML`)** — Device, PageLen, Header, Footer, `h/f/p/l/e` flags.
10. **Color Palette (`PALETTE/*.AML`)** — live 6-palette switcher.
11. **Keyboard Style (`STYLE/*.AML`)** — Aurora / CUA / Brief / WordStar / QEdit.
12. **Save Configuration (`CFGUPD.AML`)** — writes `aurora.cfg` + `default.prj`.

Each category opens a real `FormDialog` (`FormKind::ConfigSection(u8)`) whose fields/checkboxes update `self.config` live!

---

## 2. Automatic Fold Saving & Loading (`FEATURES.DOC`)

- When `Buffer::save_file_with_opts` saves a buffer containing folds, lines carry `FoldSign` comments (e.g. ` [fold]  {` / ` [fold]  }` or ` [fold]  open` / ` [fold]  closed`).
- On load (`Buffer::load_folds_from_markers(&mut self, fold_sign: &str)`), Aurora-RS scans lines for `<fold_sign>open`, `<fold_sign>closed`, and `<fold_sign>end` markers, strips the marker suffixes from display text, and reconstructs the exact nested `fold_open` / `fold_closed` / `hidden` / `fold_depth` tree!
- Saving with `save_file_with_opts` emits matching `<fold_sign>open`, `<fold_sign>closed`, and `<fold_sign>end` markers on fold boundary lines so round-trip Save → Close → Reopen restores every fold state losslessly!

---

## 3. Full `MOUSE.AML` Behavior

1. **Mouse Drag Marking in Edit Client Area**:
   - `<lbutton>` in Edit client area sets cursor and starts `MouseDrag::Mark { win_id, bid, anchor, started: false }`.
   - Moving while pressed (`<lmouse>`) transitions `started = true`, destroys any prior mark, starts a new mark (`MarkType` determined by `config.mou_mark`: `'k'` Column, `'l'` Line, else Stream), and updates `mark.end` live as the mouse moves!
   - `<lbuttonup>` / `<lrelease>` stops marking (`mark.extending = false`) so the user can immediately copy/move/delete the dragged selection.
2. **Double-Click Word Selection in Edit (`<ldouble>`)**:
   - Double-clicking on a word in an Edit window marks that entire word cleanly (`mark_word_at_cursor`).
3. **Split Hex View Pane Click (`MOUSE.AML:77-83`)**:
   - Clicking left of the `│` divider in Split Hex View focuses the text pane (`hex_nibble = None`) and positions cursor at the clicked char.
   - Clicking right of the `│` divider focuses the hex pane (`hex_nibble = Some(0)`) and computes the exact byte column from `(x - div_x - 2) / 3`!
4. **Right-Click Context Action (`MOUSE.AML:25-39`)**:
   - `<rbutton>` in Edit/FMGR client area opens the menubar (`open_menubar(0)`).
   - `<rbutton>` on TitleBar opens the File Manager in the current directory.

---

## 4. Additional Classic `FEATURES.DOC` Commands

- **Count Occurrences (`Search -> Count Occurrences` / `<ctrl alt f>`)**: counts all occurrences of the current search pattern (respecting `search_opts`, `search_block_only`, and `search_skip_folds`) and displays the exact count + matching line count.
- **Previous & Next Paragraph**: `<ctrl alt up>` (previous paragraph) and `<ctrl alt down>` (next paragraph), plus `Paragrph` macro.
- **Context-Sensitive Help Word Lookup (`Shift+F1` / `Shift+F2`)**: inspects the identifier under the cursor in the active Edit window; if it matches an AML built-in/library function or topic, jumps directly to its reference entry/signature in a `[Help: <word>]` window!
- **Dynamic `KBD.AML` Custom Key Dispatch**: if a user script or `KBD.AML` registered a custom `key <...>` handler on the active object (`edit`/`fmgr`), `handle_normal_key` can invoke it cleanly before falling back to native shortcuts (opt-in when custom keys are defined on user objects).

---

## 5. Verification Plan

Add `m15_config_hub_mouse_marking_fold_reload_and_context_help` E2E test verifying:
1. `EditorConfig` save/load round-trip (`aurora.cfg`).
2. Interactive Configuration Hub popup + section form submit modifying live `config`.
3. Lossless Fold Save → Reload round-trip (`FoldSign` open & closed folds restored on disk reload!).
4. Mouse drag marking (`<lbutton>` -> `<lmouse>` -> `<lbuttonup>`) creating a closed mark on dragged range, `<ldouble>` marking word, Split Hex right-pane click setting `hex_nibble = Some(0)` at exact byte column, and `<rbutton>` opening menu!
5. `Count Occurrences`, Previous/Next Paragraph, and Context-Sensitive `Shift+F1` word help lookup.
6. Strict `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings) + full `cargo test --workspace` + release/debug builds.
