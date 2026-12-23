# 05 — Motore Buffer, Editing, Folding, Encoding e RegExp (`aurora-buffer`, `aurora-regex`)

Fonti: `DOC/REGEXP.DOX`, `DOC/USER.DOX`, `DOC/LANGUAGE.DOX`, `FEATURES.DOC`.

---

## 1. Modello del Buffer (`aurora-buffer`)

### 1.1 Strutture dati principali
- **Multi-buffer**: registro globale `BufferManager` indicizzato da `BufId` (1-based come in Aurora) con supporto a `currbuf`, `gotobuf`, `findbuf`, `getprevbuf`, lista ordinata dei buffer.
- **Righe (`Line`)**:
  - Indicizzazione **1-based** (`row = 1..=getlines()`), colonne **1-based** (`col = 1..`).
  - Contenuto: `LineData::Utf8(String)` per buffer testuali o `LineData::Raw(Vec<u8>)` per buffer binari/hex o file con byte non-UTF-8.
  - Flag per riga (`lineflag`): riga modificata (`'m'`), marcatori di fold (open/closed/nested level), stato sintassi multi-linea cached per rendering O(1).
- **Flag di buffer (`bufferflag`)**:
  - `changed` (modificato), `readonly`, `binary`, `hex`, `fold_enabled`, `line_ending` (`CRLF`, `LF`, `CR`, o delimitatore custom 1–2 byte!).
  - `tab_width` (`getbuftabs`/`setbuftabs`) e modalità tab: **fixed**, **variable**, **smart** + real tabs (`\t`) con conversione bidirezionale `actualcol` ↔ `apparentcol`.
  - `binary_len` (`getbinarylen`) per buffer binari (`createbbuf` / `loadbuf` in modo binario).
- **Encoding**:
  - Ogni buffer memorizza `TextEncoding` (`Utf8`, `Utf8Bom`, `Cp437`, `Cp850`, `Windows1252`, `Iso8859_1`, `Utf16Le`, `Utf16Be`, `Binary`).
  - Al salvataggio (`savebuf`), preserva encoding e terminatori di riga originali salvo diversa impostazione.

### 1.2 Cursori (`Cursor`)
- Un buffer può avere **più cursori** (es. più finestre/split sullo stesso file!).
- Stato per cursore: `row`, `col`, `insert_mode`, `color`, `last_row`/`last_col` (`lastpos`), **cursor stack** (`pushcursor`/`popcursor`), finestra associata (`getcurswin`).
- **Virtual space**: in Aurora il cursore può posizionarsi oltre fine riga (`col > getlinelen`); inserendo testo, il gap viene riempito con spazi.

### 1.3 Bookmark
- Identificati da ID/nome, associati a `(BufId, row, col)` con aggiornamento automatico delle righe su inserimento/cancellazione linee.

### 1.4 Marcature (`Mark`) e Operazioni su Blocchi
Quattro tipi distinti di marcatura (tutti devono essere supportati fedelmente):
1. **`line`** (`markline`): insieme contiguo di righe intere (`top..=bot`).
2. **`column`** (`markcolumn`): rettangolo `(top..=bot, left..=right)` — fondamentale in Aurora!
3. **`char`** (`markchar`): intervallo continuo tra due posizioni `(top, left)..=(bot, right)`.
4. **`stream`** (`markstream`): simile a `char` con estensione in stile CUA/stream.

Supporto a **marcature multiple** (`usemark`, `currmark`, `copymark`) e a tutte le operazioni built-in:
- `copyblock`, `copyblockover`, `moveblock`, `deleteblock`, `fillblock`
- `shiftblock` (indent/unindent, con espansione tab reali su line mark come da `WHATSNEW.DOC`)
- `caseblock` (upper/lower/flip/capitalize)
- `sortblock` (ordinamento alfabetico/numerico, asc/desc, case-sensitive/insensitive, per colonna su column mark)
- `formatblock` (wordwrap/reformat paragrafo entro margini)
- `justblock` (left, right, center)
- `tabblock` (entab / detab)
- `saveblock`, `printblock`, `foldblock`.

### 1.5 Undo / Redo illimitato
- Stack per buffer (`undosize` per configurazione/abilitazione).
- Operazioni atomiche reversibili: insert/delete/replace chars, insert/delete/split/join lines, cambio flag fold.
- **Grouping programmabile**: `undobegin` / `undoend` (nidificabili) + `undocursor` per ripristinare la posizione del cursore su `undo`/`redo`.

