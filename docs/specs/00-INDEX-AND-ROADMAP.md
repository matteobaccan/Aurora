# Aurora-RS — Indice delle Specifiche e Roadmap di Riscrittura

**Progetto**: Riscrittura multipiattaforma in Rust di **The Aurora Editor/32 v3.3** (*nText Research*, 1993–1998).  
**Strategia**: Motore nativo in Rust + piena compatibilità **AML (Aurora Macro Language)** + ricostruzione aperta di `LIB.X`, in modo da poter eseguire i **148 file `.AML` esistenti (27.903 righe)** incluse tutte le personalizzazioni locali, con supporto moderno **UTF-8 / CP437 / Windows-1252 / Binary-Hex** e **TUI terminale cross-platform** (Windows, Linux, macOS).

---

## Indice della documentazione di specifica

| # | Documento | Contenuto |
|---|---|---|
| 00 | [00-INDEX-AND-ROADMAP.md](./00-INDEX-AND-ROADMAP.md) | Visione, inventario numerico, roadmap incrementale (M0–M9) e criteri di accettazione |
| 01 | [01-ARCHITECTURE.md](./01-ARCHITECTURE.md) | Architettura del workspace Cargo, dipendenze, modello memoria/encoding, strategia cross-platform |
| 02 | [02-AML-LANGUAGE.md](./02-AML-LANGUAGE.md) | Specifica formale del linguaggio AML (lessico, grammatica, precedenze, OOP, eventi, preprocessore, `library`) |
| 03 | [03-BUILTIN-FUNCTIONS.md](./03-BUILTIN-FUNCTIONS.md) | Catalogo completo di tutte le ~351 funzioni built-in del motore (`A.EXE`) mappate sui crate Rust |
| 04 | [04-LIBX-RECONSTRUCTION.md](./04-LIBX-RECONSTRUCTION.md) | Specifica di tutte le ~114 funzioni e gerarchia oggetti di `LIB.X` da ricostruire in sorgente aperto (`LIB.AML` / Rust) |
| 05 | [05-BUFFER-EDITING-REGEX.md](./05-BUFFER-EDITING-REGEX.md) | Motore testo: buffer, cursori, bookmark, mark, blocchi, undo/redo, folding, encoding/hex, dialetto RegExp completo |
| 06 | [06-TUI-WINDOWS-EVENTS.md](./06-TUI-WINDOWS-EVENTS.md) | Virtual screen, finestre MDI, menu/menubar, syntax highlighting engine, coda eventi e keycode `crossterm` ↔ AML |
| 07 | [07-FEATURES-CHECKLIST.md](./07-FEATURES-CHECKLIST.md) | Matrice di tracciabilità completa di tutte le feature di Aurora/32 (da `FEATURES.DOC` e `USER.DOX`) |

---

## Inventario reale di Aurora/32 v3.3 (fonti in `D:\a`)

