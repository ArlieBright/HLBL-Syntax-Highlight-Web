import * as vscode from 'vscode';
import * as path from 'path';

interface WasmApi {
  analyze_json(source: string): string;
  hover_json(source: string, line: number, col: number): string;
  completions_json(source: string, line: number, col: number): string;
  definition_json(source: string, line: number, col: number): string;
  format_document(source: string): string;
  version(): string;
}

interface WasmDiagnostic {
  code: string;
  severity: 'error' | 'warning' | 'info' | 'hint';
  message: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

interface WasmSymbol {
  name: string;
  detail: string;
  kind: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
  children: WasmSymbol[];
}

interface WasmFoldingRange {
  startLine: number;
  endLine: number;
  kind: string;
}

interface WasmSemanticToken {
  line: number;
  startCol: number;
  length: number;
  tokenType: string;
}

interface WasmAnalysisResult {
  diagnostics: WasmDiagnostic[];
  symbols: WasmSymbol[];
  foldingRanges: WasmFoldingRange[];
  semanticTokens: WasmSemanticToken[];
}

interface WasmHoverInfo {
  title: string;
  category: string;
  markdown: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

interface WasmCompletionItem {
  label: string;
  kind: string;
  detail: string;
  documentation: string;
  insertText: string;
  isSnippet: boolean;
}

interface WasmLocationRange {
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

const HLBL_SELECTOR: vscode.DocumentSelector = { language: 'hlbl' };

const SEMANTIC_TOKEN_TYPES = [
  'comment',
  'string',
  'macro',
  'label',
  'stepLabel',
  'omReference',
  'ioParam',
  'number',
  'keyword',
  'section',
  'control',
  'command',
  'type',
  'function',
  'systemVar',
  'boolean',
  'operator',
  'punctuation',
  'constant',
  'variable',
  'userLabel',
  'subroutine',
  'parameter',
  'identifier',
];

const LEGEND = new vscode.SemanticTokensLegend(SEMANTIC_TOKEN_TYPES, []);
const TOKEN_TYPE_MAP = new Map(SEMANTIC_TOKEN_TYPES.map((t, i) => [t, i]));

function loadWasmEngine(extensionPath: string): WasmApi {
  const wasmModulePath = path.join(extensionPath, 'wasm-node', 'hlbl_core.js');
  // eslint-disable-next-line @typescript-eslint/no-var-requires
  return require(wasmModulePath) as WasmApi;
}

function mapSeverity(sev: WasmDiagnostic['severity']): vscode.DiagnosticSeverity {
  switch (sev) {
    case 'error': return vscode.DiagnosticSeverity.Error;
    case 'warning': return vscode.DiagnosticSeverity.Warning;
    case 'info': return vscode.DiagnosticSeverity.Information;
    default: return vscode.DiagnosticSeverity.Hint;
  }
}

function mapSymbolKind(kind: string): vscode.SymbolKind {
  switch (kind) {
    case 'sequence': return vscode.SymbolKind.Module;
    case 'section': return vscode.SymbolKind.Namespace;
    case 'constant': return vscode.SymbolKind.Constant;
    case 'variable': return vscode.SymbolKind.Variable;
    case 'userLabel': return vscode.SymbolKind.Property;
    case 'subroutine': return vscode.SymbolKind.Function;
    case 'parameter': return vscode.SymbolKind.TypeParameter;
    case 'stepLabel': return vscode.SymbolKind.Key;
    case 'statementLabel': return vscode.SymbolKind.EnumMember;
    case 'exception': return vscode.SymbolKind.Event;
    case 'monitor': return vscode.SymbolKind.Interface;
    default: return vscode.SymbolKind.Variable;
  }
}

function toVsSymbol(sym: WasmSymbol): vscode.DocumentSymbol {
  const range = new vscode.Range(sym.line, sym.startCol, Math.max(sym.endLine, sym.line), sym.endCol);
  const selRange = new vscode.Range(sym.line, sym.startCol, sym.line, Math.max(sym.endCol, sym.startCol + 1));
  const vsSym = new vscode.DocumentSymbol(
    sym.name,
    sym.detail,
    mapSymbolKind(sym.kind),
    range,
    selRange
  );
  vsSym.children = sym.children.map(toVsSymbol);
  return vsSym;
}

function mapCompletionKind(kind: string): vscode.CompletionItemKind {
  switch (kind) {
    case 'snippet': return vscode.CompletionItemKind.Snippet;
    case 'function': return vscode.CompletionItemKind.Function;
    case 'constant': return vscode.CompletionItemKind.Constant;
    case 'variable': return vscode.CompletionItemKind.Variable;
    case 'property': return vscode.CompletionItemKind.Property;
    case 'type': return vscode.CompletionItemKind.TypeParameter;
    case 'operator': return vscode.CompletionItemKind.Operator;
    case 'label': return vscode.CompletionItemKind.Reference;
    default: return vscode.CompletionItemKind.Keyword;
  }
}

export function activate(context: vscode.ExtensionContext): void {
  const wasm = loadWasmEngine(context.extensionPath);
  const diagCollection = vscode.languages.createDiagnosticCollection('hlbl');
  context.subscriptions.push(diagCollection);

  const refreshDiagnostics = (doc: vscode.TextDocument) => {
    if (doc.languageId !== 'hlbl') return;
    const res = JSON.parse(wasm.analyze_json(doc.getText())) as WasmAnalysisResult;
    const vsDiags = res.diagnostics.map((d) => {
      const range = new vscode.Range(
        d.line,
        d.startCol,
        d.endLine,
        Math.max(d.endCol, d.startCol + 1)
      );
      const diag = new vscode.Diagnostic(range, d.message, mapSeverity(d.severity));
      diag.code = d.code;
      diag.source = 'foxboro-hlbl';
      return diag;
    });
    diagCollection.set(doc.uri, vsDiags);
  };

  for (const doc of vscode.workspace.textDocuments) {
    refreshDiagnostics(doc);
  }

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument(refreshDiagnostics),
    vscode.workspace.onDidChangeTextDocument((e) => refreshDiagnostics(e.document)),
    vscode.workspace.onDidCloseTextDocument((doc) => diagCollection.delete(doc.uri))
  );