### 1.6 Folding e Outlining
- Supporto completo a **fold nidificati** (aperti e chiusi):
  - `createfold`, `destroyfold`, `openfold`, `closefold`, `foldblock`, `fold?`, `getfold`, `foldoptions`.
  - Mappatura righe reali ↔ righe visibili (`actualrow` ↔ `apparentrow`) che salta le righe interne ai fold chiusi.
  - Ricerca attraverso o saltando i fold chiusi.
  - Esportazione/salvataggio con o senza marcatori di fold.

### 1.7 Modalità Hex e Binaria
- Caricamento file a record di lunghezza fissa (`binarylen`, es. 16 o 64 byte per riga).
- Vista e modifica esadecimale (offset + byte hex + colonna ASCII/CP437), editabile sia lato hex che lato caratteri, con salvataggio byte-esatto senza alterare terminatori di riga.

---

## 2. Specifica del Dialetto RegExp di Aurora (`aurora-regex`)

Fonte: `DOC/REGEXP.DOX`. **Attenzione**: la sintassi RegExp di Aurora **NON è PCRE/Rust `regex` standard** — ha differenze critiche che richiedono un compilatore/motore dedicato (o traduttore + NFA/backtracking Engine dedicato con supporto a lazy/greedy, reverse search e limiti di blocco)!

### 2.1 Tabella completa degli operatori

| Operatore | Semantica esatta in Aurora | Differenza da PCRE standard |
|---|---|---|
| `^` | Inizio riga (o colonna sinistra del mark con opzione `'b'`) | Rispetta colonna mark `'b'` |
| `$` | Fine riga (o colonna destra del mark con opzione `'b'`) | Rispetta colonna mark `'b'` |
| `.` | Qualsiasi carattere singolo | Uguale |
| `[abc]`, `[a-z]` | Classe caratteri (**sempre case-sensitive** anche con opzione `'i'`!) | Case-sensitive anche con `'i'` |
| `[~abc]` | Complemento della classe (`~` solo come primo char dopo `[`) | Usa `~` invece di `^`! |
| `?` | 0 o 1 occorrenza del pattern precedente | Uguale |
| `\|` | Alternanza (`a\|b`), precedenza **locale ai singoli atomi/gruppi**: `thes\|me` matcha `these` o `theme`! | Precedenza più alta di PCRE! |
| `*` | 0 o più occorrenze — **chiusura MINIMA (lazy / non-greedy)** | In PCRE `*` è greedy! |
| `+` | 1 o più occorrenze — **chiusura MINIMA (lazy / non-greedy)** | In PCRE `+` è greedy! |
| `@` | 0 o più occorrenze — **chiusura MASSIMA (greedy)** | Unico di Aurora (`.*` PCRE) |
| `#` | 1 o più occorrenze — **chiusura MASSIMA (greedy)** | Unico di Aurora (`.+` PCRE) |
| `{ ... }` | Raggruppamento e **capture tag** (`\1`..`\9`, ordinati per `{` più a sinistra) | Usa `{}` invece di `()`! |
| `\` | Escape letterale (`\a`, `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, `\xHH`, `\\`, `\.`, ecc.) | — |

### 2.2 Pattern di sostituzione (`replace`, `sub`)
- `\0`: l'intero testo matchato.
- `\1` .. `\9`: il contenuto del gruppo `{...}` corrispondente (1-based).
- `\\`: backslash letterale.

### 2.3 Opzioni di ricerca (`find`, `replace`, `pos`, `parse`, `scanfile`)
- `i`: ignore case (tranne dentro `[...]`).
- `r`: reverse (ricerca all'indietro).
- `w`: whole word (delimitatori parola configurabili).
- `x`: abilita Regular Expression Aurora.
- `b`: limita la ricerca al mark attivo (ancorando `^`/`$` alle colonne del mark).
- `g`: global (dall'inizio/fine del buffer).
- `f`: includi o salta i fold chiusi.
- `a`: replace all.
- `*`: wildcard / opzioni ausiliarie documentate in `FUNCTION.DOX`.

### 2.4 Design consigliato per `aurora-regex`
Implementare un **motore NFA / VM a backtracking pulito e dedicato** (stile PikeVM/backtracking controllato con protezione anti-ReDoS) che:
- Parsa direttamente la sintassi Aurora (gestendo la precedenza esatta di `|` su atomi come `thes|me` → `the(s|m)e`!).
- Supporta nativamente `*`/`+` lazy e `@`/`#` greedy, capture `{}` `\0..\9`, `[~...]`, `\xHH`.
- Supporta ricerca forward e reverse su `&str` e `&[u8]` (per buffer binari) con limiti di colonna arbitrari (`start_col..=end_col`).
