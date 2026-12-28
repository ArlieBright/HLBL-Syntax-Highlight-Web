use std::collections::{HashMap, HashSet};
use serde::Serialize;

use crate::lexer::{lex, Token, TokenKind};
use crate::spec::{
    is_reserved_system_name, lookup_spec, parse_io_param, SNIPPETS, SPEC_ENTRIES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SymbolKind {
    Sequence,
    Section,
    Constant,
    Variable,
    UserLabel,
    Subroutine,
    Parameter,
    StatementLabel,
    StepLabel,
    Exception,
    Monitor,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSymbol {
    pub name: String,
    pub detail: String,
    pub kind: SymbolKind,
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub children: Vec<DocumentSymbol>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoldingRange {
    pub start_line: u32,
    pub end_line: u32,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticToken {
    pub line: u32,
    pub start_col: u32,
    pub length: u32,
    pub token_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStats {
    pub lines: u32,
    pub constants: u32,
    pub variables: u32,
    pub user_labels: u32,
    pub subroutines: u32,
    pub step_labels: u32,
    pub statement_labels: u32,
    pub om_references: u32,
    pub io_parameters: u32,
    pub errors: u32,
    pub warnings: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    pub diagnostics: Vec<Diagnostic>,
    pub symbols: Vec<DocumentSymbol>,
    pub folding_ranges: Vec<FoldingRange>,
    pub semantic_tokens: Vec<SemanticToken>,
    pub stats: DocumentStats,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoverInfo {
    pub title: String,
    pub category: String,
    pub markdown: String,
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionItem {
    pub label: String,
    pub kind: String,
    pub detail: String,
    pub documentation: String,
    pub insert_text: String,
    pub is_snippet: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocationRange {
    pub line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone)]
struct DeclRecord {
    name: String,
    upper: String,
    kind: SymbolKind,
    detail: String,
    line: u32,
    start_col: u32,
    end_line: u32,
    end_col: u32,
    #[allow(dead_code)]
    scope: Option<String>, // None = block scope, Some(sub_upper) = subroutine local
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveSection {
    None,
    Constants,
    Variables,
    UserLabels,
    Subroutines,
    Statements,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    If,
    While,
    For,
    Repeat,
    Cases,
    Subroutine,
    Exception,
    Monitor,
}

impl BlockKind {
    fn open_name(self) -> &'static str {
        match self {
            BlockKind::If => "IF",
            BlockKind::While => "WHILE",
            BlockKind::For => "FOR",
            BlockKind::Repeat => "REPEAT",
            BlockKind::Cases => "CASES",
            BlockKind::Subroutine => "SUBROUTINE",
            BlockKind::Exception => "EXCEPTION",
            BlockKind::Monitor => "MONITOR",
        }
    }

    fn expected_close(self) -> &'static str {
        match self {
            BlockKind::If => "ENDIF",
            BlockKind::While => "ENDWHILE",
            BlockKind::For => "ENDFOR",
            BlockKind::Repeat => "UNTIL",
            BlockKind::Cases => "ENDCASE",
            BlockKind::Subroutine => "ENDSUBROUTINE",
            BlockKind::Exception => "ENDEXCEPTION",
            BlockKind::Monitor => "ENDMONITOR",
        }
    }

    fn is_loop(self) -> bool {
        matches!(self, BlockKind::While | BlockKind::For | BlockKind::Repeat)
    }
}

struct OpenBlock {
    kind: BlockKind,
    line: u32,
    start_col: u32,
    end_col: u32,
}

struct InternalAnalysis {
    result: AnalysisResult,
    decls: Vec<DeclRecord>,
    tokens: Vec<Token>,
}

fn strip_label_delimiters(text: &str) -> String {
    if text.len() >= 4 {
        if (text.starts_with("<<") && text.ends_with(">>"))
            || (text.starts_with("$$") && text.ends_with("$$"))
        {
            return text[2..text.len() - 2].trim().to_string();
        }
    }
    text.trim_matches(|c| c == '<' || c == '>' || c == '$').trim().to_string()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let m = a_chars.len();
    let n = b_chars.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if a_chars[i - 1] == b_chars[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn suggest_similar<'a>(needle_upper: &str, candidates: impl Iterator<Item = &'a str>) -> Option<String> {
    if needle_upper.len() < 2 {
        return None;
    }
    let max_dist = if needle_upper.len() <= 4 { 1 } else { 2 };
    let mut best: Option<(usize, String)> = None;
    for cand in candidates {
        let cand_upper = cand.to_ascii_uppercase();
        if cand_upper == needle_upper {
            continue;
        }
        let d = edit_distance(needle_upper, &cand_upper);
        if d <= max_dist {
            if best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                best = Some((d, cand.to_string()));
            }
        }
    }
    best.map(|(_, s)| s)
}

fn is_readonly_sysvar(upper: &str) -> bool {
    matches!(
        upper,
        "OP_ERR"
            | "STMNO"
            | "BLOCK_STMNO"
            | "SUBRNO"
            | "SUBR_LEVEL"
            | "SBXNO"
            | "STEPNO"
            | "ACTCASES"
            | "COMPOUND_NAME"
            | "BLOCK_NAME"
    )
}

fn parse_om_parts(text: &str) -> (Option<&str>, Option<&str>, Option<&str>, Vec<String>) {
    let mut warnings = Vec::new();
    let trimmed = text.trim_start_matches(':');
    if trimmed.is_empty() || text.ends_with(':') || text.ends_with('.') {
        warnings.push(format!(
            "Malformed OM reference '{}': incomplete compound/block/parameter path.",
            text
        ));
        return (None, None, None, warnings);
    }

    let (comp, rest) = if let Some(idx) = trimmed.find(':') {
        let c = &trimmed[..idx];
        let r = &trimmed[idx + 1..];
        (Some(c), r)
    } else {
        (None, trimmed)
    };

    let (blk, param) = if let Some(idx) = rest.find('.') {
        (Some(&rest[..idx]), Some(&rest[idx + 1..]))
    } else {
        (Some(rest), None)
    };

    if let Some(c) = comp {
        if c.is_empty() {
            warnings.push(format!("OM reference '{}' has an empty compound name.", text));
        } else if c.len() > 12 {
            warnings.push(format!(
                "Compound name '{}' in '{}' exceeds Foxboro I/A 12-character limit ({} chars).",
                c,
                text,
                c.len()
            ));
        }
    }
    if let Some(b) = blk {
        if b.is_empty() {
            warnings.push(format!("OM reference '{}' has an empty block name.", text));
        } else if b.len() > 12 {
            warnings.push(format!(
                "Block name '{}' in '{}' exceeds Foxboro I/A 12-character limit ({} chars).",
                b,
                text,
                b.len()
            ));
        }
    }
    if let Some(p) = param {
        if p.is_empty() {
            warnings.push(format!("OM reference '{}' has an empty parameter name.", text));
        }
    }

    (comp, blk, param, warnings)
}

fn analyze_internal(source: &str) -> InternalAnalysis {
    let lex_res = lex(source);
    let tokens = lex_res.tokens;
    let total_lines = source.lines().count().max(1) as u32;

    let mut diagnostics: Vec<Diagnostic> = lex_res
        .diagnostics
        .into_iter()
        .map(|d| Diagnostic {
            code: d.code.to_string(),
            severity: Severity::Error,
            message: d.message,
            line: d.line,
            start_col: d.start_col,
            end_line: d.end_line,
            end_col: d.end_col,
        })
        .collect();

    let mut folding_ranges: Vec<FoldingRange> = Vec::new();
    let mut defined_macros: HashSet<String> = HashSet::new();
    for tok in &tokens {
        if tok.kind == TokenKind::Comment && tok.end_line > tok.line {
            folding_ranges.push(FoldingRange {
                start_line: tok.line,
                end_line: tok.end_line,
                kind: "comment".to_string(),
            });
        } else if tok.kind == TokenKind::Preprocessor {
            let trimmed = tok.text.trim_start_matches('#').trim();
            let mut parts = trimmed.split_whitespace();
            if let Some(dir) = parts.next() {
                if dir.eq_ignore_ascii_case("define") {
                    if let Some(macro_name) = parts.next() {
                        let clean = macro_name.split('(').next().unwrap_or(macro_name);
                        if !clean.is_empty() {
                            defined_macros.insert(clean.to_ascii_uppercase());
                        }
                    }
                }
            }
        }
    }

    // Filter out comments & preprocessors for structural parsing
    let code_tokens: Vec<&Token> = tokens
        .iter()
        .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::Preprocessor))
        .collect();

    let mut decls: Vec<DeclRecord> = Vec::new();
    let mut symbols: Vec<DocumentSymbol> = Vec::new();
    let mut section_symbols: Vec<DocumentSymbol> = Vec::new();
    let mut current_section_sym: Option<DocumentSymbol> = None;

    let mut has_seq_header = false;
    let mut seq_header_tok: Option<&Token> = None;
    let mut seq_name = String::new();
    let mut has_endsequence = false;
    let mut seen_main_statements = false;

    let mut section = ActiveSection::None;
    let mut current_subroutine: Option<String> = None;
    let mut in_exception_block = false;
    let mut block_stack: Vec<OpenBlock> = Vec::new();
    let mut paren_stack: Vec<(char, u32, u32, u32)> = Vec::new();

    let mut declared_labels: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let mut declared_subs: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let mut declared_exceptions: HashSet<String> = HashSet::new();
    let mut declared_names_block: HashMap<String, (SymbolKind, u32)> = HashMap::new();
    let mut declared_names_sub: HashMap<String, HashSet<String>> = HashMap::new();

    let mut goto_refs: Vec<(String, u32, u32, u32)> = Vec::new();
    let mut call_refs: Vec<(String, u32, u32, u32)> = Vec::new();
    let mut ident_refs: Vec<(&Token, Option<String>)> = Vec::new();
    let mut skip_ident_indices: HashSet<usize> = HashSet::new();
    let mut used_identifiers: HashSet<String> = HashSet::new();

    let mut stats = DocumentStats {
        lines: total_lines,
        constants: 0,
        variables: 0,
        user_labels: 0,
        subroutines: 0,
        step_labels: 0,
        statement_labels: 0,
        om_references: 0,
        io_parameters: 0,
        errors: 0,
        warnings: 0,
    };

    let flush_section = |cur: &mut Option<DocumentSymbol>,
                         out: &mut Vec<DocumentSymbol>,
                         folds: &mut Vec<FoldingRange>,
                         end_line: u32| {
        if let Some(mut s) = cur.take() {
            let final_end = end_line.max(s.line);
            s.end_line = final_end;
            if final_end > s.line {
                folds.push(FoldingRange {
                    start_line: s.line,
                    end_line: final_end,
                    kind: "region".to_string(),
                });
            }
            out.push(s);
        }
    };

    // Pass 1: Structural & Declaration scan
    let mut idx = 0usize;
    while idx < code_tokens.len() {
        let tok = code_tokens[idx];
        let u = tok.upper.as_str();

        // Check I/O parameter range and OM references everywhere
        if tok.kind == TokenKind::IoParam {
            stats.io_parameters += 1;
            if let Some(info) = parse_io_param(&tok.text) {
                if !info.valid {
                    diagnostics.push(Diagnostic {
                        code: "HLBL011".to_string(),
                        severity: Severity::Error,
                        message: format!(
                            "Standard block I/O parameter '{}' is out of valid Foxboro range ({}0001–{}{:04}).",
                            tok.text, info.prefix, info.prefix, info.max_index
                        ),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                    });
                }
            }
        } else if tok.kind == TokenKind::OmReference {
            stats.om_references += 1;
            let (_, _, _, warns) = parse_om_parts(&tok.text);
            for w in warns {
                diagnostics.push(Diagnostic {
                    code: "HLBL012".to_string(),
                    severity: Severity::Warning,
                    message: w,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_line: tok.end_line,
                    end_col: tok.end_col,
                });
            }
        }

        // Parentheses / brackets balance
        if tok.kind == TokenKind::Punctuation {
            match tok.text.as_str() {
                "(" | "[" => {
                    paren_stack.push((
                        tok.text.chars().next().unwrap(),
                        tok.line,
                        tok.start_col,
                        tok.end_col,
                    ));
                }
                ")" => {
                    if let Some((open, _, _, _)) = paren_stack.last().copied() {
                        if open == '(' {
                            paren_stack.pop();
                        } else {
                            diagnostics.push(Diagnostic {
                                code: "HLBL005".to_string(),
                                severity: Severity::Error,
                                message: format!("Unexpected ')' — expected matching '{}'.", if open == '[' { ']' } else { ')' }),
                                line: tok.line,
                                start_col: tok.start_col,
                                end_line: tok.end_line,
                                end_col: tok.end_col,
                            });
                        }
                    } else {
                        diagnostics.push(Diagnostic {
                            code: "HLBL005".to_string(),
                            severity: Severity::Error,
                            message: "Unexpected ')' with no matching '('.".to_string(),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    }
                }
                "]" => {
                    if let Some((open, _, _, _)) = paren_stack.last().copied() {
                        if open == '[' {
                            paren_stack.pop();
                        } else {
                            diagnostics.push(Diagnostic {
                                code: "HLBL005".to_string(),
                                severity: Severity::Error,
                                message: "Unexpected ']' — expected matching ')'.".to_string(),
                                line: tok.line,
                                start_col: tok.start_col,
                                end_line: tok.end_line,
                                end_col: tok.end_col,
                            });
                        }
                    } else {
                        diagnostics.push(Diagnostic {
                            code: "HLBL005".to_string(),
                            severity: Severity::Error,
                            message: "Unexpected ']' with no matching '['.".to_string(),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    }
                }
                _ => {}
            }
        }

        // Sequence Headers
        if matches!(
            u,
            "INDEPENDENT_SEQUENCE"
                | "DEPENDENT_SEQUENCE"
                | "EXCEPTION_SEQUENCE"
                | "MONITOR_SEQUENCE"
        ) {
            has_seq_header = true;
            seq_header_tok = Some(tok);
            if idx + 1 < code_tokens.len() && code_tokens[idx + 1].kind == TokenKind::Identifier {
                seq_name = code_tokens[idx + 1].text.clone();
                idx += 1;
            }
            idx += 1;
            continue;
        }

        if u == "ENDSEQUENCE" {
            has_endsequence = true;
            flush_section(
                &mut current_section_sym,
                &mut section_symbols,
                &mut folding_ranges,
                tok.line.saturating_sub(1),
            );
            section = ActiveSection::None;
            idx += 1;
            continue;
        }

        // Section Transitions
        if matches!(
            u,
            "CONSTANTS" | "CONST" | "VARIABLES" | "VAR" | "USER_LABELS" | "SUBROUTINES" | "STATEMENTS" | "BEGIN"
        ) {
            let new_sec = match u {
                "CONSTANTS" | "CONST" => ActiveSection::Constants,
                "VARIABLES" | "VAR" => ActiveSection::Variables,
                "USER_LABELS" => ActiveSection::UserLabels,
                "SUBROUTINES" => ActiveSection::Subroutines,
                _ => ActiveSection::Statements,
            };

            // Inside a SUBROUTINE or BLOCK_EXCEPTION, VARIABLES and STATEMENTS are local to that block
            if current_subroutine.is_none() && !in_exception_block {
                if seen_main_statements && new_sec != ActiveSection::Statements {
                    diagnostics.push(Diagnostic {
                        code: "HLBL015".to_string(),
                        severity: Severity::Warning,
                        message: format!(
                            "Section '{}' appears after main STATEMENTS section; canonical HLBL order is CONSTANTS, VARIABLES, USER_LABELS, SUBROUTINES, STATEMENTS.",
                            tok.text
                        ),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                    });
                }
                if new_sec == ActiveSection::Statements {
                    seen_main_statements = true;
                }
                flush_section(
                    &mut current_section_sym,
                    &mut section_symbols,
                    &mut folding_ranges,
                    tok.line.saturating_sub(1),
                );
                current_section_sym = Some(DocumentSymbol {
                    name: tok.upper.clone(),
                    detail: "Section".to_string(),
                    kind: SymbolKind::Section,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_line: tok.end_line,
                    end_col: tok.end_col,
                    children: Vec::new(),
                });
            }
            section = new_sec;
            idx += 1;
            continue;
        }

        // SUBROUTINE declaration
        if u == "SUBROUTINE" {
            block_stack.push(OpenBlock {
                kind: BlockKind::Subroutine,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            });
            stats.subroutines += 1;
            if idx + 1 < code_tokens.len() && code_tokens[idx + 1].kind == TokenKind::Identifier {
                let name_tok = code_tokens[idx + 1];
                let sub_upper = name_tok.upper.clone();
                if declared_subs.contains_key(&sub_upper) {
                    diagnostics.push(Diagnostic {
                        code: "HLBL007".to_string(),
                        severity: Severity::Warning,
                        message: format!("Duplicate subroutine declaration '{}'.", name_tok.text),
                        line: name_tok.line,
                        start_col: name_tok.start_col,
                        end_line: name_tok.end_line,
                        end_col: name_tok.end_col,
                    });
                } else {
                    declared_subs.insert(
                        sub_upper.clone(),
                        (name_tok.line, name_tok.start_col, name_tok.end_col),
                    );
                }
                current_subroutine = Some(sub_upper.clone());
                declared_names_sub.entry(sub_upper.clone()).or_default();

                // Collect parameter list signature inside (...)
                let mut sig_parts: Vec<String> = Vec::new();
                let mut p_idx = idx + 2;
                let mut param_symbols: Vec<DocumentSymbol> = Vec::new();
                if p_idx < code_tokens.len() && code_tokens[p_idx].text == "(" {
                    p_idx += 1;
                    let mut cur_param_names: Vec<&Token> = Vec::new();
                    let mut expecting_type = false;
                    while p_idx < code_tokens.len() && code_tokens[p_idx].text != ")" {
                        let pt = code_tokens[p_idx];
                        if pt.text == ":" {
                            expecting_type = true;
                        } else if pt.text == "," || pt.text == ";" {
                            expecting_type = false;
                            cur_param_names.clear();
                        } else if expecting_type {
                            let ty = pt.text.clone();
                            for pn in &cur_param_names {
                                sig_parts.push(format!("{} : {}", pn.text, ty));
                                declared_names_sub
                                    .entry(sub_upper.clone())
                                    .or_default()
                                    .insert(pn.upper.clone());
                                decls.push(DeclRecord {
                                    name: pn.text.clone(),
                                    upper: pn.upper.clone(),
                                    kind: SymbolKind::Parameter,
                                    detail: format!("Parameter ({})", ty),
                                    line: pn.line,
                                    start_col: pn.start_col,
                                    end_line: pn.end_line,
                                    end_col: pn.end_col,
                                    scope: Some(sub_upper.clone()),
                                });
                                param_symbols.push(DocumentSymbol {
                                    name: pn.text.clone(),
                                    detail: ty.clone(),
                                    kind: SymbolKind::Parameter,
                                    line: pn.line,
                                    start_col: pn.start_col,
                                    end_line: pn.end_line,
                                    end_col: pn.end_col,
                                    children: Vec::new(),
                                });
                            }
                            cur_param_names.clear();
                            expecting_type = false;
                        } else if pt.kind == TokenKind::Identifier {
                            cur_param_names.push(pt);
                        }
                        p_idx += 1;
                    }
                    // Untyped parameter names (e.g. SUBROUTINE Calc(a, b))
                    for pn in &cur_param_names {
                        sig_parts.push(pn.text.clone());
                        declared_names_sub
                            .entry(sub_upper.clone())
                            .or_default()
                            .insert(pn.upper.clone());
                        decls.push(DeclRecord {
                            name: pn.text.clone(),
                            upper: pn.upper.clone(),
                            kind: SymbolKind::Parameter,
                            detail: "Parameter".to_string(),
                            line: pn.line,
                            start_col: pn.start_col,
                            end_line: pn.end_line,
                            end_col: pn.end_col,
                            scope: Some(sub_upper.clone()),
                        });
                    }
                }
                let sig = format!("({})", sig_parts.join(", "));
                decls.push(DeclRecord {
                    name: name_tok.text.clone(),
                    upper: sub_upper.clone(),
                    kind: SymbolKind::Subroutine,
                    detail: format!("SUBROUTINE {}{}", name_tok.text, sig),
                    line: name_tok.line,
                    start_col: name_tok.start_col,
                    end_line: name_tok.end_line,
                    end_col: name_tok.end_col,
                    scope: None,
                });

                let sub_sym = DocumentSymbol {
                    name: name_tok.text.clone(),
                    detail: sig,
                    kind: SymbolKind::Subroutine,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_line: name_tok.end_line,
                    end_col: name_tok.end_col,
                    children: param_symbols,
                };
                if let Some(sec_sym) = current_section_sym.as_mut() {
                    sec_sym.children.push(sub_sym);
                } else {
                    section_symbols.push(sub_sym);
                }

                // Skip past header line to avoid misinterpreting params as statements
                if p_idx < code_tokens.len() && code_tokens[p_idx].text == ")" {
                    idx = p_idx + 1;
                    if idx < code_tokens.len() && code_tokens[idx].text == ";" {
                        idx += 1;
                    }
                    continue;
                }
            }
            idx += 1;
            continue;
        }

        if matches!(u, "ENDSUBROUTINE" | "END_SUBROUTINE") {
            close_block(
                &mut block_stack,
                BlockKind::Subroutine,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            );
            if let Some(sec_sym) = current_section_sym.as_mut() {
                if let Some(last_sub) = sec_sym.children.last_mut() {
                    if last_sub.kind == SymbolKind::Subroutine {
                        last_sub.end_line = tok.end_line;
                        last_sub.end_col = tok.end_col;
                    }
                }
            }
            current_subroutine = None;
            section = ActiveSection::Subroutines;
            idx += 1;
            continue;
        }

        // Declarations inside CONSTANTS, VARIABLES, USER_LABELS
        match section {
            ActiveSection::Constants => {
                if (tok.kind == TokenKind::Identifier || tok.kind == TokenKind::KeywordSystemVar)
                    && idx + 1 < code_tokens.len()
                    && matches!(code_tokens[idx + 1].text.as_str(), "=" | ":=")
                {
                    if is_reserved_system_name(&tok.text) {
                        diagnostics.push(Diagnostic {
                            code: "HLBL006".to_string(),
                            severity: Severity::Error,
                            message: format!(
                                "'{}' is a B0400DF reserved system variable and cannot be redeclared in CONSTANTS.",
                                tok.text
                            ),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    } else if declared_names_block.contains_key(&tok.upper) {
                        diagnostics.push(Diagnostic {
                            code: "HLBL007".to_string(),
                            severity: Severity::Warning,
                            message: format!("Duplicate identifier '{}' in CONSTANTS.", tok.text),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    } else {
                        declared_names_block.insert(tok.upper.clone(), (SymbolKind::Constant, tok.line));
                    }

                    // Capture constant value until ';'
                    let mut val_parts = Vec::new();
                    let mut j = idx + 2;
                    while j < code_tokens.len()
                        && code_tokens[j].text != ";"
                        && code_tokens[j].line == tok.line
                    {
                        if code_tokens[j].kind == TokenKind::Identifier {
                            used_identifiers.insert(code_tokens[j].upper.clone());
                            ident_refs.push((code_tokens[j], None));
                        }
                        val_parts.push(code_tokens[j].text.clone());
                        j += 1;
                    }
                    let has_semi = j < code_tokens.len() && code_tokens[j].text == ";";
                    if !has_semi {
                        let end_tok = if j > idx + 2 { code_tokens[j - 1] } else { tok };
                        diagnostics.push(Diagnostic {
                            code: "HLBL013".to_string(),
                            severity: Severity::Warning,
                            message: format!(
                                "Constant declaration '{}' is missing a terminating semicolon ';'.",
                                tok.text
                            ),
                            line: end_tok.line,
                            start_col: end_tok.start_col,
                            end_line: end_tok.end_line,
                            end_col: end_tok.end_col,
                        });
                    }
                    let val_str = val_parts.join(" ");
                    stats.constants += 1;
                    decls.push(DeclRecord {
                        name: tok.text.clone(),
                        upper: tok.upper.clone(),
                        kind: SymbolKind::Constant,
                        detail: val_str.clone(),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                        scope: None,
                    });
                    if let Some(sec_sym) = current_section_sym.as_mut() {
                        sec_sym.children.push(DocumentSymbol {
                            name: tok.text.clone(),
                            detail: format!("= {}", val_str),
                            kind: SymbolKind::Constant,
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                            children: Vec::new(),
                        });
                    }
                    idx = if has_semi { j + 1 } else { j };
                    continue;
                }
            }
            ActiveSection::Variables => {
                if tok.kind == TokenKind::Identifier || tok.kind == TokenKind::KeywordSystemVar {
                    // Collect comma-separated variable names before ':'
                    let mut var_toks = vec![tok];
                    let mut j = idx + 1;
                    while j + 1 < code_tokens.len() && code_tokens[j].text == "," {
                        let next_t = code_tokens[j + 1];
                        if next_t.kind == TokenKind::Identifier
                            || next_t.kind == TokenKind::KeywordSystemVar
                        {
                            var_toks.push(next_t);
                            j += 2;
                        } else {
                            break;
                        }
                    }
                    if j < code_tokens.len() && code_tokens[j].text == ":" {
                        let mut type_parts = Vec::new();
                        let mut k = j + 1;
                        while k < code_tokens.len()
                            && code_tokens[k].text != ";"
                            && code_tokens[k].line == tok.line
                        {
                            type_parts.push(code_tokens[k].text.clone());
                            k += 1;
                        }
                        let has_semi = k < code_tokens.len() && code_tokens[k].text == ";";
                        if !has_semi {
                            let end_tok = if k > j + 1 { code_tokens[k - 1] } else { code_tokens[j] };
                            diagnostics.push(Diagnostic {
                                code: "HLBL013".to_string(),
                                severity: Severity::Warning,
                                message: format!(
                                    "Variable declaration '{}' is missing a terminating semicolon ';'.",
                                    tok.text
                                ),
                                line: end_tok.line,
                                start_col: end_tok.start_col,
                                end_line: end_tok.end_line,
                                end_col: end_tok.end_col,
                            });
                        }
                        if k == j + 1 {
                            diagnostics.push(Diagnostic {
                                code: "HLBL019".to_string(),
                                severity: Severity::Error,
                                message: format!(
                                    "Missing data type after ':' in variable declaration '{}'.",
                                    tok.text
                                ),
                                line: code_tokens[j].line,
                                start_col: code_tokens[j].start_col,
                                end_line: code_tokens[j].end_line,
                                end_col: code_tokens[j].end_col,
                            });
                        } else if code_tokens[j + 1].kind != TokenKind::KeywordType {
                            let bad_ty = code_tokens[j + 1];
                            diagnostics.push(Diagnostic {
                                code: "HLBL019".to_string(),
                                severity: Severity::Error,
                                message: format!(
                                    "Invalid Foxboro HLBL data type '{}' (expected B, I, R, S, S6, S12, S80, BOOLEAN, INTEGER, REAL, or STRING).",
                                    bad_ty.text
                                ),
                                line: bad_ty.line,
                                start_col: bad_ty.start_col,
                                end_line: bad_ty.end_line,
                                end_col: bad_ty.end_col,
                            });
                        }
                        let ty_str = type_parts.join("");
                        for vt in var_toks {
                            if is_reserved_system_name(&vt.text) {
                                diagnostics.push(Diagnostic {
                                    code: "HLBL006".to_string(),
                                    severity: Severity::Error,
                                    message: format!(
                                        "'{}' is a B0400DF reserved system variable and cannot be redeclared in VARIABLES.",
                                        vt.text
                                    ),
                                    line: vt.line,
                                    start_col: vt.start_col,
                                    end_line: vt.end_line,
                                    end_col: vt.end_col,
                                });
                            } else if let Some(ref sub_name) = current_subroutine {
                                let set = declared_names_sub.entry(sub_name.clone()).or_default();
                                if !set.insert(vt.upper.clone()) {
                                    diagnostics.push(Diagnostic {
                                        code: "HLBL007".to_string(),
                                        severity: Severity::Warning,
                                        message: format!(
                                            "Duplicate local variable '{}' in subroutine '{}'.",
                                            vt.text, sub_name
                                        ),
                                        line: vt.line,
                                        start_col: vt.start_col,
                                        end_line: vt.end_line,
                                        end_col: vt.end_col,
                                    });
                                }
                            } else if declared_names_block.contains_key(&vt.upper) {
                                diagnostics.push(Diagnostic {
                                    code: "HLBL007".to_string(),
                                    severity: Severity::Warning,
                                    message: format!("Duplicate variable declaration '{}'.", vt.text),
                                    line: vt.line,
                                    start_col: vt.start_col,
                                    end_line: vt.end_line,
                                    end_col: vt.end_col,
                                });
                            } else {
                                declared_names_block
                                    .insert(vt.upper.clone(), (SymbolKind::Variable, vt.line));
                            }

                            stats.variables += 1;
                            decls.push(DeclRecord {
                                name: vt.text.clone(),
                                upper: vt.upper.clone(),
                                kind: SymbolKind::Variable,
                                detail: ty_str.clone(),
                                line: vt.line,
                                start_col: vt.start_col,
                                end_line: vt.end_line,
                                end_col: vt.end_col,
                                scope: current_subroutine.clone(),
                            });

                            let var_sym = DocumentSymbol {
                                name: vt.text.clone(),
                                detail: ty_str.clone(),
                                kind: SymbolKind::Variable,
                                line: vt.line,
                                start_col: vt.start_col,
                                end_line: vt.end_line,
                                end_col: vt.end_col,
                                children: Vec::new(),
                            };

                            if current_subroutine.is_some() {
                                if let Some(sec_sym) = current_section_sym.as_mut() {
                                    if let Some(last_sub) = sec_sym.children.last_mut() {
                                        last_sub.children.push(var_sym);
                                    }
                                }
                            } else if let Some(sec_sym) = current_section_sym.as_mut() {
                                sec_sym.children.push(var_sym);
                            }
                        }
                        idx = if k < code_tokens.len() && code_tokens[k].text == ";" {
                            k + 1
                        } else {
                            k
                        };
                        continue;
                    } else {
                        diagnostics.push(Diagnostic {
                            code: "HLBL019".to_string(),
                            severity: Severity::Error,
                            message: format!(
                                "Malformed declaration '{}' in VARIABLES (expected '<name> : <TYPE>;').",
                                tok.text
                            ),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                        // Skip rest of malformed line
                        let mut k = idx + 1;
                        while k < code_tokens.len() && code_tokens[k].line == tok.line {
                            k += 1;
                        }
                        idx = k;
                        continue;
                    }
                }
            }
            ActiveSection::UserLabels => {
                if (tok.kind == TokenKind::Identifier || tok.kind == TokenKind::KeywordSystemVar)
                    && idx + 1 < code_tokens.len()
                    && code_tokens[idx + 1].text == ":"
                {
                    if is_reserved_system_name(&tok.text) {
                        diagnostics.push(Diagnostic {
                            code: "HLBL006".to_string(),
                            severity: Severity::Error,
                            message: format!(
                                "'{}' is a B0400DF reserved system variable and cannot be redeclared in USER_LABELS.",
                                tok.text
                            ),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    } else if declared_names_block.contains_key(&tok.upper) {
                        diagnostics.push(Diagnostic {
                            code: "HLBL007".to_string(),
                            severity: Severity::Warning,
                            message: format!("Duplicate identifier '{}' in USER_LABELS.", tok.text),
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                        });
                    } else {
                        declared_names_block
                            .insert(tok.upper.clone(), (SymbolKind::UserLabel, tok.line));
                    }

                    let mut target_parts = Vec::new();
                    let mut k = idx + 2;
                    while k < code_tokens.len()
                        && code_tokens[k].text != ";"
                        && code_tokens[k].line == tok.line
                    {
                        // Also check I/O param range & OM paths inside USER_LABELS right here
                        let kt = code_tokens[k];
                        if kt.kind == TokenKind::IoParam {
                            stats.io_parameters += 1;
                            if let Some(info) = parse_io_param(&kt.text) {
                                if !info.valid {
                                    diagnostics.push(Diagnostic {
                                        code: "HLBL011".to_string(),
                                        severity: Severity::Error,
                                        message: format!(
                                            "Standard block I/O parameter '{}' is out of valid Foxboro range ({}0001–{}{:04}).",
                                            kt.text, info.prefix, info.prefix, info.max_index
                                        ),
                                        line: kt.line,
                                        start_col: kt.start_col,
                                        end_line: kt.end_line,
                                        end_col: kt.end_col,
                                    });
                                }
                            }
                        } else if kt.kind == TokenKind::OmReference {
                            stats.om_references += 1;
                            let (_, _, _, warns) = parse_om_parts(&kt.text);
                            for w in warns {
                                diagnostics.push(Diagnostic {
                                    code: "HLBL012".to_string(),
                                    severity: Severity::Warning,
                                    message: w,
                                    line: kt.line,
                                    start_col: kt.start_col,
                                    end_line: kt.end_line,
                                    end_col: kt.end_col,
                                });
                            }
                        }
                        target_parts.push(kt.text.clone());
                        k += 1;
                    }
                    let has_semi = k < code_tokens.len() && code_tokens[k].text == ";";
                    if !has_semi {
                        let end_tok = if k > idx + 2 { code_tokens[k - 1] } else { code_tokens[idx + 1] };
                        diagnostics.push(Diagnostic {
                            code: "HLBL013".to_string(),
                            severity: Severity::Warning,
                            message: format!(
                                "USER_LABELS entry '{}' is missing a terminating semicolon ';'.",
                                tok.text
                            ),
                            line: end_tok.line,
                            start_col: end_tok.start_col,
                            end_line: end_tok.end_line,
                            end_col: end_tok.end_col,
                        });
                    }
                    let target_str = target_parts.join(" ");
                    stats.user_labels += 1;
                    decls.push(DeclRecord {
                        name: tok.text.clone(),
                        upper: tok.upper.clone(),
                        kind: SymbolKind::UserLabel,
                        detail: target_str.clone(),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                        scope: None,
                    });
                    if let Some(sec_sym) = current_section_sym.as_mut() {
                        sec_sym.children.push(DocumentSymbol {
                            name: tok.text.clone(),
                            detail: format!("-> {}", target_str),
                            kind: SymbolKind::UserLabel,
                            line: tok.line,
                            start_col: tok.start_col,
                            end_line: tok.end_line,
                            end_col: tok.end_col,
                            children: Vec::new(),
                        });
                    }
                    idx = if k < code_tokens.len() && code_tokens[k].text == ";" {
                        k + 1
                    } else {
                        k
                    };
                    continue;
                }
            }
            _ => {}
        }

        // Labels (<<LABEL>> and $$STEP$$)
        if tok.kind == TokenKind::StatementLabel {
            let clean = strip_label_delimiters(&tok.text);
            let clean_upper = clean.to_ascii_uppercase();
            stats.statement_labels += 1;
            if declared_labels.contains_key(&clean_upper) {
                diagnostics.push(Diagnostic {
                    code: "HLBL007".to_string(),
                    severity: Severity::Warning,
                    message: format!("Duplicate statement label '<<{}>>'.", clean),
                    line: tok.line,
                    start_col: tok.start_col,
                    end_line: tok.end_line,
                    end_col: tok.end_col,
                });
            } else {
                declared_labels.insert(clean_upper.clone(), (tok.line, tok.start_col, tok.end_col));
            }
            decls.push(DeclRecord {
                name: clean.clone(),
                upper: clean_upper,
                kind: SymbolKind::StatementLabel,
                detail: format!("Statement Label <<{}>>", clean),
                line: tok.line,
                start_col: tok.start_col,
                end_line: tok.end_line,
                end_col: tok.end_col,
                scope: current_subroutine.clone(),
            });
            let sym = DocumentSymbol {
                name: format!("<<{}>>", clean),
                detail: "GOTO Label".to_string(),
                kind: SymbolKind::StatementLabel,
                line: tok.line,
                start_col: tok.start_col,
                end_line: tok.end_line,
                end_col: tok.end_col,
                children: Vec::new(),
            };
            if let Some(sec_sym) = current_section_sym.as_mut() {
                sec_sym.children.push(sym);
            }
            idx += 1;
            continue;
        }

        if tok.kind == TokenKind::StepLabel {
            let clean = strip_label_delimiters(&tok.text);
            stats.step_labels += 1;
            let sym = DocumentSymbol {
                name: format!("$${}$$", clean),
                detail: "Step".to_string(),
                kind: SymbolKind::StepLabel,
                line: tok.line,
                start_col: tok.start_col,
                end_line: tok.end_line,
                end_col: tok.end_col,
                children: Vec::new(),
            };
            if let Some(sec_sym) = current_section_sym.as_mut() {
                sec_sym.children.push(sym);
            }
            idx += 1;
            continue;
        }

        // Control block matching & flow checks
        match u {
            "IF" => block_stack.push(OpenBlock {
                kind: BlockKind::If,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            }),
            "ELSEIF" => {
                if !matches!(block_stack.last().map(|b| b.kind), Some(BlockKind::If)) {
                    diagnostics.push(Diagnostic {
                        code: "HLBL005".to_string(),
                        severity: Severity::Error,
                        message: "Unexpected 'ELSEIF' outside of an 'IF ... ENDIF' block.".to_string(),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                    });
                }
            }
            "ELSE" => {
                if !matches!(
                    block_stack.last().map(|b| b.kind),
                    Some(BlockKind::If | BlockKind::Cases)
                ) {
                    diagnostics.push(Diagnostic {
                        code: "HLBL005".to_string(),
                        severity: Severity::Error,
                        message: "Unexpected 'ELSE' outside of an 'IF' or 'CASES' block.".to_string(),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                    });
                }
            }
            "ENDIF" | "END_IF" => close_block(
                &mut block_stack,
                BlockKind::If,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            ),
            "WHILE" => block_stack.push(OpenBlock {
                kind: BlockKind::While,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            }),
            "ENDWHILE" | "END_WHILE" => close_block(
                &mut block_stack,
                BlockKind::While,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            ),
            "FOR" => block_stack.push(OpenBlock {
                kind: BlockKind::For,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            }),
            "ENDFOR" | "END_FOR" => close_block(
                &mut block_stack,
                BlockKind::For,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            ),
            "REPEAT" => block_stack.push(OpenBlock {
                kind: BlockKind::Repeat,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            }),
            "UNTIL" => {
                // Distinguish `WAIT UNTIL ...` from `REPEAT ... UNTIL ...`
                let prev_is_wait = idx > 0 && code_tokens[idx - 1].upper == "WAIT";
                if !prev_is_wait {
                    close_block(
                        &mut block_stack,
                        BlockKind::Repeat,
                        tok,
                        &mut diagnostics,
                        &mut folding_ranges,
                    );
                }
            }
            "CASES" => block_stack.push(OpenBlock {
                kind: BlockKind::Cases,
                line: tok.line,
                start_col: tok.start_col,
                end_col: tok.end_col,
            }),
            "ENDCASE" | "END_CASE" => close_block(
                &mut block_stack,
                BlockKind::Cases,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            ),
            "EXCEPTION" | "BLOCK_EXCEPTION" => {
                block_stack.push(OpenBlock {
                    kind: BlockKind::Exception,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_col: tok.end_col,
                });
                in_exception_block = true;
                section = ActiveSection::Statements;
                let exc_name = if idx + 1 < code_tokens.len()
                    && code_tokens[idx + 1].kind == TokenKind::Identifier
                    && code_tokens[idx + 1].line == tok.line
                {
                    skip_ident_indices.insert(idx + 1);
                    declared_exceptions.insert(code_tokens[idx + 1].upper.clone());
                    code_tokens[idx + 1].text.clone()
                } else {
                    tok.upper.clone()
                };
                let exc_sym = DocumentSymbol {
                    name: exc_name,
                    detail: if u == "BLOCK_EXCEPTION" {
                        "Block Exception (SBX)".to_string()
                    } else {
                        "Exception Handler".to_string()
                    },
                    kind: SymbolKind::Exception,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_line: tok.end_line,
                    end_col: tok.end_col,
                    children: Vec::new(),
                };
                if let Some(sec_sym) = current_section_sym.as_mut() {
                    sec_sym.children.push(exc_sym);
                } else {
                    section_symbols.push(exc_sym);
                }
            }
            "ENDEXCEPTION" | "END_EXCEPTION" => {
                close_block(
                    &mut block_stack,
                    BlockKind::Exception,
                    tok,
                    &mut diagnostics,
                    &mut folding_ranges,
                );
                in_exception_block = block_stack.iter().any(|b| b.kind == BlockKind::Exception);
            }
            "MONITOR" => {
                block_stack.push(OpenBlock {
                    kind: BlockKind::Monitor,
                    line: tok.line,
                    start_col: tok.start_col,
                    end_col: tok.end_col,
                });
                if let Some(sec_sym) = current_section_sym.as_mut() {
                    sec_sym.children.push(DocumentSymbol {
                        name: "MONITOR".to_string(),
                        detail: "Monitor Block".to_string(),
                        kind: SymbolKind::Monitor,
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                        children: Vec::new(),
                    });
                }
            }
            "ENDMONITOR" | "END_MONITOR" => close_block(
                &mut block_stack,
                BlockKind::Monitor,
                tok,
                &mut diagnostics,
                &mut folding_ranges,
            ),
            "EXITLOOP" => {
                if !block_stack.iter().any(|b| b.kind.is_loop()) {
                    diagnostics.push(Diagnostic {
                        code: "HLBL010".to_string(),
                        severity: Severity::Error,
                        message: "'EXITLOOP' can only be used inside a WHILE, FOR, or REPEAT loop.".to_string(),
                        line: tok.line,
                        start_col: tok.start_col,
                        end_line: tok.end_line,
                        end_col: tok.end_col,
                    });
                }
            }
            "DISABLE" | "ENABLE" => {
                if idx + 1 < code_tokens.len() && code_tokens[idx + 1].kind == TokenKind::Identifier
                {
                    skip_ident_indices.insert(idx + 1);
                }
            }
            "GOTO" => {
                if idx + 1 < code_tokens.len() {
                    let target = code_tokens[idx + 1];
                    let target_name = if target.kind == TokenKind::StatementLabel {
                        strip_label_delimiters(&target.text).to_ascii_uppercase()
                    } else {
                        target.upper.clone()
                    };
                    if target.kind == TokenKind::Identifier || target.kind == TokenKind::StatementLabel
                    {
                        skip_ident_indices.insert(idx + 1);
                        used_identifiers.insert(target_name.clone());
                        goto_refs.push((target_name, target.line, target.start_col, target.end_col));
                    }
                }
            }
            "CALL" => {
                if idx + 1 < code_tokens.len() && code_tokens[idx + 1].kind == TokenKind::Identifier
                {
                    let target = code_tokens[idx + 1];
                    skip_ident_indices.insert(idx + 1);
                    used_identifiers.insert(target.upper.clone());
                    call_refs.push((
                        target.upper.clone(),
                        target.line,
                        target.start_col,
                        target.end_col,
                    ));
                }
            }
            _ => {
                if tok.kind == TokenKind::Identifier
                    && section == ActiveSection::Statements
                    && !skip_ident_indices.contains(&idx)
                {
                    used_identifiers.insert(tok.upper.clone());
                    ident_refs.push((tok, current_subroutine.clone()));
                }
            }
        }

        idx += 1;
    }

    // Flush final section
    flush_section(
        &mut current_section_sym,
        &mut section_symbols,
        &mut folding_ranges,
        total_lines.saturating_sub(1),
    );

    // Sequence header / ENDSEQUENCE consistency (HLBL003)
    if has_seq_header && !has_endsequence {
        let h = seq_header_tok.unwrap();
        diagnostics.push(Diagnostic {
            code: "HLBL003".to_string(),
            severity: Severity::Error,
            message: format!(
                "Sequence '{}' is missing a closing 'ENDSEQUENCE' statement.",
                if seq_name.is_empty() { h.text.as_str() } else { seq_name.as_str() }
            ),
            line: h.line,
            start_col: h.start_col,
            end_line: h.end_line,
            end_col: h.end_col,
        });
    } else if !has_seq_header && (has_endsequence || seen_main_statements) {
        diagnostics.push(Diagnostic {
            code: "HLBL003".to_string(),
            severity: Severity::Warning,
            message: "Missing sequence block header (INDEPENDENT_SEQUENCE, DEPENDENT_SEQUENCE, EXCEPTION_SEQUENCE, or MONITOR_SEQUENCE).".to_string(),
            line: 0,
            start_col: 0,
            end_line: 0,
            end_col: 1,
        });
    }

    // Report any unclosed control blocks (HLBL004)
    for open in block_stack {
        diagnostics.push(Diagnostic {
            code: "HLBL004".to_string(),
            severity: Severity::Error,
            message: format!(
                "Unclosed '{}' block — missing '{}'.",
                open.kind.open_name(),
                open.kind.expected_close()
            ),
            line: open.line,
            start_col: open.start_col,
            end_line: open.line,
            end_col: open.end_col,
        });
    }

    // Report any unclosed '(' or '[' (HLBL004)
    for (ch, ln, sc, ec) in paren_stack {
        diagnostics.push(Diagnostic {
            code: "HLBL004".to_string(),
            severity: Severity::Error,
            message: format!(
                "Unclosed '{}' delimiter — missing '{}'.",
                ch,
                if ch == '(' { ')' } else { ']' }
            ),
            line: ln,
            start_col: sc,
            end_line: ln,
            end_col: ec,
        });
    }

    // Check GOTO targets (HLBL008)
    for (target_upper, ln, sc, ec) in goto_refs {
        if !declared_labels.contains_key(&target_upper) {
            diagnostics.push(Diagnostic {
                code: "HLBL008".to_string(),
                severity: Severity::Error,
                message: format!(
                    "GOTO target '{}' is not defined (expected '<<{}>>').",
                    target_upper, target_upper
                ),
                line: ln,
                start_col: sc,
                end_line: ln,
                end_col: ec,
            });
        }
    }

    // Check CALL targets (HLBL009)
    for (sub_upper, ln, sc, ec) in call_refs {
        if !declared_subs.contains_key(&sub_upper) {
            diagnostics.push(Diagnostic {
                code: "HLBL009".to_string(),
                severity: Severity::Error,
                message: format!(
                    "CALL references undefined subroutine '{}'.",
                    sub_upper
                ),
                line: ln,
                start_col: sc,
                end_line: ln,
                end_col: ec,
            });
        }
    }

    // Check undeclared identifiers/variables used in STATEMENTS & CONSTANTS (HLBL017)
    for (tok, ref_scope) in ident_refs {
        let in_block = declared_names_block.contains_key(&tok.upper);
        let in_sub = ref_scope
            .as_ref()
            .and_then(|s| declared_names_sub.get(s))
            .map(|set| set.contains(&tok.upper))
            .unwrap_or(false);
        let is_macro = defined_macros.contains(&tok.upper);
        let is_exc = declared_exceptions.contains(&tok.upper);
        let is_sub_name = declared_subs.contains_key(&tok.upper);

        if !in_block && !in_sub && !is_macro && !is_exc && !is_sub_name {
            // Check if declared locally in a different subroutine
            let in_other_sub = declared_names_sub
                .iter()
                .find(|(sub_name, set)| {
                    Some(*sub_name) != ref_scope.as_ref() && set.contains(&tok.upper)
                })
                .map(|(sub_name, _)| sub_name.clone());

            let msg = if let Some(other_sub) = in_other_sub {
                format!(
                    "Variable '{}' is local to subroutine '{}' and is not in scope here.",
                    tok.text, other_sub
                )
            } else {
                // Collect in-scope candidate names + HLBL keywords for a helpful suggestion
                let mut candidates: Vec<&str> = decls
                    .iter()
                    .filter(|d| d.scope.is_none() || d.scope == ref_scope)
                    .map(|d| d.name.as_str())
                    .collect();
                for entry in SPEC_ENTRIES {
                    candidates.push(entry.name);
                }
                if let Some(suggestion) = suggest_similar(&tok.upper, candidates.into_iter()) {
                    format!(
                        "Undeclared variable or identifier '{}' (not declared in CONSTANTS, VARIABLES, or USER_LABELS). Did you mean '{}'?",
                        tok.text, suggestion
                    )
                } else {
                    format!(
                        "Undeclared variable or identifier '{}' (not declared in CONSTANTS, VARIABLES, or USER_LABELS).",
                        tok.text
                    )
                }
            };

            diagnostics.push(Diagnostic {
                code: "HLBL017".to_string(),
                severity: Severity::Error,
                message: msg,
                line: tok.line,
                start_col: tok.start_col,
                end_line: tok.end_line,
                end_col: tok.end_col,
            });
        }
    }

    // Pass 2: Line-level statement checks (HLBL013, HLBL014, HLBL018, HLBL019, HLBL020, HLBL021)
    check_statement_lines(&code_tokens, &declared_names_block, &mut diagnostics);

    // Unused hints (HLBL016)
    for d in &decls {
        if matches!(
            d.kind,
            SymbolKind::Constant | SymbolKind::Variable | SymbolKind::StatementLabel
        ) && !used_identifiers.contains(&d.upper)
        {
            diagnostics.push(Diagnostic {
                code: "HLBL016".to_string(),
                severity: Severity::Hint,
                message: format!("Declared {} '{}' is never referenced.", match d.kind {
                    SymbolKind::Constant => "constant",
                    SymbolKind::Variable => "variable",
                    _ => "statement label",
                }, d.name),
                line: d.line,
                start_col: d.start_col,
                end_line: d.end_line,
                end_col: d.end_col,
            });
        }
    }

    // Build top-level document symbols tree
    if let Some(h) = seq_header_tok {
        symbols.push(DocumentSymbol {
            name: if seq_name.is_empty() {
                h.upper.clone()
            } else {
                seq_name.clone()
            },
            detail: h.upper.clone(),
            kind: SymbolKind::Sequence,
            line: h.line,
            start_col: h.start_col,
            end_line: total_lines.saturating_sub(1),
            end_col: 0,
            children: section_symbols,
        });
    } else {
        symbols = section_symbols;
    }

    // Build semantic tokens (enriching identifiers with declared roles!)
    let mut decl_kind_map: HashMap<String, SymbolKind> = HashMap::new();
    for d in &decls {
        decl_kind_map.entry(d.upper.clone()).or_insert(d.kind);
    }

    let mut semantic_tokens = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        // Multi-line comments/strings get emitted on their start line (or skipped if multi-line; Monarch/TextMate handles multiline cleanly, while single-line semantic tokens enrich identifiers/keywords)
        if tok.end_line != tok.line {
            continue;
        }
        let len = tok.end_col.saturating_sub(tok.start_col);
        if len == 0 {
            continue;
        }
        let token_type = match tok.kind {
            TokenKind::Comment => "comment",
            TokenKind::String => "string",
            TokenKind::Preprocessor => "macro",
            TokenKind::StatementLabel => "label",
            TokenKind::StepLabel => "stepLabel",
            TokenKind::OmReference => "omReference",
            TokenKind::IoParam => "ioParam",
            TokenKind::Number => "number",
            TokenKind::KeywordHeader => "keyword",
            TokenKind::KeywordSection => "section",
            TokenKind::KeywordControl => "control",
            TokenKind::KeywordCommand => "command",
            TokenKind::KeywordType => "type",
            TokenKind::KeywordBuiltin => "function",
            TokenKind::KeywordSystemVar => "systemVar",
            TokenKind::KeywordOperator => "operator",
            TokenKind::BooleanLiteral => "boolean",
            TokenKind::Operator => "operator",
            TokenKind::Punctuation => "punctuation",
            TokenKind::Unknown => "operator",
            TokenKind::Identifier => match decl_kind_map.get(&tok.upper) {
                Some(SymbolKind::Constant) => "constant",
                Some(SymbolKind::Variable) => "variable",
                Some(SymbolKind::UserLabel) => "userLabel",
                Some(SymbolKind::Subroutine) => "subroutine",
                Some(SymbolKind::Parameter) => "parameter",
                Some(SymbolKind::StatementLabel) => "label",
                _ => "identifier",
            },
        };
        semantic_tokens.push(SemanticToken {
            line: tok.line,
            start_col: tok.start_col,
            length: len,
            token_type: token_type.to_string(),
        });
    }

    // Sort diagnostics by line then start_col
    diagnostics.sort_by_key(|d| (d.line, d.start_col));

    for d in &diagnostics {
        match d.severity {
            Severity::Error => stats.errors += 1,
            Severity::Warning => stats.warnings += 1,
            _ => {}
        }
    }

    InternalAnalysis {
        result: AnalysisResult {
            diagnostics,
            symbols,
            folding_ranges,
            semantic_tokens,
            stats,
        },
        decls,
        tokens,
    }
}

fn close_block(
    stack: &mut Vec<OpenBlock>,
    expected_kind: BlockKind,
    close_tok: &Token,
    diagnostics: &mut Vec<Diagnostic>,
    folding_ranges: &mut Vec<FoldingRange>,
) {
    if let Some(pos) = stack.iter().rposition(|b| b.kind == expected_kind) {
        // Pop any inner unclosed blocks first as errors
        while stack.len() > pos + 1 {
            let unclosed = stack.pop().unwrap();
            diagnostics.push(Diagnostic {
                code: "HLBL004".to_string(),
                severity: Severity::Error,
                message: format!(
                    "Unclosed '{}' block before '{}' (expected '{}').",
                    unclosed.kind.open_name(),
                    close_tok.text,
                    unclosed.kind.expected_close()
                ),
                line: unclosed.line,
                start_col: unclosed.start_col,
                end_line: unclosed.line,
                end_col: unclosed.end_col,
            });
        }
        let open = stack.pop().unwrap();
        if close_tok.line > open.line {
            folding_ranges.push(FoldingRange {
                start_line: open.line,
                end_line: close_tok.line,
                kind: "region".to_string(),
            });
        }
    } else {
        diagnostics.push(Diagnostic {
            code: "HLBL005".to_string(),
            severity: Severity::Error,
            message: format!(
                "Unexpected '{}' with no matching '{}'.",
                close_tok.text,
                expected_kind.open_name()
            ),
            line: close_tok.line,
            start_col: close_tok.start_col,
            end_line: close_tok.end_line,
            end_col: close_tok.end_col,
        });
    }
}

fn check_statement_lines(
    code_tokens: &[&Token],
    declared_names_block: &HashMap<String, (SymbolKind, u32)>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Group non-comment tokens by line
    let mut lines_map: Vec<(u32, Vec<&Token>)> = Vec::new();
    for &t in code_tokens {
        if let Some((ln, vec)) = lines_map.last_mut() {
            if *ln == t.line {
                vec.push(t);
                continue;
            }
        }
        lines_map.push((t.line, vec![t]));
    }

    let mut in_statements = false;
    let mut paren_depth: i32 = 0;

    for (line_idx, &(ln, ref line_toks)) in lines_map.iter().enumerate() {
        let first = line_toks[0];
        let last = line_toks[line_toks.len() - 1];
        let fu = first.upper.as_str();
        let lu = last.upper.as_str();

        // Track paren depth across lines to skip multi-line calls/expressions
        let start_paren_depth = paren_depth;
        for t in line_toks {
            if t.text == "(" || t.text == "[" {
                paren_depth += 1;
            } else if t.text == ")" || t.text == "]" {
                paren_depth -= 1;
            }
        }

        if matches!(fu, "STATEMENTS" | "BEGIN" | "BLOCK_EXCEPTION" | "EXCEPTION") {
            in_statements = true;
            continue;
        }
        if matches!(
            fu,
            "CONSTANTS"
                | "CONST"
                | "VARIABLES"
                | "VAR"
                | "USER_LABELS"
                | "SUBROUTINES"
                | "ENDSEQUENCE"
                | "ENDSUBROUTINE"
                | "END_SUBROUTINE"
                | "INDEPENDENT_SEQUENCE"
                | "DEPENDENT_SEQUENCE"
                | "EXCEPTION_SEQUENCE"
                | "MONITOR_SEQUENCE"
        ) {
            in_statements = false;
            continue;
        }

        if !in_statements || start_paren_depth > 0 || paren_depth > 0 {
            continue;
        }

        // Check if next line continues this header/expression
        let next_first_upper = lines_map
            .get(line_idx + 1)
            .map(|(_, nt)| nt[0].upper.as_str())
            .unwrap_or("");
        let next_continues = matches!(
            next_first_upper,
            "THEN" | "DO" | "AFTER" | "AND" | "OR" | "XOR" | "+" | "-" | "*" | "/" | ";"
        );

        // HLBL018 & HLBL020: Structural checks for IF/ELSEIF/WHILE/FOR/WHEN headers
        if matches!(fu, "IF" | "ELSEIF") && !next_continues {
            if let Some(then_pos) = line_toks.iter().position(|t| t.upper == "THEN") {
                if then_pos == 1 {
                    diagnostics.push(Diagnostic {
                        code: "HLBL020".to_string(),
                        severity: Severity::Error,
                        message: format!("Missing condition expression between '{}' and 'THEN'.", first.text),
                        line: first.line,
                        start_col: first.start_col,
                        end_line: line_toks[then_pos].end_line,
                        end_col: line_toks[then_pos].end_col,
                    });
                }
            } else {
                diagnostics.push(Diagnostic {
                    code: "HLBL018".to_string(),
                    severity: Severity::Error,
                    message: format!("'{}' statement is missing 'THEN'.", first.text),
                    line: first.line,
                    start_col: first.start_col,
                    end_line: last.end_line,
                    end_col: last.end_col,
                });
            }
        } else if matches!(fu, "WHILE" | "WHEN") && !next_continues {
            if let Some(do_pos) = line_toks.iter().position(|t| t.upper == "DO") {
                if do_pos == 1 {
                    diagnostics.push(Diagnostic {
                        code: "HLBL020".to_string(),
                        severity: Severity::Error,
                        message: format!("Missing condition expression between '{}' and 'DO'.", first.text),
                        line: first.line,
                        start_col: first.start_col,
                        end_line: line_toks[do_pos].end_line,
                        end_col: line_toks[do_pos].end_col,
                    });
                }
            } else {
                diagnostics.push(Diagnostic {
                    code: "HLBL018".to_string(),
                    severity: Severity::Error,
                    message: format!("'{}' statement is missing 'DO'.", first.text),
                    line: first.line,
                    start_col: first.start_col,
                    end_line: last.end_line,
                    end_col: last.end_col,
                });
            }
        } else if fu == "FOR" && !next_continues {
            let has_assign = line_toks.iter().any(|t| t.text == ":=");
            let has_bound = line_toks.iter().any(|t| matches!(t.upper.as_str(), "TO" | "DOWNTO"));
            let has_do = line_toks.iter().any(|t| t.upper == "DO");
            if !has_assign || !has_bound || !has_do {
                diagnostics.push(Diagnostic {
                    code: "HLBL018".to_string(),
                    severity: Severity::Error,
                    message: "Malformed FOR loop header (expected: FOR <var> := <start> TO|DOWNTO <end> DO).".to_string(),
                    line: first.line,
                    start_col: first.start_col,
                    end_line: last.end_line,
                    end_col: last.end_col,
                });
            }
        }

        // HLBL020 & HLBL021: Assignment checks (missing RHS, assigning to CONSTANT or read-only sysvar)
        if let Some(assign_pos) = line_toks.iter().position(|t| t.text == ":=") {
            if fu != "FOR" {
                // Missing RHS expression (e.g., `x := ;` or `x :=`)
                if assign_pos + 1 >= line_toks.len() || line_toks[assign_pos + 1].text == ";" {
                    let atok = line_toks[assign_pos];
                    diagnostics.push(Diagnostic {
                        code: "HLBL020".to_string(),
                        severity: Severity::Error,
                        message: "Missing expression on right-hand side of ':=' assignment.".to_string(),
                        line: atok.line,
                        start_col: atok.start_col,
                        end_line: atok.end_line,
                        end_col: atok.end_col,
                    });
                }

                // Assigning to a declared CONSTANT or read-only system variable
                if first.kind == TokenKind::KeywordSystemVar && is_readonly_sysvar(fu) {
                    diagnostics.push(Diagnostic {
                        code: "HLBL021".to_string(),
                        severity: Severity::Error,
                        message: format!(
                            "Cannot assign to read-only Foxboro system variable '{}'.",
                            first.text
                        ),
                        line: first.line,
                        start_col: first.start_col,
                        end_line: first.end_line,
                        end_col: first.end_col,
                    });
                } else if first.kind == TokenKind::Identifier {
                    if let Some((SymbolKind::Constant, _)) = declared_names_block.get(&first.upper) {
                        diagnostics.push(Diagnostic {
                            code: "HLBL021".to_string(),
                            severity: Severity::Error,
                            message: format!(
                                "Cannot assign to constant '{}' declared in CONSTANTS.",
                                first.text
                            ),
                            line: first.line,
                            start_col: first.start_col,
                            end_line: first.end_line,
                            end_col: first.end_col,
                        });
                    }
                }
            }
        }

        // HLBL014: Assignment with '=' instead of ':=' at statement start (e.g., `x = 5;` or `x[i] = 5;`)
        // HLBL019: Bare invalid statement starting with an identifier that isn't an assignment
        if matches!(
            first.kind,
            TokenKind::Identifier | TokenKind::IoParam | TokenKind::OmReference
        ) {
            let mut op_pos = 1usize;
            if op_pos < line_toks.len() && line_toks[op_pos].text == "[" {
                while op_pos < line_toks.len() && line_toks[op_pos].text != "]" {
                    op_pos += 1;
                }
                op_pos += 1;
            }
            if op_pos < line_toks.len() && line_toks[op_pos].text == "=" {
                let eq = line_toks[op_pos];
                diagnostics.push(Diagnostic {
                    code: "HLBL014".to_string(),
                    severity: Severity::Warning,
                    message: "Found '=' in assignment position; HLBL uses ':=' for assignment ('=' is equality comparison).".to_string(),
                    line: eq.line,
                    start_col: eq.start_col,
                    end_line: eq.end_line,
                    end_col: eq.end_col,
                });
            } else if (op_pos >= line_toks.len() || line_toks[op_pos].text != ":=")
                && !next_continues
                && !matches!(next_first_upper, ":=" | "=")
            {
                diagnostics.push(Diagnostic {
                    code: "HLBL019".to_string(),
                    severity: Severity::Error,
                    message: format!(
                        "Invalid statement starting with '{}' — expected assignment (':='), CALL, GOTO, or a valid HLBL command.",
                        first.text
                    ),
                    line: first.line,
                    start_col: first.start_col,
                    end_line: last.end_line,
                    end_col: last.end_col,
                });
            }
        }

        // HLBL013: Missing terminating semicolon on single-line statements
        // Skip block headers/openers, labels, and lines continued onto the next line
        let is_non_semicolon_line = matches!(
            first.kind,
            TokenKind::StatementLabel | TokenKind::StepLabel
        ) || matches!(
            fu,
            "IF" | "ELSEIF"
                | "ELSE"
                | "WHILE"
                | "FOR"
                | "REPEAT"
                | "CASES"
                | "WHEN"
                | "MONITOR"
                | "ENDMONITOR"
                | "END_MONITOR"
                | "EXCEPTION"
                | "BLOCK_EXCEPTION"
                | "ENDEXCEPTION"
                | "END_EXCEPTION"
                | "SUBROUTINE"
        ) || matches!(lu, "THEN" | "DO" | "ELSE" | "AND" | "OR" | "XOR" | "NOT")
            || matches!(
                last.text.as_str(),
                ";" | "," | "+" | "-" | "*" | "/" | ":=" | "=" | "<>" | "<" | "<=" | ">" | ">=" | "(" | "["
            );

        if !is_non_semicolon_line && !next_continues {
            let is_stmt_line = matches!(
                fu,
                "CALL"
                    | "GOTO"
                    | "WAIT"
                    | "SENDMSG"
                    | "SENDCONF"
                    | "ACTIVATE"
                    | "DEACTIVATE"
                    | "START_TIMER"
                    | "STOP_TIMER"
                    | "SET_SBXS"
                    | "SET_ARRAY"
                    | "MULT_ARRAY"
                    | "DISABLE"
                    | "ENABLE"
                    | "EXIT"
                    | "EXITLOOP"
                    | "ABORT"
                    | "RETRY"
                    | "RETURN"
                    | "ENDIF"
                    | "END_IF"
                    | "ENDWHILE"
                    | "END_WHILE"
                    | "ENDFOR"
                    | "END_FOR"
                    | "ENDCASE"
                    | "END_CASE"
                    | "UNTIL"
            ) || line_toks.iter().any(|t| t.text == ":=");

            if is_stmt_line {
                diagnostics.push(Diagnostic {
                    code: "HLBL013".to_string(),
                    severity: Severity::Warning,
                    message: format!(
                        "Statement on line {} appears to be missing a terminating semicolon ';'.",
                        ln + 1
                    ),
                    line: last.line,
                    start_col: last.start_col,
                    end_line: last.end_line,
                    end_col: last.end_col,
                });
            }
        }
    }
}

pub fn analyze(source: &str) -> AnalysisResult {
    analyze_internal(source).result
}

pub fn hover_at(source: &str, line: u32, col: u32) -> Option<HoverInfo> {
    let internal = analyze_internal(source);
    let tok = internal.tokens.iter().find(|t| {
        t.line == line && col >= t.start_col && col <= t.end_col
    })?;

    // 1. OM Reference breakdown
    if tok.kind == TokenKind::OmReference {
        let (comp, blk, param, warns) = parse_om_parts(&tok.text);
        let is_same_compound = tok.text.starts_with("::") && comp.is_none();
        let header = if is_same_compound {
            format!("**Same-Compound External OM Connection** `{}`\n\n", tok.text)
        } else {
            format!("**External OM Connection** `{}`\n\n", tok.text)
        };
        let mut md = header;
        if is_same_compound {
            md.push_str("- **Compound:** *Same compound (`::`)*\n");
        } else if let Some(c) = comp {
            md.push_str(&format!("- **Compound:** `{}`\n", c));
        }
        if let Some(b) = blk {
            md.push_str(&format!("- **Block:** `{}`\n", b));
        }
        if let Some(p) = param {
            md.push_str(&format!("- **Parameter:** `{}`\n", p));
        }
        if !warns.is_empty() {
            md.push_str("\n**Warnings:**\n");
            for w in warns {
                md.push_str(&format!("- {}\n", w));
            }
        }
        return Some(HoverInfo {
            title: tok.text.clone(),
            category: if is_same_compound {
                "Same-Compound OM Reference".to_string()
            } else {
                "OM Reference".to_string()
            },
            markdown: md,
            line: tok.line,
            start_col: tok.start_col,
            end_line: tok.end_line,
            end_col: tok.end_col,
        });
    }

    // 2. Standard Block I/O parameter
    if tok.kind == TokenKind::IoParam {
        if let Some(info) = parse_io_param(&tok.text) {
            let status = if info.valid {
                "Valid"
            } else {
                "OUT OF RANGE"
            };
            let md = format!(
                "**Foxboro Block I/O Parameter** `{}` ({})\n\n- **Type:** `{}`\n- **Description:** {}\n- **Index:** {} (max {})",
                tok.text, status, info.data_type, info.description, info.index, info.max_index
            );
            return Some(HoverInfo {
                title: tok.text.clone(),
                category: "Block I/O Parameter".to_string(),
                markdown: md,
                line: tok.line,
                start_col: tok.start_col,
                end_line: tok.end_line,
                end_col: tok.end_col,
            });
        }
    }

    // 3. Labels
    if tok.kind == TokenKind::StatementLabel {
        let clean = strip_label_delimiters(&tok.text);
        return Some(HoverInfo {
            title: tok.text.clone(),
            category: "Statement Label".to_string(),
            markdown: format!(
                "**Statement Label** `<<{}>>`\n\nJump destination targeted by `GOTO {};` or `WAIT UNTIL ... AFTER ... GOTO {};`.",
                clean, clean, clean
            ),
            line: tok.line,
            start_col: tok.start_col,
            end_line: tok.end_line,
            end_col: tok.end_col,
        });
    }

    if tok.kind == TokenKind::StepLabel {
        let clean = strip_label_delimiters(&tok.text);
        return Some(HoverInfo {
            title: tok.text.clone(),
            category: "Step Label".to_string(),
            markdown: format!(
                "**Operator Step Label** `$${}$$\n\nUpdates the sequence block's active step display string for FoxView / operator workstations.",
                clean
            ),
            line: tok.line,
            start_col: tok.start_col,
            end_line: tok.end_line,
            end_col: tok.end_col,
        });
    }

    // 4. Built-in B0400DF keyword / function / type / system variable
    if let Some(entry) = lookup_spec(&tok.text) {
        let mut md = format!(
            "```hlbl\n{}\n```\n\n{}\n",
            entry.signature, entry.summary
        );
        if !entry.example.is_empty() {
            md.push_str(&format!("\n**Example:**\n```hlbl\n{}\n```\n", entry.example));
        }
        if !entry.note.is_empty() {
            md.push_str(&format!("\n*Note:* {}", entry.note));
        }
        return Some(HoverInfo {
            title: entry.name.to_string(),
            category: entry.category.to_string(),
            markdown: md,
            line: tok.line,
            start_col: tok.start_col,
            end_line: tok.end_line,
            end_col: tok.end_col,
        });
    }

    // 5. User-declared Constant / Variable / UserLabel / Subroutine / StatementLabel
    if let Some(decl) = internal.decls.iter().find(|d| d.upper == tok.upper) {
        let kind_label = match decl.kind {
            SymbolKind::Constant => "Constant",
            SymbolKind::Variable => "Variable",
            SymbolKind::UserLabel => "User Label",
            SymbolKind::Subroutine => "Subroutine",
            SymbolKind::Parameter => "Subroutine Parameter",
            SymbolKind::StatementLabel => "Statement Label",
            _ => "Symbol",
        };
        let md = format!(
            "**{}** `{}`\n\n- **Definition:** `{}`\n- **Declared on line:** {}",
            kind_label,
            decl.name,
            decl.detail,
            decl.line + 1
        );
        return Some(HoverInfo {
            title: decl.name.clone(),
            category: kind_label.to_string(),
            markdown: md,
            line: tok.line,
            start_col: tok.start_col,
            end_line: tok.end_line,
            end_col: tok.end_col,
        });
    }

    None
}

pub fn definition_at(source: &str, line: u32, col: u32) -> Option<LocationRange> {
    let internal = analyze_internal(source);
    let tok = internal.tokens.iter().find(|t| {
        t.line == line && col >= t.start_col && col <= t.end_col
    })?;

    let lookup_upper = if tok.kind == TokenKind::StatementLabel {
        strip_label_delimiters(&tok.text).to_ascii_uppercase()
    } else {
        tok.upper.clone()
    };

    let decl = internal.decls.iter().find(|d| d.upper == lookup_upper)?;
    Some(LocationRange {
        line: decl.line,
        start_col: decl.start_col,
        end_line: decl.end_line,
        end_col: decl.end_col,
    })
}

pub fn completions_at(source: &str, line: u32, col: u32) -> Vec<CompletionItem> {
    let internal = analyze_internal(source);

    // Determine immediate previous non-comment token on or before cursor
    let prev_tok = internal
        .tokens
        .iter()
        .rev()
        .find(|t| {
            !matches!(t.kind, TokenKind::Comment)
                && (t.line < line || (t.line == line && t.end_col <= col))
        });

    let mut items: Vec<CompletionItem> = Vec::new();

    // Context 1: After GOTO -> suggest declared <<labels>>
    if let Some(prev) = prev_tok {
        if prev.upper == "GOTO" {
            for d in &internal.decls {
                if d.kind == SymbolKind::StatementLabel {
                    items.push(CompletionItem {
                        label: d.name.clone(),
                        kind: "label".to_string(),
                        detail: format!("Statement Label (line {})", d.line + 1),
                        documentation: format!("Jump to <<{}>>", d.name),
                        insert_text: d.name.clone(),
                        is_snippet: false,
                    });
                }
            }
            return items;
        }

        // Context 2: After CALL -> suggest declared SUBROUTINEs
        if prev.upper == "CALL" {
            for d in &internal.decls {
                if d.kind == SymbolKind::Subroutine {
                    items.push(CompletionItem {
                        label: d.name.clone(),
                        kind: "function".to_string(),
                        detail: d.detail.clone(),
                        documentation: format!("Call subroutine declared on line {}", d.line + 1),
                        insert_text: format!("{}($0)", d.name),
                        is_snippet: true,
                    });
                }
            }
            return items;
        }

        // Context 3: After ':' in VARIABLES -> suggest data types
        if prev.text == ":" {
            for entry in SPEC_ENTRIES.iter().filter(|e| e.category == "Data Type") {
                items.push(CompletionItem {
                    label: entry.name.to_string(),
                    kind: "type".to_string(),
                    detail: entry.signature.to_string(),
                    documentation: entry.summary.to_string(),
                    insert_text: entry.name.to_string(),
                    is_snippet: false,
                });
            }
            // Also include common Foxboro I/O prefixes for USER_LABELS
            for (lbl, desc) in [
                ("BI0001", "Boolean Input (BI0001–BI0024)"),
                ("BO0001", "Boolean Output (BO0001–BO0016)"),
                ("RI0001", "Real Input (RI0001–RI0015)"),
                ("RO0001", "Real Output (RO0001–RO0015)"),
                ("II0001", "Integer Input (II0001–II0008)"),
                ("IO0001", "Integer Output (IO0001–IO0005)"),
                ("SN0001", "String/Sequence Name (SN0001–SN0010)"),
                (":COMPOUND:BLOCK.PARAM", "Unsecured OM Reference"),
            ] {
                items.push(CompletionItem {
                    label: lbl.to_string(),
                    kind: "property".to_string(),
                    detail: desc.to_string(),
                    documentation: desc.to_string(),
                    insert_text: lbl.to_string(),
                    is_snippet: false,
                });
            }
            return items;
        }
    }

    // General completions: User-declared symbols first
    let mut seen: HashSet<String> = HashSet::new();
    for d in &internal.decls {
        if !seen.insert(d.upper.clone()) {
            continue;
        }
        let kind = match d.kind {
            SymbolKind::Constant => "constant",
            SymbolKind::Variable => "variable",
            SymbolKind::UserLabel => "property",
            SymbolKind::Subroutine => "function",
            SymbolKind::Parameter => "variable",
            SymbolKind::StatementLabel => "label",
            _ => "variable",
        };
        items.push(CompletionItem {
            label: d.name.clone(),
            kind: kind.to_string(),
            detail: d.detail.clone(),
            documentation: format!("Declared on line {}", d.line + 1),
            insert_text: d.name.clone(),
            is_snippet: false,
        });
    }

    // Snippets
    for snip in SNIPPETS {
        items.push(CompletionItem {
            label: snip.label.to_string(),
            kind: "snippet".to_string(),
            detail: snip.detail.to_string(),
            documentation: snip.documentation.to_string(),
            insert_text: snip.insert_text.to_string(),
            is_snippet: true,
        });
    }

    // Keywords, Commands, Built-in Functions, System Variables, Types
    for entry in SPEC_ENTRIES {
        let kind = match entry.category {
            "Built-in Function" => "function",
            "Data Type" => "type",
            "System Variable" | "System Variable (Reserved)" => "constant",
            "Operator" => "operator",
            _ => "keyword",
        };
        items.push(CompletionItem {
            label: entry.name.to_string(),
            kind: kind.to_string(),
            detail: entry.signature.to_string(),
            documentation: entry.summary.to_string(),
            insert_text: entry.name.to_string(),
            is_snippet: false,
        });
    }

    items
}

/// Formats Foxboro HLBL source code with clean 4-space structural indentation.
pub fn format_hlbl(source: &str) -> String {
    let mut out = Vec::new();
    let mut indent: usize = 0;
    let mut in_section = false;
    let mut in_subroutine = false;
    let mut in_block_comment = false;

    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }

        // Preserve preprocessor directives at column 0
        if trimmed.starts_with('#') {
            out.push(trimmed.to_string());
            continue;
        }

        // Track multi-line comments cleanly without distorting inner text
        if in_block_comment {
            out.push(raw_line.trim_end().to_string());
            if trimmed.contains('}') || trimmed.contains("*/") || trimmed.contains("*)") {
                in_block_comment = false;
            }
            continue;
        }
        if (trimmed.starts_with('{') && !trimmed.contains('}'))
            || (trimmed.starts_with("/*") && !trimmed.contains("*/"))
            || (trimmed.starts_with("(*") && !trimmed.contains("*)"))
        {
            out.push(format!("{}{}", "    ".repeat(indent), trimmed));
            in_block_comment = true;
            continue;
        }

        // Extract leading keyword (uppercase)
        let first_word = trimmed
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();

        // Top-level headers & ENDSEQUENCE
        if matches!(
            first_word.as_str(),
            "INDEPENDENT_SEQUENCE"
                | "DEPENDENT_SEQUENCE"
                | "EXCEPTION_SEQUENCE"
                | "MONITOR_SEQUENCE"
                | "ENDSEQUENCE"
        ) {
            indent = 0;
            in_section = false;
            in_subroutine = false;
            out.push(trimmed.to_string());
            continue;
        }

        // Top-level sections vs subroutine-local sections
        if matches!(
            first_word.as_str(),
            "CONSTANTS" | "CONST" | "VARIABLES" | "VAR" | "USER_LABELS" | "SUBROUTINES" | "STATEMENTS" | "BEGIN"
        ) {
            if in_subroutine {
                out.push(format!("    {}", trimmed));
                indent = 2;
            } else {
                out.push(trimmed.to_string());
                in_section = true;
                indent = 1;
            }
            continue;
        }

        if first_word == "SUBROUTINE" {
            in_subroutine = true;
            out.push(format!("    {}", trimmed));
            indent = 2;
            continue;
        }

        if matches!(first_word.as_str(), "ENDSUBROUTINE" | "END_SUBROUTINE") {
            in_subroutine = false;
            out.push(format!("    {}", trimmed));
            indent = if in_section { 1 } else { 0 };
            continue;
        }

        // Dedent before closing or mid-block keywords
        let is_dedent_before = matches!(
            first_word.as_str(),
            "ENDIF"
                | "END_IF"
                | "ELSEIF"
                | "ELSE"
                | "ENDWHILE"
                | "END_WHILE"
                | "ENDFOR"
                | "END_FOR"
                | "UNTIL"
                | "ENDCASE"
                | "END_CASE"
                | "ENDEXCEPTION"
                | "END_EXCEPTION"
                | "ENDMONITOR"
                | "END_MONITOR"
        );
        let min_indent = if in_subroutine {
            2
        } else if in_section {
            1
        } else {
            0
        };
        if is_dedent_before && indent > min_indent {
            indent -= 1;
        }

        out.push(format!("{}{}", "    ".repeat(indent), trimmed));

        // Indent after block openers
        let is_indent_after = matches!(
            first_word.as_str(),
            "IF" | "ELSEIF"
                | "ELSE"
                | "WHILE"
                | "FOR"
                | "REPEAT"
                | "CASES"
                | "EXCEPTION"
                | "BLOCK_EXCEPTION"
                | "MONITOR"
        ) && !trimmed.to_ascii_uppercase().contains("ENDIF")
            && !trimmed.to_ascii_uppercase().contains("ENDWHILE")
            && !trimmed.to_ascii_uppercase().contains("ENDFOR");

        if is_indent_after {
            indent += 1;
        }
    }

    let mut result = out.join("\n");
    if !result.ends_with('\n') {
        result.push('\n');
    }
    result
}
