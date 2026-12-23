# 03 — Catalogo Completo delle Funzioni Built-in (`A.EXE` → Rust)

Questo documento elenca **tutte le funzioni built-in** del motore Aurora/32 v3.3 (estratte da `DOC/QUICKFUN.DOX`, `DOC/FUNCTION.DOX` e verificate rispetto a `a.asm`), raggruppate per categoria e assegnate al crate Rust responsabile.

---

## 1. Oggetti (`aurora-aml`) — 16 funzioni

| Funzione | Descrizione |
|---|---|
| `createobject` | Crea dinamicamente un nuovo oggetto (con eventuali genitori) |
| `destroyobject` | Distrugge un oggetto (inviando prima `<destroy>`) |
| `destroyvar` | Rimuove una variabile pubblica di un oggetto |
| `function?` | Verifica se esiste una funzione pubblica |
| `getcurrobj` | Restituisce l'oggetto attualmente in esecuzione |
| `geteventobj` | Restituisce l'oggetto evento corrente |
| `inheritkeys` | Abilita/disabilita l'ereditarietà dei keybinding |
| `lookup` | Legge il valore di una variabile pubblica di un oggetto |
| `object?` | Verifica se un oggetto esiste |
| `objtype?` | Verifica la gerarchia di ereditarietà di un oggetto |
| `set` | Imposta il valore di una variabile pubblica di un oggetto |
| `seteventobj` | Cambia l'oggetto evento corrente |
| `setfunction` | Ridefinisce una funzione pubblica a runtime |
| `setobjtype` | Cambia la lista dei genitori di un oggetto specificato |
| `settype` | Cambia la lista dei genitori dell'oggetto corrente |
| `variable?` | Verifica se esiste una variabile pubblica |

---

## 2. Gestione Eventi (`aurora-aml` + `aurora-tui`) — 17 funzioni

| Funzione | Descrizione |
|---|---|
| `call` | Esegue un evento nell'oggetto corrente |
| `dispatch` | Attende e smista il prossimo evento dalla coda |
| `endprocess` | Esce da un'invocazione ricorsiva di `process` |
| `event?` | Verifica presenza di eventi in coda (opzione `'u'` = solo user events) |
| `getcurrobj` | Oggetto in esecuzione |
| `geteventcount` | Conteggio eventi reali processati |
| `geteventobj` | Oggetto evento corrente |
| `pass` | Chiama la funzione corrente nell'oggetto genitore |
| `passprev` | Chiama la funzione corrente nell'oggetto preempted |
| `process` | Entra nel loop eventi (ricorsivo, usato per dialoghi/menu modali!) |
| `purgequeue` | Svuota la coda eventi |
| `queue` | Accoda un evento |
| `queueobject` | Accoda un evento destinato a uno specifico oggetto |
| `send` | Invia sincronamente un evento all'oggetto evento corrente |
| `sendobject` | Invia sincronamente un evento a uno specifico oggetto |
| `seteventobj` | Cambia l'oggetto evento corrente |
| `sizequeue` | Ridimensiona la coda eventi |

### Eventi interni generati dal motore (8)
`<compiling>`, `<destroy>`, `<display>`, `<loading>`, `<paint>`, `<printing>`, `<saving>`, `<status>`.

---

## 3. Compilazione ed Esecuzione Macro (`aurora-aml`) — 8 funzioni

`compilemacro`, `eval`, `geterror`, `getcurrfile`, `loadobject`, `resident`, `runmacro`, `seterror`.

---

## 4. Stringhe (`aurora-aml` + `aurora-regex`) — 20 funzioni

`bin2hex`, `bin2int`, `char`, `char2`, `char4`, `concat`, `copystr`, `flipcase`, `hex2bin`, `icompare`, `joinstr`, `locase`, `parse`, `pos`, `poschar`, `posnot`, `splitstr`, `sub`, `thousands`, `upcase`.

> Nota: `pos`, `sub`, `parse` supportano l'opzione `'x'` (RegExp Aurora), `'i'` (case-insensitive), `'r'` (ricerca inversa).

