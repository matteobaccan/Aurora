# 05 — Buffer, Editing, Folding, Encoding, and RegExp Engine (`aurora-buffer`, `aurora-regex`)

Sources: `DOC/REGEXP.DOX`, `DOC/USER.DOX`, `DOC/LANGUAGE.DOX`, `FEATURES.DOC`.

---

## 1. Buffer Model (`aurora-buffer`)

### 1.1 Core Data Structures
- **Multi-buffer**: global `BufferManager` registry indexed by `BufId` (1-based as in Aurora) supporting `currbuf`, `gotobuf`, `findbuf`, `getprevbuf`, and an ordered buffer list.
- **Lines (`Line`)**:
  - **1-based** indexing (`row = 1..=getlines()`), **1-based** columns (`col = 1..`).
  - Content: `LineData::Utf8(String)` for text buffers or `LineData::Raw(Vec<u8>)` for binary/hex buffers or files with non-UTF-8 bytes.
  - Per-line flags (`lineflag`): modified line (`'m'`), fold markers (open/closed/nested level), cached multi-line syntax state for O(1) rendering.
- **Buffer flags (`bufferflag`)**:
  - `changed` (modified), `readonly`, `binary`, `hex`, `fold_enabled`, `line_ending` (`CRLF`, `LF`, `CR`, or custom 1–2 byte delimiter!).
  - `tab_width` (`getbuftabs`/`setbuftabs`) and tab modes: **fixed**, **variable**, **smart** + real tabs (`\t`) with bidirectional `actualcol` ↔ `apparentcol` conversion.
  - `binary_len` (`getbinarylen`) for binary buffers (`createbbuf` / `loadbuf` in binary mode).
- **Encoding**:
  - Each buffer stores `TextEncoding` (`Utf8`, `Utf8Bom`, `Cp437`, `Cp850`, `Windows1252`, `Iso8859_1`, `Utf16Le`, `Utf16Be`, `Binary`).
  - On save (`savebuf`), preserves the original encoding and line endings unless explicitly changed.

### 1.2 Cursors (`Cursor`)
- A buffer can have **multiple cursors** (e.g., multiple windows/splits viewing the same file!).
- Per-cursor state: `row`, `col`, `insert_mode`, `color`, `last_row`/`last_col` (`lastpos`), **cursor stack** (`pushcursor`/`popcursor`), associated window (`getcurswin`).
- **Virtual space**: in Aurora, the cursor can be positioned past end-of-line (`col > getlinelen`); inserting text automatically pads the gap with spaces.

### 1.3 Bookmarks
- Identified by ID/name, bound to `(BufId, row, col)` with automatic line-number adjustment on line insertions/deletions.

### 1.4 Marks (`Mark`) and Block Operations
Four distinct mark types (all must be faithfully supported):
1. **`line`** (`markline`): contiguous range of whole lines (`top..=bot`).
2. **`column`** (`markcolumn`): rectangular block `(top..=bot, left..=right)` — essential in Aurora!
3. **`char`** (`markchar`): continuous span between two positions `(top, left)..=(bot, right)`.
4. **`stream`** (`markstream`): similar to `char` with CUA/stream-style extension.

Support for **multiple marks** (`usemark`, `currmark`, `copymark`) and all built-in block operations:
- `copyblock`, `copyblockover`, `moveblock`, `deleteblock`, `fillblock`
- `shiftblock` (indent/unindent, with real-tab expansion on line marks as specified in `WHATSNEW.DOC`)
- `caseblock` (upper/lower/flip/capitalize)
- `sortblock` (alphabetic/numeric sorting, asc/desc, case-sensitive/insensitive, by column on column marks)
- `formatblock` (wordwrap/paragraph reformatting within margins)
- `justblock` (left, right, center)
- `tabblock` (entab / detab)
- `saveblock`, `printblock`, `foldblock`.

### 1.5 Unlimited Undo / Redo
- Per-buffer undo stack (`undosize` to configure/enable).
- Reversible atomic operations: insert/delete/replace chars, insert/delete/split/join lines, fold flag changes.
- **Programmable grouping**: `undobegin` / `undoend` (nestable) + `undocursor` to restore cursor position on `undo`/`redo`.

