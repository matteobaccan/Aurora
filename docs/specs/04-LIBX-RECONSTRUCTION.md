# 04 — Specifica di Ricostruzione di `LIB.X` (`aurora-lib`)

## 1. Perché `LIB.X` è critico

Nella distribuzione originale di Aurora/32, [MAIN.AML](file:///D:/a/MAIN.AML) esegue:
```aml
include amlfile "lib"
```
che carica il file compilato `LIB.X` (31.574 byte), **l'unico modulo AML distribuito senza il corrispondente sorgente `LIB.AML`**.

Fortunatamente:
1. **Tutte le ~114 funzioni di libreria e i 15 hook `on*`** sono documentati in dettaglio in `DOC/FUNCTION.DOX` e `DOC/LANGUAGE.DOX`.
2. **La gerarchia completa degli oggetti di `LIB.X`** è documentata in `DOC/LANGUAGE.DOX` (Appendix B).
3. I file `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`, `CFG/*.AML` e `MACRO/*.AML` mostrano esattamente come chiamano ed estendono ogni oggetto e funzione di `LIB.X`.
4. Possiamo scrivere la nostra `lib.aml` open-source (in `crates/aurora-lib/aml/lib.aml`, incorporata nel binario tramite `include_str!` e sovrascrivibile su disco), mantenendo l'architettura identica ad Aurora/32!

---

## 2. Gerarchia degli Oggetti di Libreria (Appendix B)

```text
prf
 └── a                     // oggetto radice di tutte le finestre/estensioni
      ├── mon              // monitor / base eventi globali
      └── win (a mon)      // finestre spostabili e ridimensionabili
           ├── prompt      // campi di input / prompt / controlli edit
           ├── edit_fmgr (a win) // comune a finestre edit e file manager
           │    ├── fmgr (a edit_fmgr)         // File Manager
           │    └── edit (a prompt edit_fmgr)  // Finestre di editing testo
           └── popup       // menu a tendina, popup e liste
```

Dipendenze tipiche da `EXT.AML`, `KBD.AML`, `MENU.AML`, `MOUSE.AML`:
- `KBD.AML` definisce tasti sugli oggetti `a`, `mon`, `win`, `prompt`, `edit_fmgr`, `edit`, `fmgr`, `popup`, `dialog`.
- `MENU.AML` definisce menu e menubar sugli oggetti `edit`, `fmgr`, `prompt`.
- `MOUSE.AML` definisce gestori mouse su `mon`, `win`, `edit_fmgr`, `edit`, `fmgr`, `prompt`, `popup`.
- `EXT.AML` usa `pass` per estendere funzioni definite in `LIB.X` (es. `close`, `open`, `save`, `onopen`, `onclose`).

---

## 3. Inventario completo delle ~114 funzioni di `LIB.X` da ricostruire

### 3.1 Gestione Finestre (22)
`cascade`, `copywin`, `currwin`, `deletewin`, `getsettings`, `max?`, `maximize`, `min?`, `minimize`, `nextwindow`, `pankey`, `prevwindow`, `restore`, `setdraw`, `setting`, `setting?`, `sizekey`, `sizewin`, `splitwin`, `tile`, `toolbar`, `winlist`.

### 3.2 Video & Mouse (2)
`videomode`, `trackmouse`.

### 3.3 Menu e Menubar (5)
`gotobar`, `gotobar2`, `gotomenu`, `popup`, `submenu`.

### 3.4 Desktop e Persistenza (8)
`begdesk`, `currdesk`, `enddesk`, `opendesk`, `openhistory`, `restoredesk`, `savedesk`, `savehistory`.

### 3.5 Prompt e Dialog Box (19)
- **Prompt/Box pronti (9)**: `about`, `askbox`, `askbox1`, `askline`, `msgbox`, `okbox`, `pickfile`, `shortbox`, `yncbox`.
- **Costruttore Dialoghi custom (10)**: `button`, `dialog`, `field`, `getdialog`, `groupbox`, `listbox`, `setgroupbox`, `showdialog`, `whenenter`, `whenselect`.
  *(Critici: tutte le finestre di configurazione in `CFG/*.AML` e `finddlg`/`repldlg` in `EXT.AML` costruiscono la loro UI con questi 10 mattoni!)*

### 3.6 Cronologia Prompt / History (9)
`addhistory`, `askhistory`, `gethistname`, `gethiststr`, `nexthist`, `openhistory`, `pophistory`, `prevhist`, `savehistory`.

### 3.7 Editing Primario (10)
`close`, `filelist`, `nextfile`, `open`, `openbuf`, `opennew`, `prevfile`, `reopen`, `save`, `setname`.

### 3.8 Ricerca e Navigazione (3)
`gotoerror`, `gotomatch`, `search`.

### 3.9 Key Macros (6)
`assignkey`, `erasekey`, `openkey`, `playkey`, `savekey`, `setting` (modalità record).

### 3.10 File Manager (11) + FS (1)
`dir?`, `fbreak`, `fcommand`, `fgetfile`, `fgetopt`, `fgetsort`, `fmark`, `fmark?`, `fsort`, `fstatus`, `fup`, `fupdate`.

### 3.11 Clipboard Windows in `LIB.X`
Dall'ispezione dell'header di `LIB.X` è emerso il riferimento a `user32.dll` (usato probabilmente per integrazione clipboard/finestra Windows). In `aurora-lib`, la clipboard di sistema (`_ClipName` / clipboard Win32) sarà implementata tramite primitive cross-platform del motore Rust (crate `arboard` / OSC 52 fallback), funzionando nativamente su Windows, Linux e macOS senza `user32.dll`.

### 3.12 Event Hook `on*` (15)
`onalarm`, `onclose`, `onclosedlg`, `oncomment`, `ondesk`, `ondialog`, `onentry`, `onexit`, `onfocus`, `onfound`, `onhotkey`, `onkillfocus`, `onname`, `onopen`, `onsyntax`.

---

## 4. Strategia incrementale per Milestone M7

Per evitare un blocco monolitico, `lib.aml` verrà costruita in 5 micro-fasi verificabili:
1. **Scheletro oggetti & ciclo di vita**: `prf`, `a`, `mon`, `win`, `edit_fmgr`, `edit`, `fmgr`, `prompt`, `popup`, `onentry`/`onexit`, `opennew`/`open`/`save`/`close`.
2. **Finestre & Menu**: `currwin`, `nextwindow`, `prevwindow`, `maximize`/`minimize`/`restore`, `tile`/`cascade`/`splitwin`, `gotobar`/`gotomenu`/`popup`/`submenu`.
3. **Prompt, History & Dialoghi**: `askline`/`askbox`/`askbox1`, `msgbox`/`okbox`/`yncbox`, `addhistory`/`pophistory`, framework `dialog`/`field`/`button`/`groupbox`/`listbox`/`getdialog`.
4. **Ricerca, Filelist, Key Macros & Desktop**: `search`, `gotomatch`, `gotoerror`, `filelist`, `winlist`, `playkey`/`assignkey`, `savedesk`/`opendesk`.
5. **File Manager**: `fmgr`, `fmark`, `fcommand`, `fsort`, `fup`, `fupdate`, `fgetfile`, `pickfile`.
