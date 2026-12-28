use serde::Serialize;
use crate::spec::parse_io_param;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenKind {
    Comment,
    String,
    Preprocessor,
    StatementLabel,
    StepLabel,
    OmReference,
    IoParam,
    Number,
    KeywordHeader,
    KeywordSection,
    KeywordControl,
    KeywordCommand,
    KeywordType,
    KeywordBuiltin,
    KeywordSystemVar,
    KeywordOperator,
    BooleanLiteral,
    Identifier,
    Operator,
    Punctuation,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub upper: String,
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LexDiagnostic {
    pub code: &'static str,
    pub message: String,
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

pub struct LexResult {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<LexDiagnostic>,
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_om_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == '.' || c == '-'
}

fn classify_word(upper: &str) -> TokenKind {
    match upper {
        "INDEPENDENT_SEQUENCE"
        | "DEPENDENT_SEQUENCE"
        | "EXCEPTION_SEQUENCE"
        | "MONITOR_SEQUENCE"
        | "ENDSEQUENCE" => TokenKind::KeywordHeader,

        "CONSTANTS" | "VARIABLES" | "USER_LABELS" | "SUBROUTINES" | "STATEMENTS"
        | "CONST" | "VAR" | "BEGIN" => TokenKind::KeywordSection,

        "IF" | "THEN" | "ELSEIF" | "ELSE" | "ENDIF" | "END_IF"
        | "WHILE" | "DO" | "ENDWHILE" | "END_WHILE"
        | "FOR" | "TO" | "DOWNTO" | "ENDFOR" | "END_FOR"
        | "REPEAT" | "UNTIL"
        | "CASES" | "WHEN" | "ENDCASE" | "END_CASE"
        | "SUBROUTINE" | "ENDSUBROUTINE" | "END_SUBROUTINE"
        | "EXCEPTION" | "BLOCK_EXCEPTION" | "ENDEXCEPTION" | "END_EXCEPTION"
        | "MONITOR" | "ENDMONITOR" | "END_MONITOR"
        | "GOTO" | "CALL" | "EXIT" | "EXITLOOP" | "ABORT" | "RETRY" | "RETURN" => {
            TokenKind::KeywordControl
        }

        "WAIT" | "AFTER" | "ACTIVATE" | "DEACTIVATE"
        | "START_TIMER" | "STOP_TIMER" | "RESET_TIMER"
        | "SENDMSG" | "SENDCONF" | "SET_SBXS"
        | "DISABLE" | "ENABLE" | "ON" | "OFF"
        | "SECURED"
        | "SET_ARRAY" | "MULT_ARRAY" => TokenKind::KeywordCommand,

        "B" | "I" | "R" | "S" | "S6" | "S12" | "S80"
        | "BOOLEAN" | "INTEGER" | "LONG" | "REAL" | "STRING" | "ARRAY" | "OF" => {
            TokenKind::KeywordType
        }

        "ABS" | "SQRT" | "ROUND" | "TRUNC" | "ORD" | "BIT_PATTERN"
        | "SUM_ARRAY" | "BAD" | "ACTIVE" | "INACTIVE" | "ALREADY" => {
            TokenKind::KeywordBuiltin
        }

        "OP_ERR" | "STMNO" | "BLOCK_STMNO" | "SUBRNO" | "SUBR_LEVEL"
        | "SBXNO" | "STEPNO" | "ACTCASES" | "TIMER" | "COMPOUND_NAME" | "BLOCK_NAME" => {
            TokenKind::KeywordSystemVar
        }

        "AND" | "OR" | "XOR" | "NOT" | "DIV" | "MOD" => TokenKind::KeywordOperator,

        "TRUE" | "FALSE" => TokenKind::BooleanLiteral,

        _ => {
            if parse_io_param(upper).is_some() {
                TokenKind::IoParam
            } else {
                TokenKind::Identifier
            }
        }
    }
}

pub fn lex(source: &str) -> LexResult {
    let chars: Vec<char> = source.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut line = 0u32;
    let mut col = 0u32; // UTF-16 column offset for Monaco & VS Code

    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();

    let advance = |idx: &mut usize, ln: &mut u32, cl: &mut u32| -> char {
        let ch = chars[*idx];
        *idx += 1;
        if ch == '\n' {
            *ln += 1;
            *cl = 0;
        } else {
            *cl += ch.len_utf16() as u32;
        }
        ch
    };

    while i < len {
        let ch = chars[i];

        // Whitespace
        if ch.is_whitespace() {
            advance(&mut i, &mut line, &mut col);
            continue;
        }

        let start_line = line;
        let start_col = col;

        // Preprocessor directive (#include, #define, etc.)
        if ch == '#' {
            let mut text = String::new();
            while i < len && chars[i] != '\n' && chars[i] != '\r' {
                text.push(advance(&mut i, &mut line, &mut col));
            }
            let upper = text.to_ascii_uppercase();
            tokens.push(Token {
                kind: TokenKind::Preprocessor,
                text,
                upper,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Single-line comment //
        if ch == '/' && i + 1 < len && chars[i + 1] == '/' {
            let mut text = String::new();
            while i < len && chars[i] != '\n' && chars[i] != '\r' {
                text.push(advance(&mut i, &mut line, &mut col));
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                upper: String::new(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Block comment /* ... */
        if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            text.push(advance(&mut i, &mut line, &mut col));
            let mut closed = false;
            while i < len {
                if chars[i] == '*' && i + 1 < len && chars[i + 1] == '/' {
                    text.push(advance(&mut i, &mut line, &mut col));
                    text.push(advance(&mut i, &mut line, &mut col));
                    closed = true;
                    break;
                }
                text.push(advance(&mut i, &mut line, &mut col));
            }
            if !closed {
                diagnostics.push(LexDiagnostic {
                    code: "HLBL001",
                    message: "Unterminated block comment '/*' (missing '*/').".to_string(),
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col.max(start_col + 2),
                });
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                upper: String::new(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Native Foxboro HLBL block comment { ... }
        if ch == '{' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            let mut closed = false;
            while i < len {
                let c = advance(&mut i, &mut line, &mut col);
                text.push(c);
                if c == '}' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                diagnostics.push(LexDiagnostic {
                    code: "HLBL001",
                    message: "Unterminated HLBL block comment '{' (missing '}').".to_string(),
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col.max(start_col + 1),
                });
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                upper: String::new(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Pascal-style block comment (* ... *)
        if ch == '(' && i + 1 < len && chars[i + 1] == '*' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            text.push(advance(&mut i, &mut line, &mut col));
            let mut closed = false;
            while i < len {
                if chars[i] == '*' && i + 1 < len && chars[i + 1] == ')' {
                    text.push(advance(&mut i, &mut line, &mut col));
                    text.push(advance(&mut i, &mut line, &mut col));
                    closed = true;
                    break;
                }
                text.push(advance(&mut i, &mut line, &mut col));
            }
            if !closed {
                diagnostics.push(LexDiagnostic {
                    code: "HLBL001",
                    message: "Unterminated block comment '(*' (missing '*)').".to_string(),
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col.max(start_col + 2),
                });
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                upper: String::new(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // String literal ("..." or '...')
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            let mut closed = false;
            while i < len {
                let c = chars[i];
                if c == '\n' || c == '\r' {
                    break;
                }
                text.push(advance(&mut i, &mut line, &mut col));
                if c == '\\' && i < len && chars[i] != '\n' && chars[i] != '\r' {
                    text.push(advance(&mut i, &mut line, &mut col));
                } else if c == quote {
                    closed = true;
                    break;
                }
            }
            if !closed {
                diagnostics.push(LexDiagnostic {
                    code: "HLBL002",
                    message: format!("Unterminated string literal (missing closing {}).", quote),
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col.max(start_col + 1),
                });
            }
            tokens.push(Token {
                kind: TokenKind::String,
                upper: String::new(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Statement label <<LABEL>>
        if ch == '<' && i + 1 < len && chars[i + 1] == '<' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            text.push(advance(&mut i, &mut line, &mut col));
            while i < len && chars[i] != '\n' && chars[i] != '\r' {
                if chars[i] == '>' && i + 1 < len && chars[i + 1] == '>' {
                    text.push(advance(&mut i, &mut line, &mut col));
                    text.push(advance(&mut i, &mut line, &mut col));
                    break;
                }
                text.push(advance(&mut i, &mut line, &mut col));
            }
            let upper = text.to_ascii_uppercase();
            tokens.push(Token {
                kind: TokenKind::StatementLabel,
                text,
                upper,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Step label $$STEP$$
        if ch == '$' && i + 1 < len && chars[i + 1] == '$' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            text.push(advance(&mut i, &mut line, &mut col));
            while i < len && chars[i] != '\n' && chars[i] != '\r' {
                if chars[i] == '$' && i + 1 < len && chars[i + 1] == '$' {
                    text.push(advance(&mut i, &mut line, &mut col));
                    text.push(advance(&mut i, &mut line, &mut col));
                    break;
                }
                text.push(advance(&mut i, &mut line, &mut col));
            }
            let upper = text.to_ascii_uppercase();
            tokens.push(Token {
                kind: TokenKind::StepLabel,
                text,
                upper,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Assignment :=
        if ch == ':' && i + 1 < len && chars[i + 1] == '=' {
            let mut text = String::new();
            text.push(advance(&mut i, &mut line, &mut col));
            text.push(advance(&mut i, &mut line, &mut col));
            tokens.push(Token {
                kind: TokenKind::Operator,
                upper: text.clone(),
                text,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // External / Unsecured OM Reference:
        //   `:COMPOUND:BLOCK.PARAM` (explicit compound)
        //   `::BLOCK.PARAM` or `::BLOCK` (same-compound external OM connection)
        //   `:BLOCK.PARAM` (same-compound shorthand)
        // Distinguish from declaration colon (`x:R;`) by checking lookahead for `::` or an additional `:` or `.`.
        if ch == ':'
            && i + 1 < len
            && (chars[i + 1] == ':' || is_ident_start(chars[i + 1]) || chars[i + 1].is_ascii_digit())
        {
            let mut j = i + 1;
            let mut has_extra_sep = chars[j] == ':';
            while j < len && is_om_char(chars[j]) {
                // Stop before assignment operator `:=` (e.g., `::PUMP1.OUT:=TRUE;`)
                if chars[j] == ':' && j + 1 < len && chars[j + 1] == '=' {
                    break;
                }
                if j > i + 1 && (chars[j] == ':' || chars[j] == '.') {
                    has_extra_sep = true;
                }
                j += 1;
            }
            if has_extra_sep && j > i + 2 {
                let mut text = String::new();
                while i < j {
                    text.push(advance(&mut i, &mut line, &mut col));
                }
                let upper = text.to_ascii_uppercase();
                tokens.push(Token {
                    kind: TokenKind::OmReference,
                    text,
                    upper,
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                });
                continue;
            }
        }

        // Numbers (integer, real, scientific notation)
        if ch.is_ascii_digit() {
            let mut text = String::new();
            while i < len && chars[i].is_ascii_digit() {
                text.push(advance(&mut i, &mut line, &mut col));
            }
            if i < len && chars[i] == '.' && i + 1 < len && chars[i + 1].is_ascii_digit() {
                text.push(advance(&mut i, &mut line, &mut col));
                while i < len && chars[i].is_ascii_digit() {
                    text.push(advance(&mut i, &mut line, &mut col));
                }
            }
            if i < len && (chars[i] == 'e' || chars[i] == 'E') {
                let mut look = i + 1;
                if look < len && (chars[look] == '+' || chars[look] == '-') {
                    look += 1;
                }
                if look < len && chars[look].is_ascii_digit() {
                    text.push(advance(&mut i, &mut line, &mut col));
                    if i < len && (chars[i] == '+' || chars[i] == '-') {
                        text.push(advance(&mut i, &mut line, &mut col));
                    }
                    while i < len && chars[i].is_ascii_digit() {
                        text.push(advance(&mut i, &mut line, &mut col));
                    }
                }
            }
            let upper = text.to_ascii_uppercase();
            tokens.push(Token {
                kind: TokenKind::Number,
                text,
                upper,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Identifiers & Keywords
        if is_ident_start(ch) {
            let mut text = String::new();
            while i < len && is_ident_char(chars[i]) {
                text.push(advance(&mut i, &mut line, &mut col));
            }
            let upper = text.to_ascii_uppercase();
            let kind = classify_word(&upper);
            tokens.push(Token {
                kind,
                text,
                upper,
                line: start_line,
                start_col,
                end_line: line,
                end_col: col,
            });
            continue;
        }

        // Multi-char operators: <>, <=, >=, **
        if i + 1 < len {
            let pair = (ch, chars[i + 1]);
            if matches!(pair, ('<', '>') | ('<', '=') | ('>', '=') | ('*', '*')) {
                let mut text = String::new();
                text.push(advance(&mut i, &mut line, &mut col));
                text.push(advance(&mut i, &mut line, &mut col));
                tokens.push(Token {
                    kind: TokenKind::Operator,
                    upper: text.clone(),
                    text,
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                });
                continue;
            }
        }

        // Single-char operators, punctuation, and illegal characters
        let c = advance(&mut i, &mut line, &mut col);
        let text = c.to_string();
        let kind = match c {
            '+' | '-' | '*' | '/' | '=' | '<' | '>' | '^' => TokenKind::Operator,
            ';' | ':' | ',' | '.' | '(' | ')' | '[' | ']' => TokenKind::Punctuation,
            _ => {
                diagnostics.push(LexDiagnostic {
                    code: "HLBL019",
                    message: format!("Unexpected character '{}' in HLBL source.", c),
                    line: start_line,
                    start_col,
                    end_line: line,
                    end_col: col,
                });
                TokenKind::Unknown
            }
        };
        tokens.push(Token {
            kind,
            upper: text.clone(),
            text,
            line: start_line,
            start_col,
            end_line: line,
            end_col: col,
        });
    }

    LexResult {
        tokens,
        diagnostics,
    }
}
