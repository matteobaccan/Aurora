# 02 — AML (Aurora Macro Language) Specification

Authoritative sources: `DOC/LANGUAGE.DOX`, `DOC/QUICKFUN.DOX`, `WHATSNEW.DOC`, and the 148 `.AML` files in `D:\a`.

---

## 1. Lexicon

### 1.1 Identifiers
- Valid characters: `a-z`, `A-Z`, `0-9`, `_`, `?`.
- Cannot begin with a numeric digit.
- **Case-sensitive** (unlike reserved keywords).
- Valid examples: `bufchanged?`, `get_col`, `_DateOpt`, `x2`.

### 1.2 Reserved Keywords (case-insensitive)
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
*(Note: `public`, `private`, `event`, `library`, `optional` are handled contextually per `LANGUAGE.DOX`.)*

### 1.3 Comments and Whitespace
- Line comments: `// ... until end of line`.
- Block comments: `/* ... */`.
- Statement separators: newline or `;`. Line continuation is handled when an operator or open parenthesis leaves an expression incomplete (as well as with `\` where used in macros).

### 1.4 Literals
- **Integers**: signed 32-bit (`i32`, from `-2_147_483_648` to `2_147_483_647`).
  - Decimal: `0`, `42`, `1234567`.
  - Hexadecimal: suffix style `0h`, `0Dh`, `0ffH` (must start with a digit `0-9`) or C-style `0x20`, `0xFF`.
- **Strings**: enclosed in `'...'` or `"..."` (matching quotes).
  - Supported escapes: `\a` (7), `\b` (8), `\f` (12), `\n` (10), `\r` (13), `\t` (9), `\v` (11), `\xHH` (hexadecimal byte), `\\`, `\'`, `\"`, and any `\c` → `c`.
  - An empty string (`''` or `""`) is called a *null string* and evaluates to **FALSE**.
- **Event / key names**: `<ctrl a>`, `<shift f10>`, `<lbutton>`, `<paint>`, `<status>`, etc. (case-insensitive inside `<...>`).

---

## 2. Type Model and Conversions

AML is a **dynamically typed / typeless** language:

```rust
pub enum AmlValue {
    Null,              // '' / 0 / uninitialized (FALSE)
    Int(i32),          // Signed 32-bit integer
    Str(AmlString),    // String (UTF-8 or raw bytes)
    Array(ArrayId),    // Dynamic array (1-based indexing!)
    Ref(VarSlotRef),   // Variable reference (`ref` operator)
}
```

### Truthiness Rules
- **FALSE**: `0`, empty string `""`, `Null`.
- **TRUE**: any non-zero integer, any non-empty string (note: verify the `"0"` case in `LANGUAGE.DOX` / `a.asm` — in AML, numeric strings converted in boolean or arithmetic contexts follow VM rules: `to_int` parses decimal/hex if valid, otherwise `0`).

### Implicit Conversion Rules
- **Arithmetic / bitwise context**: strings are converted to `i32` (leading spaces ignored, decimal or hex parsing; if non-numeric → `0`).
- **String context** (`+`, `[]`, `length`, `:`): integers are converted to decimal representation (`49 + 51` → `100`, `length(49 + 51)` → `3`).
- **Note on the `+` operator**:
  - If both operands are numeric → integer addition.
  - If at least one operand is a string (non-numeric or string literal, per `a.asm` semantics!) → string concatenation. *(The exact semantics of `+` in `sub_40CA12` must be verified and tested 1:1 in Milestone M4!)*

---

## 3. Operators and Precedence (13 Levels, 1 = Highest to 13 = Lowest)

| Level | Operators | Description |
|---:|---|---|
| 1 | `()` `[]` `.` `: :` | Subexpressions / calls, substring/subscript (`s[i]`, `s[i..j]`, `s[i:len]`, `TO_END`), object member access (`obj.var`, `obj.fn`), formatting (`val : width [: pad]`) |
| 2 | `+` `-` `~` `not` `length` | Unary: sign, bitwise NOT, logical NOT, string length |
| 3 | `*` `/` `mod` | Multiplication, truncating integer division, integer modulo |
| 4 | `+` `-` | Addition / concatenation, subtraction |
| 5 | `shl` `shr` | Bitwise shift left / right |
| 6 | `<` `>` `<=` `>=` | Relational |
| 7 | `==` `<>` | Equality / inequality |
| 8 | `&` | Bitwise AND |
| 9 | `^` | Bitwise XOR |
| 10 | `\|` | Bitwise OR |
| 11 | `and` | Logical AND (**short-circuit**) |
| 12 | `or` | Logical OR (**short-circuit**) |
| 13 | `=` | Assignment |

### Special String Operators
- **Subscript / Substring (1-based!)**:
  - `s[i]` — character at position `i` (1-based).
  - `s[i..j]` — substring from position `i` through `j` inclusive (`TO_END` = constant meaning through end of string).
  - `s[i:n]` — `n` characters starting at `i`.
  - Supported for both reading and assignment (e.g., `s[1..3] = "xyz"`).
- **Format (`:`)**:
  - `val : width` — right-justifies within `width` characters (or left-justifies if `width < 0`), padded with spaces.
  - `val : width : pad` — same as above, repeating the `pad` string.

---

## 4. Function Call Syntax (Key AML Feature!)

In AML, **parentheses are NOT mandatory** when calling a function:
```aml
gotopos 1 10
settitle (getbufname) 'l'
open (bootpath "config.aml")
```
Critical parsing rules:
- An identifier resolving to a function (built-in, previously defined, or declared `forward`) consumes its space-separated arguments (up to end of statement, closing parenthesis, control keyword, or lower-precedence binary operator).
- Parentheses `(...)` disambiguate complex arguments or nested calls: `foo (bar 1 2) 3`.
- Pass-by-reference: `ref x` passes the variable slot of `x`.
- Variadic arguments: inside any function, `arg` (or `arg n`) accesses the argument count (`arg`) and the i-th argument (`arg 1`, `arg 2`, ...).
- Return value: the value of the last expression evaluated in the function, or explicitly via `return expr`.

---

## 5. Statements and Control Flow

| Construct | Syntax |
|---|---|
| Variables | `[public\|private] var\|variable a, b = expr, ...` |
| Constants | `[public\|private] const\|constant NAME = expr` (also constant function) |
| Forward | `[public\|private] forward fn1, fn2, ...` |
| Conditional | `if cond then ... [elseif cond then ...] [else ...] end` (or `endif`) |
| Inline conditional | `if? cond expr_true [expr_false]` |
| Case | `case expr when v1, v2 ... [otherwise ...] end` (or `endcase`) |
| While | `while cond do ... end` (or `endwhile`) |
| Repeat | `repeat ... until cond` |
| For | `for var = start to\|downto stop [step\|by n] do ... end` (or `endfor`) |
| Loop | `loop [n times] ... end` (or `endloop`) |
| Break / Return | `break`, `return [expr]` |
| Function | `[public\|private] function name [(p1 p2 ...)] ... end` (or `endfunction`) |
| Event | `[public\|private] event <name> [(p1 ...)] ... end` |
| Key | `[public\|private] key <keyname> [(...)] ... end` (or `endkey` or single-line form `key <ctrl n> opennew`) |
| Menu | `menu "name" item "label" action ... end` (or `endmenu`) |
| Menubar | `menubar "name" attr item "label" "menu" ... end` (or `endmenubar`) |
| Databuf | `databuf "name" "line1" "line2" ... end` (or `enddatabuf`) |
| Keyword | `keyword kw1, kw2, ...` (for syntax highlighting) |
| Library | `library [optional] "dll" [int] Fn(type [desc] ...), Alias end` |
| Object | `object name [(parent1 parent2 ...)]` |

---

## 6. Preprocessor / Compile-Time Directives

- **`include expr`**: includes and processes another AML source file (the expression is evaluated at compile time! Real examples in `MAIN.AML`: `include bootpath "config.aml"`, `include amlfile "lib"`).
- **`#if expr` / `#elseif expr` / `#else` / `#end`**: conditional compilation; `expr` may call compile-time built-ins such as `file?`, `directory?`, `bootpath`, `getos`, or `#exec` constants.
- **`#exec ... #endexec`**: executes AML code at compile time to define constants/functions usable in `#if` and `include` expressions (used, for example, in `DEFINE.AML`!).

---

## 7. Object Model and Dynamic Multiple Inheritance

- Every object (`object foo (parent1 parent2)`) is a container of **variables** (public/private) and **functions/events/keys** (public/private).
- An object can inherit from **multiple parents** (`(a prompt edit_fmgr)`).
- Symbol/event resolution performs depth-first / ordered lookup across the inheritance chain of the current object (or current event object).
- Inheritance is **mutable at runtime** via `settype` and `setobjtype`.
- **`pass`**: invokes the same-named function in the parent along the inheritance chain.
- **`passprev`**: invokes the same-named function in the previously active (preempted) object.
- **Remote access**: `obj.var`, `obj.fn args`, `lookup`, `set`, `send`, `sendobject`, `call`, `queue`, `queueobject`.
- **Visibility**: `public` vs `private` (see `LANGUAGE.DOX` Appendix A: `private` functions are visible only within the defining object and its descendants/module according to compilation rules).

---

## 8. Milestone M3/M4 Acceptance Criteria

1. The parser must compile **all 148 `.AML` files** in `D:\a` without syntax errors.
2. The VM must accurately execute real standalone macros (`SIEVE.AML`, `SORTSTR.AML`, `DELDUP.AML`, `COUNTWRD.AML`, `COUNTLIN.AML`, `COUNTCHR.AML`, `TRIMLINE.AML`, `COMPRESS.AML`).
