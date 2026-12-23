# 06 — Motore TUI, Finestre MDI, Syntax Highlighting ed Eventi (`aurora-tui`, `aurora-syntax`)

Fonti: `DOC/LANGUAGE.DOX` (Windows, Video, Syntax Highlighting, Keyboard, Mouse, Menus, Appendici C–E), `DOC/USER.DOX`, `FEATURES.DOC`.

---

## 1. Schermo Virtuale e Renderer TUI (`aurora-tui`)

### 1.1 Architettura a celle (Cell Buffer)
Aurora/32 nasce come editor text-mode con finestre sovrapponibili ultra-veloci. In `aurora-tui` replichiamo esattamente questo modello:

```rust
pub struct Cell {
    pub ch: char,           // Carattere Unicode (CP437 box-drawing tradotti automaticamente)
    pub fg: Color,          // 16 colori classici (palette Aurora) + supporto 256/RGB opzionale
    pub bg: Color,
}
```

- **Virtual Screen**: dimensione configurabile anche **più grande del terminale fisico**, con panning (`pan`, `panto`, `getvidtop`/`bot`/`left`/`right`).
- **Double Buffering + Diff Renderer**: `display` compone tutte le finestre visibili in z-order (dal fondo verso la cima) sul back-buffer virtuale, calcola il diff rispetto al front-buffer e invia al terminale (`crossterm`) **solo le celle cambiate** in un unico `flush` bufferizzato.
- **`setdisplay`**: abilita/disabilita l'aggiornamento schermo per operazioni batch senza flicker.
- **Palette colori**: mantiene la palette a 16 colori VGA/CGA di Aurora (`setpalette`, `getpalette`, attributo byte `(bg << 4) | fg`), mappata sui colori ANSI/RGB del terminale.
- **Trait `TerminalBackend`**:
  - `CrosstermBackend`: implementazione reale per Windows Terminal, conhost, Linux (xterm, kitty, alacritty, tmux, SSH), macOS Terminal/iTerm2.
  - `HeadlessBackend`: implementazione in memoria per test automatici e snapshot TUI senza TTY.

---

## 2. Sistema Finestre MDI

Ogni finestra (`WinId`) possiede:
- **Geometria**: rettangolo virtuale `(x1, y1, x2, y2)`, stato hidden/visible, z-order (`getcurrwin`, `getbotwin`, `getnextwin`, `getprevwin`, `setnextwin`, `setprevwin`), relazione `parent`/`child` (per dialoghi e controlli!).
- **Cornice (`setframe`, `setborder`, `setshadow`, `setshadow2`)**:
  - Bordi configurabili (singolo, doppio, misto, nessuno, caratteri custom — con traduzione automatica CP437 → Unicode `┌─┐│└┘╔═╗║╚╝`).
  - Titoli (multipli: alto/basso, sinistra/centro/destra — `settitle`, `gettitle`, `say`).
  - Controlli sulla barra titolo (`setwinctrl`, `getwinctrl`, es. chiusura, minimize, maximize).
  - Scrollbar verticale e orizzontale con calcolo posizione thumb (`getwinscr`).
  - Ombreggiatura 1x o 1/2 carattere (`setshadow`, `setshadow2`).
  - Menu bar opzionale integrata nella cornice (`menubar`, `hilitebar`).
- **Client Area — Due modalità**:
  1. **Buffer Window** (`setwincurs`): collegata a un `(CursId, BufId)` con viewport `(view_top, view_left)`, scrolling (`scrollrow`, `scrollcol`, `rollrow`, `rollcol`, `adjustrow`, `adjustcol`, `pageup`, `pagedown`), evidenziazione riga cursore, righe modificate, mark, fold chiusi, `eotstring`, syntax highlighting (`setsyntax`) ed evidenziazione temporanea (`hilite`).
  2. **Video Window**: griglia libera di celle per dialoghi, menu, listbox, status bar, ASCII chart (`gotoxy`, `writestr`, `writeline`, `fillrect`, `getattr`, `getstr`, `getx`, `gety`, `gotoscreen`).
