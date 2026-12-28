import './styles.css';
import * as monaco from 'monaco-editor';
import editorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker';

import initWasm, {
  analyze_json,
  completions_json,
  definition_json,
  format_document,
  hover_json,
  spec_catalog_json,
  version,
} from './wasm/hlbl_core.js';

import {
  applyDiagnosticsToModel,
  HLBL_LANGUAGE_ID,
  HlblEngineApi,
  registerHlblLanguage,
  WasmAnalysisResult,
  WasmSymbol,
} from './hlblMonaco';
import { SAMPLES } from './samples';

// Configure Monaco web worker cleanly for Vite
(self as unknown as { MonacoEnvironment: { getWorker: () => Worker } }).MonacoEnvironment = {
  getWorker: () => new editorWorker(),
};

interface SpecEntry {
  name: string;
  category: string;
  signature: string;
  summary: string;
  example: string;
  note: string;
}

interface SpecCatalog {
  version: string;
  entries: SpecEntry[];
}

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

function shortTag(kind: string): string {
  switch (kind) {
    case 'sequence': return 'SEQ';
    case 'section': return 'SEC';
    case 'constant': return 'CST';
    case 'variable': return 'VAR';
    case 'userLabel': return 'LBL';
    case 'subroutine': return 'SUB';
    case 'parameter': return 'ARG';
    case 'stepLabel': return '$$';
    case 'statementLabel': return '<<';
    case 'exception': return 'EXC';
    case 'monitor': return 'MON';
    default: return 'SYM';
  }
}

