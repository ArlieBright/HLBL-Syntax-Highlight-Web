# Foxboro I/A Series HLBL (High Level Batch Language) Specification

Reference basis: **Foxboro B0400DF** (*High-Level Batch Language (HLBL) User's Guide*) and **B0193AW** (*Integrated Control Software Concepts*).

This document is the authoritative specification implemented by `hlbl-core` (Rust/WASM), the interactive browser IDE (`web/`), and the VS Code extension (`vscode-extension/`).

---

## 1. File Types & Preprocessor

| Extension | Description |
| :--- | :--- |
| `.s` | Standard Foxboro HLBL sequence source file |
| `.hlbl` | Alternate explicit HLBL source file |
| `.seq` | Sequence logic export / source file |
| `.i` | HLBL preprocessor include file |

HLBL source files are commonly preprocessed by `cpp` prior to `hlblc` compilation. Supported preprocessor directives:
- `#include "file.i"` / `#include <file.i>`
- `#define NAME value`
- `#undef NAME`
- `#ifdef NAME`, `#ifndef NAME`, `#if expr`, `#elif expr`, `#else`, `#endif`

---

## 2. Lexical Rules

### 2.1 Case Sensitivity
- HLBL keywords, built-in functions, data types, and standard block I/O parameters are **case-insensitive** (canonical style is `UPPERCASE`).
- User identifiers are matched case-insensitively by the Foxboro compiler (`hlblc`).

### 2.2 Comments
- `{ ... }` — Native Foxboro HLBL block comment (single or multi-line).
- `/* ... */` — C-preprocessor block comment (single or multi-line).
- `// ...` — Single-line comment (extended / modern editors & preprocessors).
- `(* ... *)` — Pascal-style block comment (supported for legacy compatibility).

### 2.3 Literals
- **Integer**: `0`, `42`, `-10` (32-bit signed range)
- **Real**: `3.14159`, `100.0`, `1.5E-3`, `2.0e+6` (IEEE 754 single precision ~7 significant digits)
- **Boolean**: `TRUE`, `FALSE`
- **String**: `"Reactor charging started"` (max length depends on target string type: `S6` = 6, `S12` = 12, `S`/`S80` = 80 characters)

### 2.4 Labels
- **Statement Label (GOTO target)**: `<<LABEL_NAME>>` — placed before a statement; targeted by `GOTO LABEL_NAME;` or `WAIT UNTIL expr AFTER sec GOTO LABEL_NAME;`.
- **Step Label (Operator Display Step)**: `$$STEP_NAME$$` — updates the block's visible step identifier for FoxView / operator displays.

### 2.5 Object Manager (OM) References
- **Unsecured (direct) external OM connection**:
  - `:COMPOUND:BLOCK.PARAM` — explicit compound, block, and parameter
  - `::BLOCK.PARAM` (or `::BLOCK`) — external OM connection in the **same compound** (valid at the beginning of a statement, e.g. `::VALVE1.OUT := TRUE;`)
  - `:BLOCK.PARAM` — same-compound shorthand
  - Compound and block names in Foxboro I/A Series are up to **12 characters** (alphanumeric + `_`).
- **Secured OM connection**: Declared in `USER_LABELS` and bound to a block I/O parameter (`BI0001`, `RI0001`, etc.) or `SECURED` connection.

### 2.6 Operators
| Category | Operators |
| :--- | :--- |
| Assignment | `:=` |
| Comparison | `=`, `<>`, `<`, `<=`, `>`, `>=` |
| Arithmetic | `+`, `-`, `*`, `/`, `**`, `DIV`, `MOD` |
| Logical / Bitwise | `AND`, `OR`, `XOR`, `NOT` |
| Punctuation | `;`, `:`, `,`, `.`, `(`, `)`, `[`, `]` |

---

## 3. Program Structure & Sections

A complete Foxboro HLBL sequence block follows this canonical section order:

```hlbl
INDEPENDENT_SEQUENCE BLOCK_NAME

CONSTANTS
    { Symbolic constant definitions }
    MAX_TEMP = 120.0;
    FILL_TIMEOUT = 60;

VARIABLES
    { Block-local variables and arrays }
    temp_sp : R;
    batch_count : I;
    is_ready : B;
    phase_msg : S;
    recipe_vals : R[10];

USER_LABELS
    { Friendly aliases mapped to standard block I/O or OM paths }
    reactor_temp : RI0001;
    inlet_valve  : BO0001;
    agitator_run : :REACTOR1:AGIT_MTR.OUT;

SUBROUTINES
    SUBROUTINE check_interlocks(limit_temp : R);
    VARIABLES
        ok : B;
    STATEMENTS
        ok := (reactor_temp < limit_temp);
        IF NOT ok THEN
            SENDMSG("High temperature interlock active", 1);
            ABORT;
        ENDIF;
    ENDSUBROUTINE

STATEMENTS
    $$INIT_STEP$$
    batch_count := 0;
    <<START_LOOP>>
    ...
ENDSEQUENCE
```

### 3.1 Sequence Block Headers
- `INDEPENDENT_SEQUENCE <name>` (`IND` block)
- `DEPENDENT_SEQUENCE <name>` (`DEP` block)
- `EXCEPTION_SEQUENCE <name>` (`EXC` block)
- `MONITOR_SEQUENCE <name>` (`MON` block)
- Terminated by mandatory `ENDSEQUENCE`.

### 3.2 Standard Sections
1. `CONSTANTS` — Symbolic constants (`NAME = value;` or `NAME := value;`).
2. `VARIABLES` — Local variables (`name : TYPE;` or `name1, name2 : TYPE;`, optional array `[N]`).
3. `USER_LABELS` — Aliases mapping descriptive names to standard I/O parameters (`BI0001`..`SN0010`) or OM references (`:COMP:BLK.PARAM`).
4. `SUBROUTINES` — Zero or more `SUBROUTINE name(params); ... ENDSUBROUTINE` definitions.
5. `STATEMENTS` — Main sequential execution body (may also contain `EXCEPTION ... ENDEXCEPTION` and `MONITOR ... ENDMONITOR` blocks).

---

## 4. Data Types & Standard Block I/O Parameters

### 4.1 Data Types
| Short | Long | Description |
| :--- | :--- | :--- |
| `B` | `BOOLEAN` | Boolean (`TRUE` / `FALSE`) |
| `I` | `INTEGER` / `LONG` | Signed 32-bit integer |
| `R` | `REAL` | 32-bit floating point |
| `S` / `S80` | `STRING` | Character string (up to 80 chars) |
| `S12` | — | Medium string (up to 12 chars) |
| `S6` | — | Short string (up to 6 chars) |

### 4.2 Standard Sequence Block I/O Parameters
| Prefix | Valid Range | Meaning |
| :--- | :--- | :--- |
| `BI` | `BI0001` – `BI0024` | Boolean Inputs (24) |
| `BO` | `BO0001` – `BO0016` | Boolean Outputs (16) |
| `BA` | `BA0001` – `BA0004` | Boolean Arrays (4) |
| `RI` | `RI0001` – `RI0015` | Real Inputs (15) |
| `RO` | `RO0001` – `RO0015` | Real Outputs (15) |
| `RA` | `RA0001` – `RA0002` | Real Arrays (2) |
| `II` | `II0001` – `II0008` | Integer Inputs (8) |
| `IO` | `IO0001` – `IO0005` | Integer Outputs (5) |
| `IA` | `IA0001` | Integer Array (1) |
| `SN` | `SN0001` – `SN0010` | String / Sequence Name parameters (10) |

### 4.3 Reserved System Variables (Cannot Be Redeclared — B0400DF)
Per B0400DF, user constants, variables, and labels **must not** redefine these 5 reserved system parameters:
- `OP_ERR` — Operator / operation error code
- `STMNO` — Current statement number
- `SUBRNO` — Current subroutine number
- `SBXNO` — Active Standard Block Exception number
- `STEPNO` — Current step number

Additional built-in read-only system attributes:
- `BLOCK_STMNO`, `SUBR_LEVEL`, `ACTCASES`, `TIMER`, `COMPOUND_NAME`, `BLOCK_NAME`

---

## 5. Control Flow & Sequence Statements

- **Conditional**: `IF <cond> THEN ... [ELSEIF <cond> THEN ...] [ELSE ...] ENDIF;`
- **While Loop**: `WHILE <cond> DO ... ENDWHILE;`
- **For Loop**: `FOR <var> := <start> TO|DOWNTO <end> DO ... ENDFOR;`
- **Repeat Loop**: `REPEAT ... UNTIL <cond>;`
- **Cases / When**: `CASES ... WHEN <cond> DO ... ENDCASE;`
- **Monitor Block**: `MONITOR ... ENDMONITOR;`
- **Exception Block**: `EXCEPTION ... ENDEXCEPTION;` and `BLOCK_EXCEPTION ... ENDEXCEPTION;`
- **Subroutine**: `SUBROUTINE <name>[(params)]; [VARIABLES ...] STATEMENTS ... ENDSUBROUTINE`
- **Jump & Loop Control**: `GOTO <label>;`, `CALL <subroutine>[(args)];`, `EXIT;`, `EXITLOOP;`, `ABORT;`, `RETRY;`
- **Timing & Synchronization**:
  - `WAIT <seconds>;`
  - `WAIT UNTIL <expr>;`
  - `WAIT UNTIL <expr> AFTER <seconds> GOTO <label>;`
  - `START_TIMER(<timer>[, <init>]);` / `STOP_TIMER(<timer>);`
- **Block Coordination**: `ACTIVATE(<block>);`, `DEACTIVATE(<block>);`, `DISABLE ...;`, `ENABLE ...;`, `SET_SBXS(...);`, `BLOCK_EXCEPTION`
- **Operator Messaging**: `SENDMSG(<msg>[, <group>]);`, `SENDCONF(<msg>[, <group>]);`
- **Array Operations**: `SET_ARRAY(<arr>, <val>);`, `SUM_ARRAY(<arr>)`, `MULT_ARRAY(<arr1>, <arr2>)`
- **Built-in Functions**: `ABS(x)`, `SQRT(x)`, `ROUND(x)`, `TRUNC(x)`, `ORD(x)`, `BIT_PATTERN(...)`, `STRING(...)`, `BAD(param)`, `ACTIVE(block)`, `INACTIVE(block)`, `ALREADY(...)`

---

## 6. Diagnostic Rules Implemented by `hlbl-core`

| Code | Severity | Rule |
| :--- | :--- | :--- |
| `HLBL001` | Error | Unterminated block comment (`{`, `/*`, or `(*`) |
| `HLBL002` | Error | Unterminated string literal |
| `HLBL003` | Error / Warning | Missing sequence header or missing `ENDSEQUENCE` |
| `HLBL004` | Error | Unclosed control block or delimiter (`IF`, `WHILE`, `FOR`, `REPEAT`, `SUBROUTINE`, `EXCEPTION`, `MONITOR`, `CASES`, `(`, `[`) |
| `HLBL005` | Error | Unexpected closing or mid-block keyword (`ENDIF`, `ENDWHILE`, `ELSE`, `ELSEIF`, `UNTIL`, etc.) without matching opener |
| `HLBL006` | Error | Redeclaration of B0400DF reserved system variable (`OP_ERR`, `STMNO`, `SUBRNO`, `SBXNO`, `STEPNO`) |
| `HLBL007` | Warning | Duplicate declaration of constant, variable, user label, subroutine, or `<<label>>` |
| `HLBL008` | Error | `GOTO` references an undefined `<<label>>` |
| `HLBL009` | Error | `CALL` references an undefined `SUBROUTINE` |
| `HLBL010` | Error | `EXITLOOP` used outside any `WHILE`, `FOR`, or `REPEAT` loop |
| `HLBL011` | Error | Standard Foxboro block I/O parameter index out of valid range (e.g., `BI0025`, `RO0016`) |
| `HLBL012` | Warning | Malformed OM path or Compound/Block name exceeding Foxboro 12-character limit |
| `HLBL013` | Warning | Statement appears to be missing a terminating semicolon `;` |
| `HLBL014` | Warning | Single `=` used where assignment `:=` was likely intended |
| `HLBL015` | Warning | Declaration section appears out of canonical HLBL order (after main `STATEMENTS`) |
| `HLBL016` | Hint | Declared `<<label>>`, variable, or constant is never referenced |
| `HLBL017` | Error | Undeclared variable or identifier used in `STATEMENTS` or `CONSTANTS` (with scope & "Did you mean?" checks) |
| `HLBL018` | Error | Malformed control-flow header (missing `THEN` after `IF`/`ELSEIF`, missing `DO` after `WHILE`/`FOR`/`WHEN`) |
| `HLBL019` | Error | Invalid character, invalid data type in `VARIABLES`, or malformed declaration/statement |
| `HLBL020` | Error | Missing condition expression (`IF THEN`, `WHILE DO`) or missing right-hand side of `:=` |
| `HLBL021` | Error | Attempted assignment (`:=`) to a declared `CONSTANT` or read-only Foxboro system variable |
