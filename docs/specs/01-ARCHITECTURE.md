# 01 — Architettura di Aurora-RS

## 1. Principi progettuali

1. **Fedeltà architetturale ad Aurora/32**: il core Rust espone lo stesso modello concettuale di `A.EXE` (buffer, cursori, mark, bookmark, fold, finestre, oggetti AML, coda eventi) così da eseguire direttamente il vasto patrimonio `.AML` esistente.
2. **Modularità stretta (Cargo workspace)**: ogni sottosistema è un crate indipendente, testabile senza terminale (headless) e con confini chiari.
3. **Multipiattaforma nativa (Windows, Linux, macOS)**:
   - Nessuna chiamata Win32 diretta nel core.
   - Percorsi gestiti con `std::path`, con layer di normalizzazione compatibile con AML (es. separatore `/` o `\` tollerato nei path AML, `getpath`/`getname`/`getext`/`qualify` coerenti).
   - Terminale astratto tramite `crossterm` dietro un trait `TerminalBackend` (che permette anche un `MockBackend` per test automatici della TUI!).
4. **Modernizzazione controllata**:
   - **Testo interno UTF-8**, con layer trasparente di decodifica/ricodifica per **CP437**, **CP850**, **Windows-1252**, **ISO-8859-1**, **UTF-16**, e **modalità binaria/hex** byte-esatta (senza corruzione di byte arbitrari).
   - **Rimozione dei limiti del 1998**: niente limite a 32.000 colonne, niente swap file DOS (`aurora@1.swp`, lasciati come no-op compatibili per `swapfiles`/`memoptions`), niente limite stringa 64 KB o array 8.000 elementi (mantenendo comunque compatibilità semantica con i tipi a 32 bit di AML).
   - **Gestione memoria moderna**: i file normali vivono in RAM con strutture efficienti (es. `Vec<Line>` o rope/piece-table); per file molto grandi (> soglia configurabile) supporto opzionale a memory-mapping / caricamento lazy.

---

## 2. Struttura del Workspace Cargo (`D:\a\aurora-rs\`)

```text
aurora-rs/
├── Cargo.toml                  # Workspace Cargo
├── docs/
│   └── specs/                  # Specifiche complete (00..07)
└── crates/
    ├── aurora-core/            # Tipi condivisi: IDs (BufId, WinId, CursId, MarkId, ObjId),
    │                           # Error, Color/Attr, Encoding, LineEnding, Config base
    ├── aurora-regex/           # Motore RegExp dialetto Aurora (REGEXP.DOX)
    ├── aurora-buffer/          # Multi-buffer, linee, cursori, bookmark, mark, blocchi,
    │                           # undo/redo, folding, file I/O, encoding & hex mode
    ├── aurora-syntax/          # Motore syntax highlighting (syntax/keyword)
    ├── aurora-aml/             # Preprocessore, Lexer, Parser, AST, Compilatore IR/Bytecode,
    │                           # VM, sistema Oggetti/Ereditarietà, Coda Eventi, Bridge Built-in
    ├── aurora-tui/             # Virtual Screen, Finestre MDI, Bordi, Scrollbar, Menu,
    │                           # Renderer diff, Backend crossterm, Input tastiera/mouse
    ├── aurora-lib/             # Ricostruzione aperta di LIB.X (in AML puro + hook Rust)
    └── aurora-cli/             # Binario principale `aurora` (CLI, bootpath, integrazione runtime)
```

### Grafo delle dipendenze tra crate

```mermaid
flowchart TD
    CLI[aurora-cli] --> AML[aurora-aml]
    CLI --> TUI[aurora-tui]
    CLI --> LIB[aurora-lib]
    LIB --> AML
    AML --> CORE[aurora-core]
    AML --> BUF[aurora-buffer]
    AML --> RE[aurora-regex]
    AML --> SYN[aurora-syntax]
    AML --> TUI
    TUI --> CORE
    TUI --> BUF
    TUI --> SYN
    BUF --> CORE
    BUF --> RE
    SYN --> CORE
    RE --> CORE
```

> Nota: per evitare dipendenze circolari e mantenere `aurora-aml` testabile in headless, `aurora-aml` comunicherà con Buffer, TUI, FS e OS tramite trait (`HostEnvironment` / `EditorHost`), implementati concretamente dall'orchestratore in `aurora-cli` (o da mock nei test unitari).

---

## 3. Modello di esecuzione (Runtime)

In Aurora/32 originale:
1. `A.EXE` inizializza console e memoria.
2. Carica il file bytecode `ac.x` (o quello indicato da `-x`).
3. Esegue il top-level (che crea gli oggetti `prf`, `a`, `mon`, `win`, `edit`, `fmgr`, registra menu, tasti, mouse, sintassi).
4. Entra nel loop eventi (`dispatch` / `process`).

In **Aurora-RS**:
- **Modalità primaria (AML diretto + cache bytecode opzionale)**:
  - All'avvio cerca `main.aml` nel `bootpath` (o il file passato con `-x`), lo preprocessa/parsa/compila in memoria (in pochi millisecondi in Rust!) e lo esegue nella VM.
  - `compilemacro` può salvare un bytecode proprio di Aurora-RS (es. `.ax` o `.x` con header proprio) per avvii istantanei e segnalazione puntuale degli errori di compilazione (`geterror`), esattamente come `<shift f10>` / *Recompile the Editor*.
- **`include amlfile "lib"`**:
  - In `MAIN.AML` la riga `include amlfile "lib"` caricava `LIB.X` (compilato chiuso).
  - In Aurora-RS, quando `include` risolve `"lib"`, carica la nostra implementazione open-source (`lib.aml` embedded nel binario o su disco in `aurora-lib`), che definisce gli stessi oggetti (`a`, `mon`, `win`, `prompt`, `edit_fmgr`, `popup`, `fmgr`, `edit`) e tutte le ~114 funzioni di libreria!

---

## 4. Strategia Encoding e Caratteri (UTF-8 + Legacy)

| Aspetto | Comportamento in Aurora-RS |
|---|---|
| **Rappresentazione interna righe** | `LineContent`: `Utf8(String)` per file testuali, `Raw(Vec<u8>)` per modalità binaria/hex o file con byte non-UTF-8 preservati lossless. |
| **Auto-detection al caricamento** | 1) Se richiesto modo binario (`createbbuf` / opzione `'b'`), carica come `Raw` a lunghezza fissa (`binarylen`). 2) Altrimenti prova UTF-8 (con o senza BOM). 3) Se non valido UTF-8, fallback a encoding configurato (default **CP437** / **Windows-1252**). |
| **File `.AML` / `.DOX` legacy** | I file storici di Aurora (`CONFIG.AML`, `TRAN.AML`, `DOC/*.DOX`) contengono caratteri OEM CP437 (box-drawing `─`, `═`, accenti OEM `Š`/`—`/`•` in `TRAN.AML`, marker `0xFF` nei `.DOX`). Il loader AML supporta sia UTF-8 che CP437 in modo trasparente. |
| **Box-drawing TUI** | I caratteri CP437 dei bordi (`0xB3`..`0xDF`, ombre `0xB0`..`0xB2`) vengono mappati automaticamente ai corrispondenti glifi Unicode (`│`, `─`, `┌`, `┐`, `└`, `┘`, `╔`, `═`, `░`, `▒`, ecc.) in fase di rendering TUI, garantendo grafica perfetta su qualunque terminale moderno! |
| **Colonne e coordinate AML** | In AML righe e colonne sono **1-based** (`1..=N`). Le funzioni `actualcol`/`apparentcol` gestiscono l'espansione dei tab e la larghezza display Unicode (`unicode-width`). |

---

## 5. Compatibilità Cross-Platform (`library` e OS)

Dall'analisi dei 148 file `.AML` esistenti:
- Non esistono chiamate a `machine`, `peek`, `poke` o `addr`.
- Le uniche dichiarazioni `library` in `EXT.AML` sono:
  - `kernel32.dll :: SetConsoleTitleA` → shimmata via `crossterm::terminal::SetTitle` (funziona su Windows, Linux, macOS).
  - `shell32.dll :: ShellExecuteA` → shimmata via apertura file/URL di sistema (`cmd /c start`, `xdg-open`, `open`).
- `getos` restituirà una stringa coerente (configurabile o `"Linux"` / `"macOS"` / `"Win32Console"`), mentre lo statement `library` sarà pienamente supportato a livello di sintassi con un registro di shim portabili per le API comuni e caricamento FFI opzionale (`libloading`) quando richiesto.

---

## 6. Dipendenze Rust previste (minimali e solide)

| Crate esterno | Utilizzo |
|---|---|
| `crossterm` | Terminale multipiattaforma (raw mode, alternate screen, colori, tastiera, mouse, resize, titolo) |
| `unicode-width` | Larghezza visuale corretta dei caratteri Unicode nelle celle TUI |
| `encoding_rs` + tabella CP437 | Conversione UTF-8 ↔ Windows-1252 / ISO-8859 / UTF-16 / CP437 |
| `arboard` *(opzionale, feature flag)* | Clipboard di sistema su Windows, Linux (X11/Wayland), macOS |
| `chrono` (o `time`) | Date/ore locali, formattazione internazionale, timer/allarmi |
| `thiserror` | Definizione pulita degli errori interni |

Il core (`aurora-core`, `aurora-regex`, `aurora-buffer`, `aurora-syntax`, `aurora-aml`) avrà **pochissime o zero dipendenze esterne**, garantendo tempi di compilazione rapidissimi e massima portabilità.
