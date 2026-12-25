# 16 — Full `TRAN.AML` Engine, Complete `MOUSE.AML`, `Replace/Append/Cancel` Save Dialog, `SaveMac` (`A.MAC`) & `TruncLength` (Milestone M18 / v0.9.0)

**Target Release**: `v0.9.0` (Milestone M18)  
**Sources Audited**: `D:\a\TRAN.AML`, `D:\a\MOUSE.AML`, `D:\a\CONFIG.AML`, `D:\a\EXT.AML`, `D:\a\KBD.AML`.

---

## 1. Objectives

Close the next set of deep classic Aurora/32 v3.3 parity features:
1. **Complete `TRAN.AML` Translation Engine**: distinguish immediate vs delimiter-triggered (`*`-suffixed) translations, support built-in & AML macro translations (`dt`, `bip*`, plus live `TRAN.AML` hot-reload on `<f3>` save), and add `Set -> Edit Translations (TRAN.AML)`.
2. **Complete `MOUSE.AML` Parity**: `MouMarkD` double-click marking (`'l'`/`'k'`/`'s'`), `<ltriple>` triple-click word marking, desktop background double-click → `Window List`, File Manager double-click to open/enter dir, and FMGR `<ctrl>` click mark toggle.
3. **Classic `Replace / Append / Cancel` (`rac`) Save Conflict Dialog**: when `Save As..` or `Block -> Save..` targets an existing file and `ConRpl` is enabled, offer **Replace**, **Append**, or **Cancel** (matching `EXT.AML` `askrac` & `MENU.AML` `rac`).
4. **Automatic Key Macro Persistence (`SaveMac` / `aurora.mac`)**: persist recorded & key-assigned macros across sessions when `SaveMac` is enabled.
5. **`TruncLength` Maximum Line Length at Load (`CONFIG.AML`)**: wrap/split overly long lines at `trunc_length` characters on text load when `trunc_length > 0`.
6. **Classic `KBD.AML` `<shift f12>` (`pickmacro`) & `<ctrl f1>` (`togglemode`)**.

---

## 2. Functional Specification

### 2.1 Complete `TRAN.AML` Engine
- Extend translation loading (`TranslationTable` in `extras.rs`) to preserve two buckets:
  - `immediate: HashMap<String, String>` — keys without trailing `*` (e.g., `adn -> and`, `teh -> the`, `e' -> è`, `aurora -> The Aurora Editor`): triggered as soon as the final character of the word is typed (bounded on the left by start-of-line or non-word char).
  - `delimited: HashMap<String, String>` — keys with trailing `*` stripped (e.g., `ian* -> ·─═■│Æ∩■═─·`, `batpar* -> %1 %2 ...`): triggered only when a word delimiter character (`space`, `enter`, punctuation) is typed after the word.
  - `macro_funcs: HashSet<String>` — AML `function <name>` translations loaded from `TRAN.AML` (e.g., `dt` inserts timestamp, `bip*` emits bell, or executes the loaded `tran` object method in `AmlVm`).
- Include built-in standalone defaults (classic `TRAN.AML` examples: `adn`, `asap`, `aurora`, `btw`, `don;t`, `etc`, `imho`, `incl`, `occurence`, `recieve`, `teh`) when no external `TRAN.AML` exists, and merge/override with `bootpath/TRAN.AML` and `start_dir/TRAN.AML`.
- Add `MenuAction::EditTranslations` (`Set -> Edit Translations..`, Macro `TranEdit`): opens `TRAN.AML` for editing; saving any file named `TRAN.AML` (`<f3>`) automatically hot-reloads `self.translations`!

### 2.2 Complete `MOUSE.AML` Parity
- Add `pub mou_mark_d: char` (`'l'` Line default, `'k'` Column, `'s'` Stream) to `EditorConfig` (persisted in `aurora.cfg` & hydrated from `CONFIG.AML` `MouMarkD`).
- In `app.rs` `handle_mouse`:
  - `<ldouble>` in Edit client area creates a mark of type `mou_mark_d` (`Line`/`Column`/`Stream`, `MOUSE.AML` L138–150).
  - `<ltriple>` in Edit client area marks the word under the cursor (`markword`, `MOUSE.AML` L156–162).
  - `<ldouble>` on desktop background (no window hit) opens `Window List` (`MOUSE.AML` L48–55).
  - `<ldouble>` in File Manager client area opens the clicked file or enters the clicked directory (`MOUSE.AML` L173–181).
  - `<ctrl lbutton>` in File Manager toggles the mark on the clicked entry (`MOUSE.AML` L192–195).

### 2.3 Classic `Replace / Append / Cancel` (`rac`) Save Conflict Dialog
- Add `ConfirmAction::SaveFileConflict { path: PathBuf, block_only: bool }` with buttons `["Replace", "Append", "Cancel"]`.
- When `PromptKind::SaveAs` or `PromptKind::SaveBlockAs` targets an already-existing file (`path.is_file()`) and `self.config.con_rpl` is true (and for `SaveAs`, `path` differs from the buffer's current path):
  - Opens the `Replace / Append / Cancel` dialog (`'r'` / `'a'` / `'c'` or arrows + Enter).
  - **Replace**: overwrites `path` normally.
  - **Append**: appends the buffer or marked block contents to the end of `path` using the buffer's line ending!
  - **Cancel**: aborts without modifying disk.

### 2.4 Key Macro Persistence (`SaveMac` / `aurora.mac`)
- Add `pub save_mac: bool` (default `false`) and `pub trunc_length: usize` (default `0`) to `EditorConfig` (persisted in `aurora.cfg` & hydrated from `CONFIG.AML`).
- Implement `save_key_macros_file` / `load_key_macros_file` in `extras.rs` for `aurora.mac` (serializing `recorded_macro` + `key_assigned_macros` cleanly as `[__scrap__]` and `[<key>]` sections of AML key names).
- Auto-loaded at `AuroraApp::boot` and saved on exit / `Save Configuration` when `config.save_mac` is true.

### 2.5 `TruncLength` Line Wrapping on Load
- In `Buffer::load_bytes` / `open_edit_file_with_options`, when `config.trunc_length > 0` and not binary mode, split any line exceeding `trunc_length` characters into consecutive lines of at most `trunc_length` characters (without marking the buffer dirty).

### 2.6 `<shift f12>` (`pickmacro`) & `<ctrl f1>` (`togglemode`)
- `<shift f12>`: opens the Macro List / Picklist popup (`pickmacro`, `KBD.AML` L50).
- `<ctrl f1>`: toggles compact vs extended UI mode (toggling Toolbar + Ruler cleanly on the active window, `KBD.AML` L44).

---

## 3. Acceptance Criteria

1. `cargo clippy --workspace --all-targets -- -D warnings` passes with **0 warnings**.
2. `cargo test --workspace` passes all existing 51 tests + new comprehensive E2E test `m18_tran_mouse_rac_savemac_trunclength_and_keys` verifying every feature above.
3. Both `target/release/aurora.exe` and `target/debug/aurora.exe` compile cleanly and report `Aurora-RS 0.9.0`.