  // Hover provider
  context.subscriptions.push(
    vscode.languages.registerHoverProvider(HLBL_SELECTOR, {
      provideHover(document, position) {
        const info = JSON.parse(
          wasm.hover_json(document.getText(), position.line, position.character)
        ) as WasmHoverInfo | null;
        if (!info) return null;
        const md = new vscode.MarkdownString(`**${info.title}** — *${info.category}*\n\n${info.markdown}`);
        const range = new vscode.Range(info.line, info.startCol, info.endLine, info.endCol);
        return new vscode.Hover(md, range);
      },
    })
  );

  // Completion provider
  context.subscriptions.push(
    vscode.languages.registerCompletionItemProvider(
      HLBL_SELECTOR,
      {
        provideCompletionItems(document, position) {
          const items = JSON.parse(
            wasm.completions_json(document.getText(), position.line, position.character)
          ) as WasmCompletionItem[];
          return items.map((item) => {
            const ci = new vscode.CompletionItem(item.label, mapCompletionKind(item.kind));
            ci.detail = item.detail;
            ci.documentation = new vscode.MarkdownString(item.documentation);
            ci.insertText = item.isSnippet
              ? new vscode.SnippetString(item.insertText)
              : item.insertText;
            return ci;
          });
        },
      },
      ' ',
      ':',
      '.',
      '<',
      '$'
    )
  );

  // Go to Definition provider
  context.subscriptions.push(
    vscode.languages.registerDefinitionProvider(HLBL_SELECTOR, {
      provideDefinition(document, position) {
        const loc = JSON.parse(
          wasm.definition_json(document.getText(), position.line, position.character)
        ) as WasmLocationRange | null;
        if (!loc) return null;
        return new vscode.Location(
          document.uri,
          new vscode.Range(loc.line, loc.startCol, loc.endLine, loc.endCol)
        );
      },
    })
  );

  // Document Symbol (Outline) provider
  context.subscriptions.push(
    vscode.languages.registerDocumentSymbolProvider(HLBL_SELECTOR, {
      provideDocumentSymbols(document) {
        const res = JSON.parse(wasm.analyze_json(document.getText())) as WasmAnalysisResult;
        return res.symbols.map(toVsSymbol);
      },
    })
  );

  // Folding Range provider
  context.subscriptions.push(
    vscode.languages.registerFoldingRangeProvider(HLBL_SELECTOR, {
      provideFoldingRanges(document) {
        const res = JSON.parse(wasm.analyze_json(document.getText())) as WasmAnalysisResult;
        return res.foldingRanges.map(
          (fr) =>
            new vscode.FoldingRange(
              fr.startLine,
              fr.endLine,
              fr.kind === 'comment'
                ? vscode.FoldingRangeKind.Comment
                : vscode.FoldingRangeKind.Region
            )
        );
      },
    })
  );

  // Semantic Tokens provider
  context.subscriptions.push(
    vscode.languages.registerDocumentSemanticTokensProvider(
      HLBL_SELECTOR,
      {
        provideDocumentSemanticTokens(document) {
          const res = JSON.parse(wasm.analyze_json(document.getText())) as WasmAnalysisResult;
          const builder = new vscode.SemanticTokensBuilder(LEGEND);
          for (const tok of res.semanticTokens) {
            const idx = TOKEN_TYPE_MAP.get(tok.tokenType);
            if (idx === undefined) continue;
            builder.push(tok.line, tok.startCol, tok.length, idx, 0);
          }
          return builder.build();
        },
      },
      LEGEND
    )
  );

  // Document Formatting provider
  context.subscriptions.push(
    vscode.languages.registerDocumentFormattingEditProvider(HLBL_SELECTOR, {
      provideDocumentFormattingEdits(document) {
        const formatted = wasm.format_document(document.getText());
        const lastLine = document.lineAt(document.lineCount - 1);
        const fullRange = new vscode.Range(0, 0, lastLine.lineNumber, lastLine.text.length);
        return [vscode.TextEdit.replace(fullRange, formatted)];
      },
    })
  );
}

export function deactivate(): void {}
