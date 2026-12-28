# Foxboro HLBL Syntax Helper (Rust + WebAssembly)

**Live Interactive Browser IDE:** https://arliebright.github.io/HLBL-Syntax-Highlight-Web/

A shared **Rust → WebAssembly** language engine for **Foxboro I/A Series / EcoStruxure Foxboro DCS HLBL (High Level Batch Language — B0400DF / B0193AW)** powering both:

1. **Interactive Browser IDE (`web/`)** — Full Monaco Editor (VS Code's browser editor) running 100% client-side via WebAssembly (hostable as a static site on GitHub Pages).
2. **VS Code Extension (`vscode-extension/`)** — Thin TypeScript extension sharing the exact same compiled Rust WASM core.

## Features
- **Syntax Highlighting & Semantic Tokens**: Keywords, sections, control flow, sequence commands, built-in functions, system variables, standard I/O params (`BI0001`–`SN0010`), unsecured OM references (`:COMPOUND:BLOCK.PARAM`), `<<GOTO_LABELS>>`, `$$STEP_LABELS$$`, preprocessor directives (`#include`, `#define`), comments (`{ }`, `/* */`, `//`, `(* *)`), and distinct coloring for declared constants/variables/user labels/subroutines.
- **Diagnostics / Linting (`HLBL001`–`HLBL016`)**: Unterminated comments/strings, missing `ENDSEQUENCE`, unmatched `IF`/`WHILE`/`FOR`/`REPEAT`/`SUBROUTINE`/`EXCEPTION`/`MONITOR`/`CASES` blocks, B0400DF reserved system variable redeclarations (`OP_ERR`, `STMNO`, `SUBRNO`, `SBXNO`, `STEPNO`), duplicate declarations, undefined `GOTO`/`CALL` targets, `EXITLOOP` outside loops, out-of-range block I/O parameters (`BI0025`, `RO0016`), Foxboro 12-char compound/block name checks, missing semicolons, `=` vs `:=` assignment warnings, and unused symbol hints.
- **IntelliSense & Hover Docs**: Context-aware autocomplete (`GOTO` labels, `CALL` subroutines, `:` data types/I/O params, keywords, built-ins, snippets) and rich B0400DF hover documentation including OM path breakdown and declaration lookups.
- **Go to Definition (`F12`), Document Outline, Folding Ranges, & Code Formatter**.
- **Built-in B0400DF Specification**: Complete specification in [docs/HLBL-SPECIFICATION.md](docs/HLBL-SPECIFICATION.md) and searchable live in the browser IDE.

## Repository Layout
```text
├── docs/HLBL-SPECIFICATION.md   # Authoritative Foxboro B0400DF/B0193AW spec & diagnostic catalog
├── examples/reactor_batch.s     # Sample Foxboro HLBL sequence
├── hlbl-core/                   # Rust language engine (compiles to native tests & WASM)
├── web/                         # Interactive Monaco browser IDE (Vite + TypeScript + WASM)
└── vscode-extension/            # VS Code extension wired to the same Rust WASM engine
```

## Build & Test

### 1. Test Rust Core & Build WASM Packages
```powershell
cd hlbl-core
cargo test
wasm-pack build --release --target web --out-dir ..\web\src\wasm
wasm-pack build --release --target nodejs --out-dir ..\vscode-extension\wasm-node
```

### 2. Run / Build Interactive Browser IDE
```powershell
cd web
npm install
npm run dev      # interactive local dev server
npm run build    # static production bundle in web/dist/
```

### 3. Build VS Code Extension
```powershell
cd vscode-extension
npm install
npm run compile
```