### 1.6 Folding and Outlining
- Full support for **nested folds** (open and closed):
  - `createfold`, `destroyfold`, `openfold`, `closefold`, `foldblock`, `fold?`, `getfold`, `foldoptions`.
  - Real-line ↔ visible-line mapping (`actualrow` ↔ `apparentrow`) skipping lines inside closed folds.
  - Searching through or skipping closed folds.
  - Exporting/saving with or without fold markers.

### 1.7 Hex and Binary Mode
- Loading files in fixed-length records (`binarylen`, e.g., 16 or 64 bytes per line).
- Hexadecimal view and editing (offset + hex bytes + ASCII/CP437 column), editable on both the hex side and character side, with byte-exact saving that does not alter line endings.

---

## 2. Aurora RegExp Dialect Specification (`aurora-regex`)

Source: `DOC/REGEXP.DOX`. **Important**: Aurora's RegExp syntax is **NOT standard PCRE / Rust `regex`** — it has critical differences requiring a dedicated compiler/engine (or translator + dedicated NFA/backtracking engine supporting lazy/greedy quantifiers, reverse search, and block bounds)!

### 2.1 Complete Operator Table

| Operator | Exact Aurora Semantics | Difference from Standard PCRE |
|---|---|---|
| `^` | Start of line (or left column of mark with `'b'` option) | Respects `'b'` mark column |
| `$` | End of line (or right column of mark with `'b'` option) | Respects `'b'` mark column |
| `.` | Any single character | Same |
| `[abc]`, `[a-z]` | Character class (**always case-sensitive**, even with `'i'` option!) | Case-sensitive even with `'i'` |
| `[~abc]` | Negated character class (`~` only as first char after `[`) | Uses `~` instead of `^`! |
| `?` | 0 or 1 occurrence of the preceding pattern | Same |
| `\|` | Alternation (`a\|b`), **atom/group-local precedence**: `thes\|me` matches `these` or `theme`! | Higher precedence than PCRE! |
| `*` | 0 or more occurrences — **MINIMAL (lazy / non-greedy) closure** | In PCRE `*` is greedy! |
| `+` | 1 or more occurrences — **MINIMAL (lazy / non-greedy) closure** | In PCRE `+` is greedy! |
| `@` | 0 or more occurrences — **MAXIMAL (greedy) closure** | Unique to Aurora (PCRE `.*`) |
| `#` | 1 or more occurrences — **MAXIMAL (greedy) closure** | Unique to Aurora (PCRE `.+`) |
| `{ ... }` | Grouping and **capture tag** (`\1`..`\9`, ordered by leftmost `{`) | Uses `{}` instead of `()`! |
| `\` | Literal escape (`\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, `\xHH`, `\\`, `\.`, etc.) | — |

### 2.2 Replacement Patterns (`replace`, `sub`)
- `\0`: the entire matched text.
- `\1` .. `\9`: the contents of the corresponding `{...}` capture group (1-based).
- `\\`: literal backslash.

### 2.3 Search Options (`find`, `replace`, `pos`, `parse`, `scanfile`)
- `i`: ignore case (except inside `[...]`).
- `r`: reverse (backward search).
- `w`: whole word (configurable word delimiters).
- `x`: enable Aurora Regular Expressions.
- `b`: restrict search to active mark (anchoring `^`/`$` to mark columns).
- `g`: global (from start/end of buffer).
- `f`: include or skip closed folds.
- `a`: replace all.
- `*`: wildcard / auxiliary options documented in `FUNCTION.DOX`.

### 2.4 Recommended Design for `aurora-regex`
Implement a **clean, dedicated NFA / backtracking VM engine** (PikeVM / bounded backtracking style with anti-ReDoS protection) that:
- Parses Aurora syntax directly (handling exact local precedence of `|` on atoms such as `thes|me` → `the(s|m)e`!).
- Natively supports lazy `*`/`+` and greedy `@`/`#`, `{}` captures `\0..\9`, `[~...]`, `\xHH`.
- Supports forward and reverse search on both `&str` and `&[u8]` (for binary buffers) with arbitrary column bounds (`start_col..=end_col`).