- **Motore binario**: `A.EXE` (PE32 x86, Visual C++ 1998, 315 KB, ~582 funzioni decompilate in `a.asm`).
- **Codice sorgente AML esistente**: **148 file `.AML`** per **27.903 righe** (`MAIN.AML`, `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `SYNTAX.AML`, `CONFIG.AML`, `COLOR.AML`, `SYSTEM.AML`, `DEFINE.AML`, `TRAN.AML`, `CFG/`, `MACRO/`, `SYN/`, `STYLE/`, `PALETTE/`).
- **Superficie API da reimplementare**:
  - **26 statement / direttive AML** (incluse `#if`, `#exec`, `include`, `databuf`, `menu`, `menubar`, `keyword`, `library`).
  - **~351 funzioni built-in** (motore nativo).
  - **~114 funzioni di libreria** + **8 oggetti base** (`prf`, `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`) originalmente in `LIB.X` (senza sorgente `.AML`).
  - **8 eventi interni built-in** (`<compiling>`, `<destroy>`, `<display>`, `<loading>`, `<paint>`, `<printing>`, `<saving>`, `<status>`) + **15 hook `on*`** di libreria + eventi tastiera e mouse.
  - **Dipendenze OS nei file `.AML`**: quasi nulle! Solo 2 blocchi `library` in `EXT.AML` (`SetConsoleTitleA` e `ShellExecuteA`, già protetti da `#if getos == "Win32Console"`) e nessun uso reale di `machine`/`peek`/`poke`/`addr`.

---

## Roadmap incrementale (un pezzo alla volta)

Ogni milestone produce software **compilabile, testato e verificabile in isolamento**, costruendo dal basso verso l'alto fino al caricamento completo di `MAIN.AML`.

### Milestone M0 — Fondamenta e Specifiche *(corrente)*
- **Obiettivo**: Specifiche complete in `docs/specs/` e scheletro del workspace Cargo (`aurora-rs`).
- **Criterio di accettazione**: `cargo check --workspace` e `cargo test --workspace` passano su tutti i crate.

### Milestone M1 — Motore RegExp di Aurora (`aurora-regex`)
- **Obiettivo**: Implementare al 100% il dialetto RegExp di Aurora (`^`, `$`, `.`, `[...]`, `[~...]`, `?`, `|`, `*`/`+` lazy, `@`/`#` greedy, `{...}` gruppi/tag, `\0`..`\9`, `\xHH`, opzioni `i`/`r`/`w`/`b`).
- **Perché subito**: Modulo completamente autonomo, critico per `find`, `replace`, `pos`, `parse`, `scanfile` e facile da testare con centinaia di casi unitari.
- **Criterio di accettazione**: Suite test completa su tutti gli esempi di `REGEXP.DOX` + test edge-case (unicode, binary, reverse search, mark bounds).

### Milestone M2 — Motore Buffer, Editing, Mark, Undo e Fold (`aurora-buffer`)
- **Obiettivo**: Gestione multi-buffer (UTF-8 / CP437 / Win1252 / Binary-Hex), cursori con stack (`pushcursor`/`popcursor`), bookmark, marcature (`line`/`column`/`char`/`stream`), operazioni su blocchi (copy/move/delete/overlay/fill/shift/sort/format/justify/entab-detab/case), undo/redo illimitato con `undobegin`/`undoend`/`undocursor`, folding nidificato.
- **Criterio di accettazione**: Test automatici su ogni operazione di editing, round-trip file CRLF/LF/CR/CP437/UTF-8/binario e stress-test su file > 100 MB.

### Milestone M3 — Linguaggio AML: Preprocessore, Lexer, Parser e AST (`aurora-aml`)
- **Obiettivo**: Parsare **senza errori tutti i 148 file `.AML` reali** presenti in `D:\a`!
  - Direttive `#if`/`#elseif`/`#else`/`#end`, `#exec`/`#endexec`, `include`.
  - Statement `object`, `function`, `event`, `key`, `menu`, `menubar`, `databuf`, `keyword`, `constant`, `variable`, `forward`, `library`.
  - Espressioni senza parentesi obbligatorie per chiamate funzione, operatori stringa (`[]`, `::`, `length`), precedenze esatte su 13 livelli.
- **Criterio di accettazione**: Un test di integrazione (`parse_all_aurora_aml`) parsa con successo tutti i 148 file `.AML` di `D:\a`.

### Milestone M4 — Runtime e VM AML (`aurora-aml`)
- **Obiettivo**: Compilatore AST → bytecode interno (o tree-walk/IR ottimizzato) + VM con:
  - Valori dinamici (`Int(i32)` / `Str(Bytes/String)` / `Array` / `Ref`), conversioni implicite identiche ad Aurora.
  - Sistema oggetti con ereditarietà multipla dinamica (`settype`, `setobjtype`, `pass`, `passprev`, `lookup`, `set`, `send`, `sendobject`, `call`, `queue`).
  - Valutazione dinamica (`eval`), caricamento moduli (`loadobject`, `runmacro`, `compilemacro`), gestione errori (`geterror`, `seterror`).
  - Tutte le built-in non-UI (stringhe, array, oggetti, eventi, file I/O, sistema, timer, buffer, cursori, mark, blocchi, undo, fold, find/replace).
- **Criterio di accettazione**: Esecuzione reale in headless di macro AML pure (es. `MACRO/SIEVE.AML`, `MACRO/SORTSTR.AML`, `MACRO/COUNTWRD.AML`, `MACRO/DELDUP.AML`, `MACRO/COMPRESS.AML`) con risultati identici ad Aurora/32.

### Milestone M5 — Motore Syntax Highlighting (`aurora-syntax`)
- **Obiettivo**: Supportare lo statement `keyword` e la built-in `syntax` (commenti single/multi-line, stringhe, escape, numeri, operatori, simboli, case sensitivity, colori per categoria).
- **Criterio di accettazione**: Caricamento ed esecuzione di tutti i 26 file in `D:\a\SYN\*.AML` (C, C#, Java, HTML, ASM, AML, SQL, Pascal, ecc.) con verifica degli span di colore prodotti.

### Milestone M6 — Virtual Screen, Finestre MDI e Event Loop TUI (`aurora-tui`)
- **Obiettivo**: Backend terminale multipiattaforma (`crossterm`) con:
  - Schermo virtuale pannabile (più grande del terminale fisico), double-buffering con diff cella-per-cella.
  - Finestre MDI sovrapponibili (z-order, parent/child, bordi configurabili, ombre, titoli, controlli barra titolo, scrollbar, client area buffer/video, `hilite`).
  - Traduzione completa eventi `crossterm` (tastiera, modificatori, mouse click/drag/double/triple/chord, resize) nei keycode/eventi AML.
  - Clipboard cross-platform e timer (`settimer`, `setrepeat`, `setalarm`).
- **Criterio di accettazione**: Demo interattiva TUI con finestre multi-buffer spostabili/ridimensionabili col mouse e da tastiera, syntax highlighting e scrolling fluido.

### Milestone M7 — Ricostruzione di `LIB.X` (`aurora-lib` / `lib.aml`)
- **Obiettivo**: Implementare tutte le ~114 funzioni di libreria e gli oggetti base (`prf`, `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`):
  - Gestione finestre (`maximize`, `minimize`, `restore`, `tile`, `cascade`, `splitwin`, `winlist`, `sizewin`, `toolbar`).
  - Menu e menubar (`gotomenu`, `gotobar`, `popup`, `submenu`).
  - Prompt e dialog box (`askbox`, `askbox1`, `askline`, `msgbox`, `okbox`, `yncbox`, `dialog`, `field`, `button`, `groupbox`, `listbox`, `getdialog`, `showdialog`, history).
  - Editing primario (`open`, `openbuf`, `opennew`, `save`, `close`, `filelist`, `search`, `gotomatch`, `gotoerror`).
  - File Manager (`fmark`, `fcommand`, `fsort`, `fup`, `fupdate`, `fgetfile`), Desktop/History (`savedesk`, `opendesk`, `savehistory`, `openhistory`), Key Macros (`record`, `playkey`, `savekey`, `openkey`).
- **Criterio di accettazione**: `aurora-rs` avvia e rende interattivamente il proprio `MAIN.AML` completo (menu, barra strumenti, editor multi-finestra, prompt, dialoghi, file manager).

### Milestone M8 — Compatibilità completa con i file `.AML` esistenti e personalizzazioni
- **Obiettivo**: Far girare direttamente l'intera suite `D:\a`: `MAIN.AML`, `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `CONFIG.AML`, `COLOR.AML`, `SYNTAX.AML`, `TRAN.AML`, tutti i `CFG/*.AML`, tutti i `MACRO/*.AML`, `STYLE/*.AML`, `PALETTE/*.AML`.
- **Criterio di accettazione**: Test end-to-end su apertura file, ricerca/sostituzione multi-file (`SCAN`/`SCAN3`), folding, hex mode, file manager, macro `TRAN.AML`, salvataggio/ripristino desktop e `default.prj`.

### Milestone M9 — Rifinitura, Performance, Packaging e Modernizzazioni opzionali
- **Obiettivo**: Profilazione velocità (rendering, caricamento file enormi, ricerca), packaging binario unico per Windows / Linux / macOS, CLI compatibile (`-x`, `-c`, apertura file + riga), supporto opzionale temi TrueColor e LSP/modernizzazioni future senza rompere la compatibilità AML.
