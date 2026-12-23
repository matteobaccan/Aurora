# 02 — Specifica del Linguaggio AML (Aurora Macro Language)

Fonte autorevole: `DOC/LANGUAGE.DOX`, `DOC/QUICKFUN.DOX`, `WHATSNEW.DOC` e i 148 file `.AML` in `D:\a`.

---

## 1. Lessico

### 1.1 Identificatori
- Caratteri validi: `a-z`, `A-Z`, `0-9`, `_`, `?`.
- Non possono iniziare con una cifra numerica.
- **Case-sensitive** (a differenza delle parole riservate).
- Esempi validi: `bufchanged?`, `get_col`, `_DateOpt`, `x2`.

### 1.2 Parole riservate (case-insensitive)
```text
and       break     by        case      const     constant
databuf   do        downto    else      elseif    end
endcase   enddatabuf enddefine endfor   endfunction endif
endkey    endloop   endmenu   endmenubar endwhile  event
for       forward   function  if        if?       include
item      key       keyword   library   loop      menu
menubar   mod       not       object    or        otherwise
private   public    ref       repeat    return    shl
shr       step      then      times     to        until
var       variable  when      while
#else     #elseif   #end      #endexec  #exec     #if
```
*(Nota: `public`, `private`, `event`, `library`, `optional` sono gestiti contestualmente secondo `LANGUAGE.DOX`.)*

### 1.3 Commenti e spazi
- Commenti di riga: `// ... fino a fine riga`.
- Commenti blocco: `/* ... */`.
- Separatori di istruzioni: fine riga o `;`. La continuazione di riga è gestita quando un operatore o una parentesi aperta lascia l'espressione incompleta (e con `\` dove usato nelle macro).

### 1.4 Letterali
- **Interi**: 32-bit con segno (`i32`, da `-2_147_483_648` a `2_147_483_647`).
  - Decimali: `0`, `42`, `1234567`.
  - Esadecimali: stile suffisso `0h`, `0Dh`, `0ffH` (devono iniziare con una cifra `0-9`) oppure stile C `0x20`, `0xFF`.
- **Stringhe**: racchiuse in `'...'` oppure `"..."` (apici corrispondenti).
  - Escape supportati: `\a` (7), `\b` (8), `\f` (12), `\n` (10), `\r` (13), `\t` (9), `\v` (11), `\xHH` (byte esadecimale), `\\`, `\'`, `\"` e qualsiasi `\c` → `c`.
  - Stringa vuota (`''` o `""`) è detta *null string* e vale **FALSE**.