async function bootstrap(): Promise<void> {
  await initWasm();

  const engineVersion = version();
  const wasmBadge = document.getElementById('wasm-badge')!;
  wasmBadge.textContent = `Rust/WASM Engine v${engineVersion} • B0400DF`;

  const engine: HlblEngineApi = {
    analyze: (src) => JSON.parse(analyze_json(src)) as WasmAnalysisResult,
    hover: (src, line, col) => JSON.parse(hover_json(src, line, col)),
    completions: (src, line, col) => JSON.parse(completions_json(src, line, col)),
    definition: (src, line, col) => JSON.parse(definition_json(src, line, col)),
    format: (src) => format_document(src),
  };

  registerHlblLanguage(engine);

  let currentFilename = SAMPLES[0].filename;
  const editorContainer = document.getElementById('editor-container')!;
  const editor = monaco.editor.create(editorContainer, {
    value: SAMPLES[0].code,
    language: HLBL_LANGUAGE_ID,
    theme: 'foxboro-dark',
    automaticLayout: true,
    fontSize: 13.5,
    fontFamily: "'Cascadia Code', 'Fira Code', Consolas, monospace",
    fontLigatures: true,
    minimap: { enabled: true },
    scrollBeyondLastLine: false,
    renderWhitespace: 'selection',
    'semanticHighlighting.enabled': true,
    tabSize: 4,
    insertSpaces: true,
    folding: true,
    quickSuggestions: true,
  });

  // Populate template picker
  const sampleSelect = document.getElementById('sample-select') as HTMLSelectElement;
  for (const s of SAMPLES) {
    const opt = document.createElement('option');
    opt.value = s.id;
    opt.textContent = s.label;
    sampleSelect.appendChild(opt);
  }

  const outlineTree = document.getElementById('outline-tree')!;
  const symbolCountEl = document.getElementById('symbol-count')!;
  const statsGrid = document.getElementById('stats-grid')!;
  const problemsList = document.getElementById('problems-list')!;
  const errCountEl = document.getElementById('err-count')!;
  const warnCountEl = document.getElementById('warn-count')!;
  const hintCountEl = document.getElementById('hint-count')!;
  const statusDiagEl = document.getElementById('status-diag')!;
  const statusFileEl = document.getElementById('status-file')!;
  const statusCursorEl = document.getElementById('status-cursor')!;

  const jumpTo = (line: number, col = 0) => {
    editor.revealLineInCenter(line + 1);
    editor.setPosition({ lineNumber: line + 1, column: col + 1 });
    editor.focus();
  };

  const collapsedNodes = new Set<string>();
  let lastSymbols: WasmSymbol[] = [];

  const renderOutline = (symbols: WasmSymbol[]) => {
    lastSymbols = symbols;
    outlineTree.innerHTML = '';
    let total = 0;

    const countAll = (nodes: WasmSymbol[]): number =>
      nodes.reduce((acc, n) => acc + 1 + countAll(n.children), 0);
    total = countAll(symbols);

    const addNode = (sym: WasmSymbol, depth: number, parentKey: string, siblingIdx: number) => {
      const hasChildren = sym.children.length > 0;
      const nodeKey = `${parentKey}/${sym.kind}:${sym.name}#${siblingIdx}`;
      const isCollapsed = hasChildren && collapsedNodes.has(nodeKey);

      const row = document.createElement('div');
      row.className = 'outline-item';
      row.style.paddingLeft = `${6 + depth * 12}px`;
      row.title = `${sym.name} (${sym.detail}) — Line ${sym.line + 1}`;

      const left = document.createElement('div');
      left.className = 'outline-left';

      if (hasChildren) {
        const toggleBtn = document.createElement('button');
        toggleBtn.type = 'button';
        toggleBtn.className = `outline-toggle${isCollapsed ? ' collapsed' : ''}`;
        toggleBtn.setAttribute('aria-expanded', String(!isCollapsed));
        toggleBtn.title = isCollapsed ? 'Expand' : 'Collapse';
        toggleBtn.textContent = '▾';
        toggleBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          if (collapsedNodes.has(nodeKey)) {
            collapsedNodes.delete(nodeKey);
          } else {
            collapsedNodes.add(nodeKey);
          }
          renderOutline(lastSymbols);
        });
        left.appendChild(toggleBtn);
      } else {
        const spacer = document.createElement('span');
        spacer.className = 'outline-spacer';
        left.appendChild(spacer);
      }

      const tag = document.createElement('span');
      tag.className = `sym-tag sym-${sym.kind}`;
      tag.textContent = shortTag(sym.kind);
      left.appendChild(tag);

      const nameEl = document.createElement('span');
      nameEl.className = 'outline-name';
      nameEl.textContent = sym.name;
      left.appendChild(nameEl);

      const detailEl = document.createElement('span');
      detailEl.className = 'outline-detail';
      detailEl.textContent = isCollapsed
        ? `${sym.children.length} item${sym.children.length === 1 ? '' : 's'}`
        : sym.detail;

      row.appendChild(left);
      row.appendChild(detailEl);

      row.addEventListener('click', () => jumpTo(sym.line, sym.startCol));
      if (hasChildren) {
        row.addEventListener('dblclick', (e) => {
          e.stopPropagation();
          if (collapsedNodes.has(nodeKey)) {
            collapsedNodes.delete(nodeKey);
          } else {
            collapsedNodes.add(nodeKey);
          }
          renderOutline(lastSymbols);
        });
      }

      outlineTree.appendChild(row);

      if (hasChildren && !isCollapsed) {
        sym.children.forEach((child, idx) => addNode(child, depth + 1, nodeKey, idx));
      }
    };

    symbols.forEach((s, idx) => addNode(s, 0, '', idx));
    symbolCountEl.textContent = String(total);
  };

  document.getElementById('btn-expand-all')!.addEventListener('click', () => {
    collapsedNodes.clear();
    renderOutline(lastSymbols);
  });

  document.getElementById('btn-collapse-all')!.addEventListener('click', () => {
    collapsedNodes.clear();
    const collectCollapsible = (nodes: WasmSymbol[], depth: number, parentKey: string) => {
      nodes.forEach((sym, idx) => {
        const nodeKey = `${parentKey}/${sym.kind}:${sym.name}#${idx}`;
        if (sym.children.length > 0) {
          if (depth >= 1) {
            collapsedNodes.add(nodeKey);
          }
          collectCollapsible(sym.children, depth + 1, nodeKey);
        }
      });
    };
    collectCollapsible(lastSymbols, 0, '');
    renderOutline(lastSymbols);
  });

  const renderAnalysis = (res: WasmAnalysisResult) => {
    const model = editor.getModel();
    if (model) {
      applyDiagnosticsToModel(model, res.diagnostics);
    }

    renderOutline(res.symbols);

    statsGrid.innerHTML = `
      <div class="stat-cell"><div class="stat-val">${res.stats.constants}</div><div class="stat-lbl">CONST</div></div>
      <div class="stat-cell"><div class="stat-val">${res.stats.variables}</div><div class="stat-lbl">VARS</div></div>
      <div class="stat-cell"><div class="stat-val">${res.stats.userLabels}</div><div class="stat-lbl">LABELS</div></div>
      <div class="stat-cell"><div class="stat-val">${res.stats.subroutines}</div><div class="stat-lbl">SUBS</div></div>
      <div class="stat-cell"><div class="stat-val">${res.stats.ioParameters}</div><div class="stat-lbl">I/O</div></div>
      <div class="stat-cell"><div class="stat-val">${res.stats.omReferences}</div><div class="stat-lbl">OM REF</div></div>
    `;

    const errors = res.diagnostics.filter((d) => d.severity === 'error').length;
    const warnings = res.diagnostics.filter((d) => d.severity === 'warning').length;
    const hints = res.diagnostics.filter((d) => d.severity === 'hint' || d.severity === 'info').length;

    errCountEl.textContent = `${errors} ${errors === 1 ? 'Error' : 'Errors'}`;
    warnCountEl.textContent = `${warnings} ${warnings === 1 ? 'Warning' : 'Warnings'}`;
    hintCountEl.textContent = `${hints} ${hints === 1 ? 'Hint' : 'Hints'}`;
    statusDiagEl.textContent =
      errors === 0 && warnings === 0
        ? 'No syntax errors'
        : `${errors} error(s), ${warnings} warning(s)`;

    problemsList.innerHTML = '';
    if (res.diagnostics.length === 0) {
      problemsList.innerHTML =
        '<div class="problems-empty">✓ Clean Foxboro HLBL — zero syntax errors or warnings detected.</div>';
    } else {
      for (const d of res.diagnostics) {
        const row = document.createElement('div');
        row.className = 'problem-row';
        row.innerHTML = `
          <span class="problem-sev sev-${d.severity}">${d.severity}</span>
          <span class="problem-code">${escapeHtml(d.code)}</span>
          <span class="problem-msg" title="${escapeHtml(d.message)}">${escapeHtml(d.message)}</span>
          <span class="problem-loc">Ln ${d.line + 1}, Col ${d.startCol + 1}</span>
        `;
        row.addEventListener('click', () => jumpTo(d.line, d.startCol));
        problemsList.appendChild(row);
      }
    }
  };

  let debounceTimer: number | undefined;
  const runAnalysis = () => {
    const res = engine.analyze(editor.getValue());
    renderAnalysis(res);
  };

  runAnalysis();

  editor.onDidChangeModelContent(() => {
    window.clearTimeout(debounceTimer);
    debounceTimer = window.setTimeout(runAnalysis, 90);
  });

  editor.onDidChangeCursorPosition((e) => {
    statusCursorEl.textContent = `Ln ${e.position.lineNumber}, Col ${e.position.column}`;
  });

  // Template switch
  sampleSelect.addEventListener('change', () => {
    const selected = SAMPLES.find((s) => s.id === sampleSelect.value);
    if (!selected) return;
    collapsedNodes.clear();
    currentFilename = selected.filename;
    statusFileEl.textContent = currentFilename;
    editor.setValue(selected.code);
    runAnalysis();
  });

  // Open local .s / .hlbl file
  const fileInput = document.getElementById('file-input') as HTMLInputElement;
  document.getElementById('btn-open')!.addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', async () => {
    const file = fileInput.files?.[0];
    if (!file) return;
    currentFilename = file.name;
    statusFileEl.textContent = currentFilename;
    editor.setValue(await file.text());
    runAnalysis();
    fileInput.value = '';
  });

  // Format document
  document.getElementById('btn-format')!.addEventListener('click', () => {
    const formatted = engine.format(editor.getValue());
    editor.setValue(formatted);
    runAnalysis();
  });

  // Download .s file
  document.getElementById('btn-download')!.addEventListener('click', () => {
    const blob = new Blob([editor.getValue()], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = currentFilename;
    a.click();
    URL.revokeObjectURL(url);
  });

  // Theme toggle
  const themeBtn = document.getElementById('btn-theme')!;
  let dark = true;
  themeBtn.addEventListener('click', () => {
    dark = !dark;
    document.documentElement.setAttribute('data-theme', dark ? 'dark' : 'light');
    monaco.editor.setTheme(dark ? 'foxboro-dark' : 'foxboro-light');
    themeBtn.textContent = dark ? 'Light' : 'Dark';
  });

  // Searchable B0400DF Reference Drawer (powered straight from Rust WASM!)
  const specDrawer = document.getElementById('spec-drawer')!;
  const specSearch = document.getElementById('spec-search') as HTMLInputElement;
  const specList = document.getElementById('spec-list')!;
  const catalog = JSON.parse(spec_catalog_json()) as SpecCatalog;

  const renderSpec = (query: string) => {
    const q = query.trim().toLowerCase();
    const matches = catalog.entries.filter(
      (e) =>
        !q ||
        e.name.toLowerCase().includes(q) ||
        e.category.toLowerCase().includes(q) ||
        e.summary.toLowerCase().includes(q)
    );
    specList.innerHTML = '';
    for (const entry of matches) {
      const card = document.createElement('div');
      card.className = 'spec-card';
      card.innerHTML = `
        <div class="spec-card-head">
          <span class="spec-card-name">${escapeHtml(entry.name)}</span>
          <span class="spec-card-cat">${escapeHtml(entry.category)}</span>
        </div>
        <div class="spec-card-sig">${escapeHtml(entry.signature)}</div>
        <div class="spec-card-summary">${escapeHtml(entry.summary)}</div>
        ${entry.note ? `<div class="spec-card-note">${escapeHtml(entry.note)}</div>` : ''}
      `;
      specList.appendChild(card);
    }
  };

  renderSpec('');
  specSearch.addEventListener('input', () => renderSpec(specSearch.value));

  document.getElementById('btn-spec')!.addEventListener('click', () => {
    specDrawer.classList.toggle('hidden');
  });
  document.getElementById('btn-close-spec')!.addEventListener('click', () => {
    specDrawer.classList.add('hidden');
  });
}

bootstrap().catch((err) => {
  const badge = document.getElementById('wasm-badge');
  if (badge) badge.textContent = `WASM Error: ${String(err)}`;
  console.error(err);
});
