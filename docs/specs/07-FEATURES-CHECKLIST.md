# 07 — Checklist Completa delle Funzionalità di Aurora/32

Matrice di tracciabilità di tutte le caratteristiche di Aurora/32 v3.3 (fonti: `FEATURES.DOC`, `WHATSNEW.DOC`, `USER.DOX`) per seguire l'avanzamento pezzo per pezzo.

Legenda: `[ ]` Da fare · `[~]` In corso (core implementato, rifinitura/integrazione da estendere) · `[x]` Completato e testato

---

## 1. Motore Core & Architettura
- [x] Specifiche complete e struttura workspace Cargo (`M0`)
- [x] Caricamento/salvataggio file UTF-8, UTF-8 BOM + fallback CP437, Windows-1252, ISO-8859-1 (`M2`)
- [x] Linee di lunghezza illimitata (`M2`)
- [x] Supporto delimitatori riga arbitrari 1–2 byte (`CRLF`, `LF`, `CR`, `Custom1`/`Custom2`) (`M2`)
- [x] Modalità binaria (`binarylen`) e rendering esadecimale (Hex mode) (`M2`, `M6`)
- [~] CLI compatibile (`file`, `-x`, `--eval`, `--bootpath`, `--preview`) — da aggiungere loop interattivo raw-mode e `-c` (`M8`)

## 2. Linguaggio Macro AML & Runtime
- [x] Preprocessore/direttive `#if`/`#elseif`/`#else`/`#end`, `#exec`/`#endexec`, `include` (`M3`, `M4`)
- [x] Lexer e Parser completi per tutti i 26 statement e i 13 livelli di precedenza (`M3`)
- [x] Parsing senza errori di tutti i **147/147 file `.AML` compilabili reali** in `D:\a` (27.903 righe!) (`M3`)
- [x] VM esecuzione con tipi dinamici, array 1-based, `ref`, `arg`, `format :`, slicing `[]` (`M4`)
- [x] Sistema oggetti con ereditarietà multipla dinamica (`object`, `settype`, `setobjtype`, `pass`) (`M4`)
- [x] Valutazione dinamica `eval`, caricamento `loadobject`/`runmacro` (`M4`)
- [x] Statement `databuf`, `menu`, `menubar`, `keyword`, `library` (con shim cross-platform) (`M4`, `M5`)
- [~] Built-in del motore (`aurora-aml`): core ~120 built-in implementate e testate (inclusa esecuzione reale `SIEVE.AML` e `SYN/XC.AML`); rimanenti built-in UI/file/stampa da completare progressivamente (`M4`, `M6`)
- [~] Ricostruzione di `LIB.X` (`aurora-lib/aml/lib.aml`): gerarchia 8 oggetti + ~35 funzioni core implementate; da completare dialog box interattivi, menu a tendina interattivi e file manager completo (`M7`)

## 3. Editing, Cursori, Blocchi, Undo & Folding
- [x] Editing multi-file, multi-buffer, multi-cursore con virtual space e stack cursore (`M2`)
- [x] Modalità insert / overstrike (`M2`)
- [x] Margini, centratura/giustificazione (`justblock`) (`M2`)
- [x] Tab e conversione `actualcol`/`apparentcol`, `entab`/`detab` (`M2`)
- [x] Marcature `line`, `column`, `char`, `stream` + marcature multiple (`M2`)
- [x] Operazioni blocco: `copyblock`, `copyblockover`, `deleteblock`, `fillblock`, `shiftblock`, `caseblock`, `sortblock`, `justblock`, `tabblock` (`M2`)
- [x] Undo/Redo multi-livello illimitato con grouping (`undobegin`/`undoend`/`undocursor`) (`M2`)
- [x] Folding e outlining: fold aperti/chiusi, nidificati, `actualrow`/`apparentrow` (`M2`)
- [x] Bookmark (`setbook`, `getbook`, `destroybook`) (`M2`)
- [ ] Clipboards multipli interni + integrazione clipboard di sistema (`arboard`/OSC 52) (`M6`, `M8`)

## 4. Ricerca, Sostituzione & RegExp
- [x] Dialetto RegExp completo di Aurora (`^`, `$`, `.`, `[]`, `[~]`, `?`, `|` precedenza locale, `*`/`+` lazy, `@`/`#` greedy, `{}` tags, `\0..\9`, `\xHH`) (`M1`)
- [x] `find` e `replace` integrati su buffer con opzioni `i`, `r`, `w`, `x`, `b`, `a` e limiti mark (`M2`)
- [ ] Ricerca incrementale (`isearch`), trova occorrenze (`findo`), matching parentesi (`gotomatch`), salto errori (`gotoerror`) (`M7`, `M8`)
- [ ] Ricerca e sostituzione multi-file (`SCAN`, `SCAN2`, `SCAN3`, `GLOBREPL`, `WHERE`) (`M8`)

## 5. Syntax Highlighting
- [x] Motore `syntax` + `keyword` con commenti single/multi-line, stringhe, escape, numeri, operatori e stato persistente fra righe (`M5`)
- [x] Caricamento ed esecuzione di `SYN/XC.AML` (e parsing di tutti i 26 `SYN/*.AML`) (`M5`)
- [x] Supporto `hiliteword` (colore custom per singola parola), riga cursore e righe modificate (`M5`, `M6`)

## 6. Interfaccia Utente TUI, Finestre, Menu & Mouse
- [x] Schermo virtuale double-buffered pannabile con diff renderer (`VirtualScreen`) (`M6`)
- [x] Finestre MDI sovrapponibili con z-order, bordi Unicode da CP437, ombre, titoli, controlli, scrollbar, `tile`, hit-testing `getregion`, buffer + hex + video windows (`M6`)
- [x] Backend terminale ANSI/VT100 + `HeadlessBackend` per test snapshot (`M6`)
- [ ] Loop input raw-mode multipiattaforma (`crossterm`: tastiera completa + mouse click/drag/double/triple) (`M6` interattivo)
- [ ] Menu bar, menu a tendina interattivi, prompt (4 stili), dialog box programmabili (`M7`)

## 7. File Manager, Macro, Progetti & Utility
- [~] File Manager (oggetto `fmgr` + stub base in `lib.aml`; da completare directory listing e operazioni batch) (`M7`, `M8`)
- [ ] Salvataggio/ripristino desktop, history e progetti (`default.prj`) (`M7`, `M8`)
- [ ] Key macros (`record`/`playkey`/`savekey`/`openkey`) (`M7`, `M8`)
- [ ] Traduzioni as-you-type (`TRAN.AML`) e template (`TEMPLATE.AML`) (`M8`)
- [ ] OS shell interattiva (`system`, `run`, `runcap`, `shell`) e stampa (`M8`)