- **Nomi evento / tasto**: `<ctrl a>`, `<shift f10>`, `<lbutton>`, `<paint>`, `<status>`, ecc. (case-insensitive all'interno di `<...>`).

---

## 2. Modello dei Tipi e Conversioni

AML è un linguaggio **dinamico senza tipi statici** (*typeless*):

```rust
pub enum AmlValue {
    Null,              // '' / 0 / non inizializzato (FALSE)
    Int(i32),          // Intero con segno a 32 bit
    Str(AmlString),    // Stringa (UTF-8 o raw bytes)
    Array(ArrayId),    // Array dinamico (1-based indexing!)
    Ref(VarSlotRef),   // Riferimento a variabile (operatore `ref`)
}
```

### Regole di verità (*Truthiness*)
- **FALSE**: `0`, stringa vuota `""`, `Null`.
- **TRUE**: qualsiasi intero ≠ 0, qualsiasi stringa non vuota (nota: verificare il caso `"0"` in `LANGUAGE.DOX` / `a.asm` — in AML le stringhe numeriche convertite in contesto booleano o aritmetico seguono le regole della VM: `to_int` converte la stringa decimale/hex se valida, altrimenti 0).

### Regole di conversione implicita
- **Contesto aritmetico / bitwise**: stringhe convertite in `i32` (leading spaces ignorati, parsing decimale o hex; se non numerico → `0`).
- **Contesto stringa** (`+`, `[]`, `length`, `:`): interi convertiti in rappresentazione decimale (`49 + 51` → `100`, `length(49 + 51)` → `3`).
- **Attenzione all'operatore `+`**:
  - Se entrambi gli operandi sono numerici → addizione intera.
  - Se almeno uno è stringa (non numerico o letterale stringa, secondo semantica `a.asm`!) → concatenazione stringa. *(La semantica esatta di `+` in `sub_40CA12` andrà verificata e testata 1:1 in Milestone M4!)*

---

## 3. Operatori e Precedenze (13 livelli, da 1 più alto a 13 più basso)

| Livello | Operatori | Descrizione |
|---:|---|---|
| 1 | `()` `[]` `.` `: :` | Sottoespressioni / chiamata, substring/subscript (`s[i]`, `s[i..j]`, `s[i:len]`, `TO_END`), accesso membro oggetto (`obj.var`, `obj.fn`), formattazione (`val : width [: pad]`) |
| 2 | `+` `-` `~` `not` `length` | Unari: segno, NOT bitwise, NOT logico, lunghezza stringa |
| 3 | `*` `/` `mod` | Moltiplicazione, divisione intera troncata, modulo intero |
| 4 | `+` `-` | Addizione / concatenazione, sottrazione |
| 5 | `shl` `shr` | Shift bitwise sinistra / destra |
| 6 | `<` `>` `<=` `>=` | Relazionali |
| 7 | `==` `<>` | Uguaglianza / disuguaglianza |
| 8 | `&` | AND bitwise |
| 9 | `^` | XOR bitwise |
| 10 | `\|` | OR bitwise |
| 11 | `and` | AND logico (**short-circuit**) |
| 12 | `or` | OR logico (**short-circuit**) |
| 13 | `=` | Assegnamento |

### Operatori stringa speciali
- **Subscript / Substring (1-based!)**:
  - `s[i]` — carattere in posizione `i` (1-based).
  - `s[i..j]` — sottostringa dalla posizione `i` alla `j` inclusa (`TO_END` = costante fino a fine stringa).
  - `s[i:n]` — `n` caratteri a partire da `i`.
  - Supporto sia in lettura che in assegnamento (es. `s[1..3] = "xyz"`).
- **Format (`:`)**:
  - `val : width` — giustifica a destra in `width` caratteri (o a sinistra se `width < 0`), pad con spazi.
  - `val : width : pad` — come sopra, ripetendo la stringa `pad`.

---

## 4. Sintassi delle Chiamate a Funzione (caratteristica chiave di AML!)

In AML **le parentesi NON sono obbligatorie** per chiamare una funzione:
```aml
gotopos 1 10
settitle (getbufname) 'l'
open (bootpath "config.aml")
```
Regole di parsing critiche:
- Un identificatore che risolve a una funzione (built-in, definita precedentemente o dichiarata `forward`) consuma i suoi argomenti separati da spazi (fino a fine istruzione, chiusura parentesi, parola chiave di controllo o operatore binario di precedenza inferiore).
- Le parentesi `(...)` disambiguano argomenti complessi o chiamate annidate: `foo (bar 1 2) 3`.
- Passaggio per riferimento: `ref x` passa lo slot della variabile `x`.
- Argomenti variabili: dentro ogni funzione, `arg` (o `arg n`) accede al numero di argomenti (`arg`) e all'i-esimo argomento (`arg 1`, `arg 2`, ...).
- Valore di ritorno: il valore dell'ultima espressione valutata nella funzione, oppure esplicitamente tramite `return expr`.

---

## 5. Statement e Controllo di Flusso

| Costrutto | Sintassi |
|---|---|
| Variabili | `[public\|private] var\|variable a, b = expr, ...` |
| Costanti | `[public\|private] const\|constant NAME = expr` (anche constant function) |
| Forward | `[public\|private] forward fn1, fn2, ...` |
| Condizionale | `if cond then ... [elseif cond then ...] [else ...] end` (o `endif`) |
| Condizionale inline | `if? cond expr_true [expr_false]` |
| Case | `case expr when v1, v2 ... [otherwise ...] end` (o `endcase`) |
| While | `while cond do ... end` (o `endwhile`) |
| Repeat | `repeat ... until cond` |
| For | `for var = start to\|downto stop [step\|by n] do ... end` (o `endfor`) |
| Loop | `loop [n times] ... end` (o `endloop`) |
| Break / Return | `break`, `return [expr]` |
| Funzione | `[public\|private] function name [(p1 p2 ...)] ... end` (o `endfunction`) |
| Evento | `[public\|private] event <name> [(p1 ...)] ... end` |
| Tasto | `[public\|private] key <keyname> [(...)] ... end` (o `endkey` o forma singola riga `key <ctrl n> opennew`) |
| Menu | `menu "name" item "label" action ... end` (o `endmenu`) |
| Menubar | `menubar "name" attr item "label" "menu" ... end` (o `endmenubar`) |
| Databuf | `databuf "name" "line1" "line2" ... end` (o `enddatabuf`) |
| Keyword | `keyword kw1, kw2, ...` (per syntax highlighting) |
| Library | `library [optional] "dll" [int] Fn(type [desc] ...), Alias end` |
| Object | `object name [(parent1 parent2 ...)]` |

---

## 6. Direttive di Preprocessore / Compile-Time

- **`include expr`**: include ed elabora un altro file sorgente AML (l'espressione è valutata a compile-time! Esempio reale in `MAIN.AML`: `include bootpath "config.aml"`, `include amlfile "lib"`).
- **`#if expr` / `#elseif expr` / `#else` / `#end`**: compilazione condizionale; `expr` può chiamare built-in compile-time come `file?`, `directory?`, `bootpath`, `getos`, costanti `#exec`.
- **`#exec ... #endexec`**: esegue codice AML a tempo di compilazione per definire costanti/funzioni usabili nelle espressioni di `#if` e `include` (usato ad esempio in `DEFINE.AML`!).

---

## 7. Modello a Oggetti ed Ereditarietà Multipla Dinamica

- Ogni oggetto (`object foo (parent1 parent2)`) è un container di **variabili** (pubbliche/private) e **funzioni/eventi/key** (pubbliche/private).
- Un oggetto può ereditare da **più genitori** (`(a prompt edit_fmgr)`).
- La risoluzione di un simbolo/evento avviene per ricerca depth-first/order nella catena di ereditarietà dell'oggetto corrente (o dell'oggetto evento corrente).
- L'ereditarietà è **mutabile a runtime** tramite `settype` e `setobjtype`.
- **`pass`**: invoca la funzione omonima nel genitore lungo la catena di ereditarietà.
- **`passprev`**: invoca la funzione omonima nell'oggetto precedentemente attivo (preempted).
- **Accesso remoto**: `obj.var`, `obj.fn args`, `lookup`, `set`, `send`, `sendobject`, `call`, `queue`, `queueobject`.
- **Visibilità**: `public` vs `private` (cfr. `LANGUAGE.DOX` Appendix A: le funzioni `private` sono visibili solo nell'oggetto che le definisce e nei suoi discendenti/modulo secondo le regole di compilazione).

---

## 8. Criterio di accettazione Milestone M3/M4

1. Il parser deve compilare **tutti i 148 file `.AML`** in `D:\a` senza errori sintattici.
2. La VM deve eseguire correttamente macro autonome reali (`SIEVE.AML`, `SORTSTR.AML`, `DELDUP.AML`, `COUNTWRD.AML`, `COUNTLIN.AML`, `COUNTCHR.AML`, `TRIMLINE.AML`, `COMPRESS.AML`).