- **Event Object**: ogni finestra è associata a un oggetto AML (`setwinobj`, `getwinobj`) che riceve gli eventi quando la finestra ha il focus o viene cliccata.
- **Hit-testing (`getregion`)**: dato `(vx, vy)`, determina su quale finestra e quale regione (client, titolo, bordo N/S/E/W/angoli, controlli, scrollbar, menubar) si trova il puntatore del mouse.

---

## 3. Motore Syntax Highlighting (`aurora-syntax`)

Replica fedelmente il modello `syntax` + `keyword` di Aurora/32 (compatibile con tutti i 26 file in `D:\a\SYN\*.AML`):

- **Template `syntax`** (associato a un oggetto AML, es. `xc`, `xaml`, `xjav`, `xhtm`, `xcs`):
  - Opzioni (case-insensitive, numeri, hex, ecc.).
  - Set di caratteri identificatore e simboli/operatori.
  - Delimitatori commenti **single-line** (es. `//`, `;`, `--`, `#`, `REM`) e **multi-line** (fino a coppie start/end come `/* */`, `<!-- -->`, `{ }`, `(* *)`).
  - Delimitatori **stringhe e caratteri** (`"`, `'`, escape `\`).
  - Colori distinti per: testo normale, keyword (gruppi multipli!), simboli, numeri, stringhe, commenti single-line, commenti multi-line, parole dinamiche (`hiliteword`).
- **Tabella `keyword`**: lookup O(1) via hash map case-sensitive o case-insensitive a seconda delle opzioni del template.
- **Stato multi-linea incrementale**: ogni riga del buffer memorizza lo stato di uscita del lexer (es. `Normal`, `InBlockComment(id)`, `InString(delim)`), invalidato automaticamente quando una riga viene modificata.

---

## 4. Coda Eventi, Tastiera e Mouse

### 4.1 Event Loop ricorsivo (`process` / `dispatch` / `endprocess`)
Caratteristica architetturale fondamentale di Aurora:
- `process` avvia un ciclo che invoca `dispatch` finché non viene chiamato `endprocess`.
- Può essere chiamato **ricorsivamente** (es. l'editor principale chiama `process`; l'apertura di un menu o di un dialog modale cambia `seteventobj` e chiama un secondo `process` annidato; alla chiusura chiama `endprocess` tornando al chiamante!).
- La coda eventi (`queue`, `queueobject`, `queuekey`, `purgequeue`, `sizequeue`, `event?`) accoglie:
  - Eventi tastiera (`KeyCode`)
  - Eventi mouse (`<lbutton>`, `<lbuttonup>`, `<rbutton>`, `<rbuttonup>`, `<cbutton>`, `<cbuttonup>`, `<move>`, `<ldouble>`, `<rdouble>`, `<cdouble>`, `<ltriple>`, `<rtriple>`, `<ctriple>`, `<chord>`)
  - Eventi timer (`settimer`, `setrepeat`, `setalarm`)
  - Eventi utente / interni (`<paint>`, `<status>`, `<display>`, `<destroy>`, `<loading>`, `<saving>`, `<compiling>`, `<printing>`, eventi custom).

### 4.2 Mapping Tastiera `crossterm` ↔ AML (Appendix C)
- Ogni combinazione `KeyCode + KeyModifiers` viene normalizzata in un codice univoco AML mappabile bidirezionalmente con `geteventcode` / `geteventname`:
  - Caratteri stampabili + modificatori (`<alt a>`, `<ctrl a>`, `<ctrl shift ...>`).
  - Tasti funzione `<f1>`..`<f24>` con `alt`/`ctrl`/`shift`.
  - Navigazione e speciali: `<enter>`, `<esc>`, `<tab>`, `<backspace>`, `<ins>`, `<del>`, `<home>`, `<end>`, `<pgup>`, `<pgdn>`, `<up>`, `<down>`, `<left>`, `<right>`, `<center>`.
  - Keypad (`<grey*>`, `<grey+>`, `<grey->`, `<grey/>`, `<greyenter>`).
- Supporto *Kitty keyboard protocol* (ove disponibile sul terminale) per distinguere combinazioni avanzate come `<shift enter>`, `<ctrl '>`, `<ctrl />`, `<ctrl tab>` anche su Linux/macOS!
- **Mouse**: rilevamento click multipli (double/triple click via finestra temporale configurabile) e `<chord>` (pressione simultanea tasto sinistro+destro).
