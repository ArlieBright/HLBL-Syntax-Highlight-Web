import * as monaco from 'monaco-editor';

export interface WasmDiagnostic {
  code: string;
  severity: 'error' | 'warning' | 'info' | 'hint';
  message: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

export interface WasmSymbol {
  name: string;
  detail: string;
  kind: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
  children: WasmSymbol[];
}

export interface WasmFoldingRange {
  startLine: number;
  endLine: number;
  kind: string;
}

export interface WasmSemanticToken {
  line: number;
  startCol: number;
  length: number;
  tokenType: string;
}

export interface WasmStats {
  lines: number;
  constants: number;
  variables: number;
  userLabels: number;
  subroutines: number;
  stepLabels: number;
  statementLabels: number;
  omReferences: number;
  ioParameters: number;
  errors: number;
  warnings: number;
}

export interface WasmAnalysisResult {
  diagnostics: WasmDiagnostic[];
  symbols: WasmSymbol[];
  foldingRanges: WasmFoldingRange[];
  semanticTokens: WasmSemanticToken[];
  stats: WasmStats;
}

export interface WasmHoverInfo {
  title: string;
  category: string;
  markdown: string;
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

export interface WasmCompletionItem {
  label: string;
  kind: string;
  detail: string;
  documentation: string;
  insertText: string;
  isSnippet: boolean;
}

export interface WasmLocationRange {
  line: number;
  startCol: number;
  endLine: number;
  endCol: number;
}

export interface HlblEngineApi {
  analyze: (source: string) => WasmAnalysisResult;
  hover: (source: string, line: number, col: number) => WasmHoverInfo | null;
  completions: (source: string, line: number, col: number) => WasmCompletionItem[];
  definition: (source: string, line: number, col: number) => WasmLocationRange | null;
  format: (source: string) => string;
}

export const HLBL_LANGUAGE_ID = 'hlbl';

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

const TOKEN_TYPE_INDEX = new Map(SEMANTIC_TOKEN_TYPES.map((t, idx) => [t, idx]));

export function registerHlblLanguage(engine: HlblEngineApi): void {
  monaco.languages.register({
    id: HLBL_LANGUAGE_ID,
    extensions: ['.s', '.hlbl', '.seq', '.i'],
    aliases: ['Foxboro HLBL', 'HLBL', 'hlbl'],
  });

  // Language configuration (comments, brackets, auto-closing pairs)
  monaco.languages.setLanguageConfiguration(HLBL_LANGUAGE_ID, {
    comments: {
      lineComment: '//',
      blockComment: ['{', '}'],
    },
    brackets: [
      ['{', '}'],
      ['[', ']'],
      ['(', ')'],
      ['<<', '>>'],
      ['$$', '$$'],
    ],
    autoClosingPairs: [
      { open: '{', close: '}' },
      { open: '/*', close: '*/' },
      { open: '(*', close: '*)' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"', notIn: ['string'] },
      { open: "'", close: "'", notIn: ['string'] },
      { open: '<<', close: '>>' },
      { open: '$$', close: '$$' },
    ],
    surroundingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
  });

  // Monarch tokenizer for instant base + multiline syntax highlighting
  monaco.languages.setMonarchTokensProvider(HLBL_LANGUAGE_ID, {
    ignoreCase: true,
    defaultToken: '',
    headers: [
      'INDEPENDENT_SEQUENCE',
      'DEPENDENT_SEQUENCE',
      'EXCEPTION_SEQUENCE',
      'MONITOR_SEQUENCE',
      'ENDSEQUENCE',
    ],
    sections: [
      'CONSTANTS',
      'VARIABLES',
      'USER_LABELS',
      'SUBROUTINES',
      'STATEMENTS',
      'CONST',
      'VAR',
      'BEGIN',
    ],
    controls: [
      'IF', 'THEN', 'ELSEIF', 'ELSE', 'ENDIF', 'END_IF',
      'WHILE', 'DO', 'ENDWHILE', 'END_WHILE',
      'FOR', 'TO', 'DOWNTO', 'ENDFOR', 'END_FOR',
      'REPEAT', 'UNTIL',
      'CASES', 'WHEN', 'ENDCASE', 'END_CASE',
      'SUBROUTINE', 'ENDSUBROUTINE', 'END_SUBROUTINE',
      'EXCEPTION', 'BLOCK_EXCEPTION', 'ENDEXCEPTION', 'END_EXCEPTION',
      'MONITOR', 'ENDMONITOR', 'END_MONITOR',
      'GOTO', 'CALL', 'EXIT', 'EXITLOOP', 'ABORT', 'RETRY', 'RETURN',
    ],
    commands: [
      'WAIT', 'AFTER', 'ACTIVATE', 'DEACTIVATE',
      'START_TIMER', 'STOP_TIMER', 'RESET_TIMER',
      'SENDMSG', 'SENDCONF', 'SET_SBXS',
      'DISABLE', 'ENABLE', 'ON', 'OFF',
      'SECURED',
      'SET_ARRAY', 'MULT_ARRAY',
    ],
    types: [
      'B', 'I', 'R', 'S', 'S6', 'S12', 'S80',
      'BOOLEAN', 'INTEGER', 'LONG', 'REAL', 'STRING', 'ARRAY', 'OF',
    ],
    builtins: [
      'ABS', 'SQRT', 'ROUND', 'TRUNC', 'ORD', 'BIT_PATTERN',
      'SUM_ARRAY', 'BAD', 'ACTIVE', 'INACTIVE', 'ALREADY',
    ],
    sysvars: [
      'OP_ERR', 'STMNO', 'BLOCK_STMNO', 'SUBRNO', 'SUBR_LEVEL',
      'SBXNO', 'STEPNO', 'ACTCASES', 'TIMER', 'COMPOUND_NAME', 'BLOCK_NAME',
    ],
    wordOperators: ['AND', 'OR', 'XOR', 'NOT', 'DIV', 'MOD'],
    booleans: ['TRUE', 'FALSE'],
    tokenizer: {
      root: [
        [/#[^\r\n]*/, 'macro'],
        [/\/\/.*$/, 'comment'],
        [/\{/, 'comment', '@curlyComment'],
        [/\/\*/, 'comment', '@slashComment'],
        [/\(\*/, 'comment', '@pascalComment'],
        [/<<[^>\r\n]+>>/, 'label'],
        [/\$\$[^$\r\n]+\$\$/, 'stepLabel'],
        [/"([^"\\]|\\.)*"/, 'string'],
        [/'([^'\\]|\\.)*'/, 'string'],
        [/::[A-Za-z0-9_]+(?:[.:][A-Za-z0-9_-]+)*/, 'omReference'],
        [/:[A-Za-z0-9_]+(?:[.:][A-Za-z0-9_-]+)+/, 'omReference'],
        [/\b(?:BI|BO|BA|RI|RO|RA|II|IO|IA|SN)\d{4}\b/, 'ioParam'],
        [/\b\d+(\.\d+)?([eE][+-]?\d+)?\b/, 'number'],
        [/:=|<>|<=|>=|\*\*|[=<>+\-*/^]/, 'operator'],
        [/[A-Za-z_][A-Za-z0-9_]*/, {
          cases: {
            '@headers': 'keyword',
            '@sections': 'section',
            '@controls': 'control',
            '@commands': 'command',
            '@types': 'type',
            '@builtins': 'function',
            '@sysvars': 'systemVar',
            '@wordOperators': 'operator',
            '@booleans': 'boolean',
            '@default': 'identifier',
          },
        }],
        [/[;:,.\[\]()]/, 'punctuation'],
      ],
      curlyComment: [
        [/[^}]+/, 'comment'],
        [/\}/, 'comment', '@pop'],
      ],
      slashComment: [
        [/[^/*]+/, 'comment'],
        [/\*\//, 'comment', '@pop'],
        [/[/*]/, 'comment'],
      ],
      pascalComment: [
        [/[^(*]+/, 'comment'],
        [/\*\)/, 'comment', '@pop'],
        [/[(*]/, 'comment'],
      ],
    },
  });

  // Custom Dark & Light themes for Foxboro HLBL
  monaco.editor.defineTheme('foxboro-dark', {
    base: 'vs-dark',
    inherit: true,
    rules: [
      { token: 'comment', foreground: '6b7b95', fontStyle: 'italic' },
      { token: 'macro', foreground: 'f472b6', fontStyle: 'bold' },
      { token: 'keyword', foreground: 'c084fc', fontStyle: 'bold' },
      { token: 'section', foreground: 'a78bfa', fontStyle: 'bold' },
      { token: 'control', foreground: 'fb923c', fontStyle: 'bold' },
      { token: 'command', foreground: '38bdf8', fontStyle: 'bold' },
      { token: 'type', foreground: '2dd4bf' },
      { token: 'function', foreground: 'facc15' },
      { token: 'systemVar', foreground: 'f87171', fontStyle: 'bold' },
      { token: 'boolean', foreground: 'fb7185', fontStyle: 'bold' },
      { token: 'label', foreground: 'f472b6', fontStyle: 'bold' },
      { token: 'stepLabel', foreground: 'fbbf24', fontStyle: 'bold' },
      { token: 'omReference', foreground: '38bdf8', fontStyle: 'underline' },
      { token: 'ioParam', foreground: '34d399', fontStyle: 'bold' },
      { token: 'constant', foreground: '93c5fd' },
      { token: 'variable', foreground: 'e2e8f0' },
      { token: 'userLabel', foreground: '6ee7b7' },
      { token: 'subroutine', foreground: 'fdba74', fontStyle: 'bold' },
      { token: 'parameter', foreground: 'cbd5e1', fontStyle: 'italic' },
      { token: 'string', foreground: '86efac' },
      { token: 'number', foreground: 'fca5a5' },
      { token: 'operator', foreground: '94a3b8' },
    ],
    colors: {
      'editor.background': '#0d1117',
      'editor.lineHighlightBackground': '#161e2b',
      'editorLineNumber.foreground': '#475569',
      'editorLineNumber.activeForeground': '#38bdf8',
      'editorGutter.background': '#0d1117',
    },
  });

  monaco.editor.defineTheme('foxboro-light', {
    base: 'vs',
    inherit: true,
    rules: [
      { token: 'comment', foreground: '64748b', fontStyle: 'italic' },
      { token: 'macro', foreground: 'be185d', fontStyle: 'bold' },
      { token: 'keyword', foreground: '7c3aed', fontStyle: 'bold' },
      { token: 'section', foreground: '6d28d9', fontStyle: 'bold' },
      { token: 'control', foreground: 'c2410c', fontStyle: 'bold' },
      { token: 'command', foreground: '0369a1', fontStyle: 'bold' },
      { token: 'type', foreground: '0f766e' },
      { token: 'function', foreground: 'a16207' },
      { token: 'systemVar', foreground: 'b91c1c', fontStyle: 'bold' },
      { token: 'boolean', foreground: 'be123c', fontStyle: 'bold' },
      { token: 'label', foreground: 'db2777', fontStyle: 'bold' },
      { token: 'stepLabel', foreground: 'b45309', fontStyle: 'bold' },
      { token: 'omReference', foreground: '0284c7', fontStyle: 'underline' },
      { token: 'ioParam', foreground: '047857', fontStyle: 'bold' },
      { token: 'constant', foreground: '1d4ed8' },
      { token: 'variable', foreground: '1e293b' },
      { token: 'userLabel', foreground: '059669' },
      { token: 'subroutine', foreground: 'ea580c', fontStyle: 'bold' },
      { token: 'parameter', foreground: '475569', fontStyle: 'italic' },
      { token: 'string', foreground: '15803d' },
      { token: 'number', foreground: 'b91c1c' },
      { token: 'operator', foreground: '475569' },
    ],
    colors: {
      'editor.background': '#ffffff',
      'editor.lineHighlightBackground': '#f1f5f9',
      'editorLineNumber.foreground': '#94a3b8',
      'editorLineNumber.activeForeground': '#0284c7',
    },
  });

  // Semantic Tokens Provider (Rust WASM)
  monaco.languages.registerDocumentSemanticTokensProvider(HLBL_LANGUAGE_ID, {
    getLegend: () => ({
      tokenTypes: SEMANTIC_TOKEN_TYPES,
      tokenModifiers: [],
    }),
    provideDocumentSemanticTokens: (model) => {
      const analysis = engine.analyze(model.getValue());
      const data: number[] = [];
      let prevLine = 0;
      let prevCol = 0;

      for (const tok of analysis.semanticTokens) {
        const typeIdx = TOKEN_TYPE_INDEX.get(tok.tokenType);
        if (typeIdx === undefined) continue;
        const deltaLine = tok.line - prevLine;
        const deltaCol = deltaLine === 0 ? tok.startCol - prevCol : tok.startCol;
        if (deltaLine < 0 || deltaCol < 0) continue;
        data.push(deltaLine, deltaCol, tok.length, typeIdx, 0);
        prevLine = tok.line;
        prevCol = tok.startCol;
      }

      return { data: new Uint32Array(data) };
    },
    releaseDocumentSemanticTokens: () => {},
  });

  // Hover Provider (Rust WASM)
  monaco.languages.registerHoverProvider(HLBL_LANGUAGE_ID, {
    provideHover: (model, position) => {
      const info = engine.hover(model.getValue(), position.lineNumber - 1, position.column - 1);
      if (!info) return null;
      return {
        range: new monaco.Range(
          info.line + 1,
          info.startCol + 1,
          info.endLine + 1,
          info.endCol + 1
        ),
        contents: [
          { value: `**${info.title}** — *${info.category}*` },
          { value: info.markdown },
        ],
      };
    },
  });

  // Completion Provider (Rust WASM)
  monaco.languages.registerCompletionItemProvider(HLBL_LANGUAGE_ID, {
    triggerCharacters: [' ', ':', '.', '<', '$'],
    provideCompletionItems: (model, position) => {
      const word = model.getWordUntilPosition(position);
      const range = new monaco.Range(
        position.lineNumber,
        word.startColumn,
        position.lineNumber,
        word.endColumn
      );
      const items = engine.completions(
        model.getValue(),
        position.lineNumber - 1,
        position.column - 1
      );
      return {
        suggestions: items.map((item) => ({
          label: item.label,
          kind: mapCompletionKind(item.kind),
          detail: item.detail,
          documentation: item.documentation,
          insertText: item.insertText,
          insertTextRules: item.isSnippet
            ? monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet
            : undefined,
          range,
        })),
      };
    },
  });

  // Go to Definition Provider (Rust WASM)
  monaco.languages.registerDefinitionProvider(HLBL_LANGUAGE_ID, {
    provideDefinition: (model, position) => {
      const loc = engine.definition(
        model.getValue(),
        position.lineNumber - 1,
        position.column - 1
      );
      if (!loc) return null;
      return {
        uri: model.uri,
        range: new monaco.Range(
          loc.line + 1,
          loc.startCol + 1,
          loc.endLine + 1,
          loc.endCol + 1
        ),
      };
    },
  });

  // Folding Range Provider (Rust WASM)
  monaco.languages.registerFoldingRangeProvider(HLBL_LANGUAGE_ID, {
    provideFoldingRanges: (model) => {
      const analysis = engine.analyze(model.getValue());
      return analysis.foldingRanges.map((fr) => ({
        start: fr.startLine + 1,
        end: fr.endLine + 1,
        kind:
          fr.kind === 'comment'
            ? monaco.languages.FoldingRangeKind.Comment
            : monaco.languages.FoldingRangeKind.Region,
      }));
    },
  });

  // Document Formatting Provider (Rust WASM)
  monaco.languages.registerDocumentFormattingEditProvider(HLBL_LANGUAGE_ID, {
    provideDocumentFormattingEdits: (model) => {
      const formatted = engine.format(model.getValue());
      return [
        {
          range: model.getFullModelRange(),
          text: formatted,
        },
      ];
    },
  });
}

function mapCompletionKind(kind: string): monaco.languages.CompletionItemKind {
  switch (kind) {
    case 'snippet':
      return monaco.languages.CompletionItemKind.Snippet;
    case 'function':
      return monaco.languages.CompletionItemKind.Function;
    case 'constant':
      return monaco.languages.CompletionItemKind.Constant;
    case 'variable':
      return monaco.languages.CompletionItemKind.Variable;
    case 'property':
      return monaco.languages.CompletionItemKind.Property;
    case 'type':
      return monaco.languages.CompletionItemKind.TypeParameter;
    case 'operator':
      return monaco.languages.CompletionItemKind.Operator;
    case 'label':
      return monaco.languages.CompletionItemKind.Reference;
    default:
      return monaco.languages.CompletionItemKind.Keyword;
  }
}

export function applyDiagnosticsToModel(
  model: monaco.editor.ITextModel,
  diagnostics: WasmDiagnostic[]
): void {
  const markers: monaco.editor.IMarkerData[] = diagnostics.map((d) => ({
    code: d.code,
    message: `[${d.code}] ${d.message}`,
    severity:
      d.severity === 'error'
        ? monaco.MarkerSeverity.Error
        : d.severity === 'warning'
        ? monaco.MarkerSeverity.Warning
        : d.severity === 'info'
        ? monaco.MarkerSeverity.Info
        : monaco.MarkerSeverity.Hint,
    startLineNumber: d.line + 1,
    startColumn: d.startCol + 1,
    endLineNumber: d.endLine + 1,
    endColumn: Math.max(d.endCol + 1, d.startCol + 2),
  }));
  monaco.editor.setModelMarkers(model, 'hlbl-wasm', markers);
}