---

## 5. Varie e Sistema Base (`aurora-aml` + `aurora-core`) — 15 funzioni

| Funzione | Note di portabilità in Aurora-RS |
|---|---|
| `arg`, `array`, `array?`, `base`, `numeric?`, `rand`, `eval` | 100% portabili in Rust |
| `delay`, `halt`, `system` | Portabili (`std::thread::sleep`, `std::process::exit`, `std::process::Command`; opzione `'w'` per wait) |
| `beep` | Bell terminale (`\x07`) se `speaker ON` |
| `addr`, `machine`, `peek`, `poke` | Stub sicuri (nessun file `.AML` esistente li utilizza; ritornano errore controllato se invocati) |

---

## 6. Buffer di Testo (`aurora-buffer`) — 44 funzioni

`actualcol`, `actualrow`, `addline`, `apparentcol`, `apparentrow`, `asciibuf`, `bufchanged?`, `buffer?`, `bufferflag`, `createbbuf`, `createbuf`, `currbuf`, `delchar`, `delline`, `destroybuf`, `findbuf`, `getbinarylen`, `getbufname`, `getbuftabs`, `getchar`, `getcurrbuf`, `getlinebeg`, `getlinelen`, `getlines`, `getlinesize`, `getloadinfo`, `getprevbuf`, `getrealtext`, `gettext`, `gotobuf`, `insabove`, `insertbuf`, `insline`, `instext`, `joinline`, `lineflag`, `loadbuf`, `ovltext`, `printbuf`, `savebuf`, `setbufname`, `setbuftabs`, `splitline`, `undosize`, `writetext`.

---

## 7. Cursori (`aurora-buffer`) — 23 funzioni

`col`, `colorcursor`, `createcursor`, `currcursor`, `cursor?`, `destroycursor`, `down`, `getcol`, `getcurrcurs`, `getcurswin`, `getprevcurs`, `getrow`, `gotopos`, `insert?`, `lastpos`, `left`, `movepos`, `popcursor`, `pushcursor`, `right`, `row`, `setcursor`, `up`.

---

## 8. Bookmark (`aurora-buffer`) — 8 funzioni

`book?`, `currbook`, `destroybook`, `getbookbuf`, `getcurrbook`, `getprevbook`, `gotobook`, `setbook`.

---

## 9. Marcature / Marks (`aurora-buffer`) — 24 funzioni

`colormark`, `copymark`, `currmark`, `destroymark`, `extendmark`, `getcurrmark`, `getmarkbot`, `getmarkbuf`, `getmarkcols`, `getmarkleft`, `getmarkright`, `getmarkrows`, `getmarktop`, `getmarktype`, `getmarkuse`, `getprevmark`, `inmark?`, `mark?`, `markchar`, `markcolumn`, `markline`, `markstream`, `stopmark`, `usemark`.

---

## 10. Operazioni su Blocchi (`aurora-buffer`) — 14 funzioni

`caseblock`, `copyblock`, `copyblockover`, `deleteblock`, `fillblock`, `foldblock`, `formatblock`, `justblock`, `moveblock`, `printblock`, `saveblock`, `shiftblock`, `sortblock`, `tabblock`.

---

## 11. Undo / Redo (`aurora-buffer`) — 6 funzioni

`redo`, `undo`, `undobegin`, `undocursor`, `undoend`, `undosize`.

---

## 12. Ricerca e Sostituzione (`aurora-buffer` + `aurora-regex`) — 2 funzioni

`find`, `replace` (con tutte le opzioni Aurora: `i` ignore case, `r` reverse, `g` global, `w` whole word, `x` regexp, `b` marked block, `f` skip/search folds, `a` all, `s` sub-expression, ecc.).

---

## 13. Folding (`aurora-buffer`) — 8 funzioni

`closefold`, `createfold`, `destroyfold`, `fold?`, `foldblock`, `foldoptions`, `getfold`, `openfold`.

---

## 14. Timer (`aurora-tui` / runtime) — 5 funzioni

`destroytimer`, `setalarm`, `setrepeat`, `settimer`, `timer?`.

---

## 15. Finestre e Video Output (`aurora-tui`) — 62 funzioni

### Gestione finestre (53)
`createwindow`, `destroywindow`, `display`, `eotstring`, `frame?`, `getborder`, `getbotwin`, `getchild`, `getcolor`, `getcoord`, `getcurrwin`, `getnextwin`, `getparent`, `getprevwin`, `getregion`, `gettitle`, `getviewbot`, `getviewcols`, `getviewleft`, `getviewright`, `getviewrows`, `getviewtop`, `getwinbuf`, `getwincount`, `getwinctrl`, `getwincurs`, `getwinobj`, `getwinscr`, `gotowindow`, `hidecursor`, `hidewindow`, `hilite`, `movewindow`, `setborder`, `setcolor`, `setframe`, `setnextwin`, `setparent`, `setprevwin`, `setshadow`, `setshadow2`, `settitle`, `setwinctrl`, `setwincurs`, `setwinobj`, `showcursor`, `showwindow`, `sizewindow`, `tilewindow`, `virtocol`, `virtorow`, `window?`, `windowflag`, `wintype?`.

### Video output in finestre non-buffer (9)
`fillrect`, `getattr`, `getstr`, `getx`, `gety`, `gotoscreen`, `gotoxy`, `writeline`, `writestr`.

---

## 16. Scrolling (`aurora-tui` + `aurora-buffer`) — 8 funzioni

`adjustcol`, `adjustrow`, `pagedown`, `pageup`, `rollcol`, `rollrow`, `scrollcol`, `scrollrow`.

---

## 17. Video e Schermo Virtuale (`aurora-tui`) — 15 funzioni

`getpalette`, `getvidbot`, `getvidcols`, `getvidleft`, `getvidright`, `getvidrows`, `getvidtop`, `mono?`, `pan`, `panto`, `setdisplay`, `setpalette`, `setvideo`, `showentry`, `videoborder`.

---

## 18. Syntax Highlighting (`aurora-syntax`) — 3 funzioni (+ statement `keyword`)

`getsyntax`, `setsyntax`, `syntax`.

---

## 19. File System (`aurora-buffer` / `aurora-core`) — 23 funzioni

`bootpath`, `closefile`, `copyfile`, `createdir`, `currpath`, `deletefile`, `directory?`, `file?`, `fileattr?`, `filepos`, `getbootpath`, `getcurrpath`, `getdisk`, `locatefile`, `openfile`, `qualify`, `readfile`, `renamefile`, `scanfile`, `setbootpath`, `setfileattr`, `touchfile`, `writefile`.

---

## 20. Inizializzazione & Informazioni di Sistema (`aurora-core`) — 15 funzioni

- **Init (7)**: `cursorsize`, `international`, `kbdoptions`, `memoptions`, `printformat`, `speaker`, `swapfiles`.
- **Info (8)**: `getdate`, `getenv`, `getexe`, `getfileinfo`, `getos`, `getrawtime`, `gettime`, `getversion`.

---

## 21. Tastiera, Mouse, Menu, Prompt & Key Macro (`aurora-tui`) — 20 funzioni

- **Tastiera (11)**: `break?`, `breakoff`, `geteventcode`, `geteventname`, `getkey`, `inheritkeys`, `kbdoptions`, `keyhit?`, `queuekey`, `sendkey`, `shiftkey?`.
- **Mouse (6)**: `button?`, `getmousex`, `getmousey`, `getregion`, `virtocol`, `virtorow`.
- **Menu (3)**: `getmenu`, `getmenubar`, `hilitebar`.
- **Prompt (1)**: `say`.
- **Key Macro (1)**: `playing?`.

---

## Note di implementazione

Per ogni funzione built-in, la firma esatta, i valori di ritorno, i parametri opzionali e i flag a lettera singola (es. `'i'`, `'r'`, `'x'`, `'b'`, `'l'`, `'c'`) vanno sempre verificati contro `DOC/FUNCTION.DOX` prima della codifica, con almeno un unit test per ciascuna opzione documentata.
