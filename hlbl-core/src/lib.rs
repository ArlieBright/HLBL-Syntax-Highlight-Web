pub mod analyzer;
pub mod lexer;
pub mod spec;

use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct SpecCatalog<'a> {
    version: &'a str,
    entries: &'a [spec::SpecEntry],
    snippets: &'a [spec::SnippetSpec],
    reserved_system_names: &'a [&'a str],
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Runs full lexical, structural, symbol, semantic-token, folding, and diagnostic analysis.
/// Returns JSON-serialized `AnalysisResult`.
#[wasm_bindgen]
pub fn analyze_json(source: &str) -> String {
    let result = analyzer::analyze(source);
    serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
}

/// Returns JSON-serialized `HoverInfo` (or `"null"`) at 0-based `(line, col)`.
#[wasm_bindgen]
pub fn hover_json(source: &str, line: u32, col: u32) -> String {
    let info = analyzer::hover_at(source, line, col);
    serde_json::to_string(&info).unwrap_or_else(|_| "null".to_string())
}

/// Returns JSON-serialized `Vec<CompletionItem>` at 0-based `(line, col)`.
#[wasm_bindgen]
pub fn completions_json(source: &str, line: u32, col: u32) -> String {
    let items = analyzer::completions_at(source, line, col);
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
}

/// Returns JSON-serialized `LocationRange` (or `"null"`) for Go-to-Definition at 0-based `(line, col)`.
#[wasm_bindgen]
pub fn definition_json(source: &str, line: u32, col: u32) -> String {
    let loc = analyzer::definition_at(source, line, col);
    serde_json::to_string(&loc).unwrap_or_else(|_| "null".to_string())
}

/// Formats Foxboro HLBL source code cleanly.
#[wasm_bindgen]
pub fn format_document(source: &str) -> String {
    analyzer::format_hlbl(source)
}

/// Returns the complete Foxboro B0400DF specification catalog and snippets as JSON.
#[wasm_bindgen]
pub fn spec_catalog_json() -> String {
    let catalog = SpecCatalog {
        version: env!("CARGO_PKG_VERSION"),
        entries: spec::SPEC_ENTRIES,
        snippets: spec::SNIPPETS,
        reserved_system_names: spec::RESERVED_SYSTEM_NAMES,
    };
    serde_json::to_string(&catalog).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::Severity;

    const VALID_SAMPLE: &str = r#"
{ Valid Foxboro HLBL sample }
INDEPENDENT_SEQUENCE REACTOR_SEQ

CONSTANTS
    MAX_TEMP = 120.0;

VARIABLES
    cycles : I;
    ok     : B;

USER_LABELS
    tt_pv  : RI0001;
    xv_cmd : BO0001;
    sp_ref : :REAC1:TIC101.SPT;

SUBROUTINES
    SUBROUTINE safe_stop(reason : S);
    STATEMENTS
        xv_cmd := FALSE;
        SENDMSG(reason, 1);
    ENDSUBROUTINE

STATEMENTS
    $$INIT$$
    cycles := 0;
    ok := TRUE;
    <<LOOP_TOP>>
    WHILE ok DO
        cycles := cycles + 1;
        IF tt_pv > MAX_TEMP THEN
            CALL safe_stop("Over temp");
            EXITLOOP;
        ENDIF;
        WAIT UNTIL (tt_pv <= MAX_TEMP) AFTER 30 GOTO LOOP_TOP;
    ENDWHILE;
    sp_ref := 95.0;
ENDSEQUENCE
"#;

    #[test]
    fn valid_sample_has_no_errors_or_warnings() {
        let res = analyzer::analyze(VALID_SAMPLE);
        let errs_and_warns: Vec<_> = res
            .diagnostics
            .iter()
            .filter(|d| matches!(d.severity, Severity::Error | Severity::Warning))
            .collect();
        assert!(
            errs_and_warns.is_empty(),
            "Expected zero errors/warnings, got: {:#?}",
            errs_and_warns
        );
        assert_eq!(res.stats.constants, 1);
        assert_eq!(res.stats.variables, 2);
        assert_eq!(res.stats.user_labels, 3);
        assert_eq!(res.stats.subroutines, 1);
        assert_eq!(res.stats.step_labels, 1);
        assert_eq!(res.stats.statement_labels, 1);
        assert_eq!(res.stats.om_references, 1);
        assert_eq!(res.stats.io_parameters, 2);
    }

    #[test]
    fn catches_unterminated_comment_and_string() {
        let src = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    SENDMSG(\"unterminated, 1);\n    { unclosed comment\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL001"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL002"));
    }

    #[test]
    fn catches_unclosed_blocks_and_mismatches() {
        let src = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    IF TRUE THEN\n        WAIT 5;\n    ENDWHILE;\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL004"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL005"));
    }

    #[test]
    fn catches_reserved_system_var_redeclaration() {
        let src = "INDEPENDENT_SEQUENCE S1\nVARIABLES\n    OP_ERR : I;\n    STEPNO : I;\nSTATEMENTS\n    WAIT 1;\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        let count = res.diagnostics.iter().filter(|d| d.code == "HLBL006").count();
        assert_eq!(count, 2);
    }

    #[test]
    fn catches_undefined_goto_call_and_exitloop() {
        let src = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    GOTO NO_SUCH_LABEL;\n    CALL no_such_sub();\n    EXITLOOP;\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL008"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL009"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL010"));
    }

    #[test]
    fn catches_out_of_range_io_and_long_om_names() {
        let src = "INDEPENDENT_SEQUENCE S1\nUSER_LABELS\n    bad_bi : BI0025;\n    long_om : :VERY_LONG_COMPOUND_NAME:BLK1.MEAS;\nSTATEMENTS\n    WAIT 1;\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL011"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL012"));
    }

    #[test]
    fn catches_missing_semicolon_and_single_equals_assignment() {
        let src = "INDEPENDENT_SEQUENCE S1\nVARIABLES\n    x : I;\nSTATEMENTS\n    x = 5;\n    WAIT 10\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL014"));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL013"));
    }

    #[test]
    fn wait_until_does_not_trigger_repeat_mismatch() {
        let src = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    <<TOUT>>\n    WAIT UNTIL TRUE AFTER 10 GOTO TOUT;\nENDSEQUENCE\n";
        let res = analyzer::analyze(src);
        assert!(!res.diagnostics.iter().any(|d| d.code == "HLBL005"));
    }

    #[test]
    fn hover_and_definition_work() {
        // Hover over SENDMSG
        let lines: Vec<&str> = VALID_SAMPLE.lines().collect();
        let send_line = lines.iter().position(|l| l.contains("SENDMSG")).unwrap() as u32;
        let send_col = lines[send_line as usize].find("SENDMSG").unwrap() as u32 + 2;
        let hov = analyzer::hover_at(VALID_SAMPLE, send_line, send_col).expect("hover SENDMSG");
        assert_eq!(hov.title, "SENDMSG");

        // Go-to-definition from CALL safe_stop to SUBROUTINE safe_stop
        let call_line = lines.iter().position(|l| l.contains("CALL safe_stop")).unwrap() as u32;
        let call_col = lines[call_line as usize].find("safe_stop").unwrap() as u32 + 2;
        let def = analyzer::definition_at(VALID_SAMPLE, call_line, call_col).expect("def safe_stop");
        let decl_line = lines.iter().position(|l| l.contains("SUBROUTINE safe_stop")).unwrap() as u32;
        assert_eq!(def.line, decl_line);
    }

    #[test]
    fn contextual_completions_work() {
        let src = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    <<STEP_ONE>>\n    GOTO \nENDSEQUENCE\n";
        let items = analyzer::completions_at(src, 3, 9);
        assert!(items.iter().any(|i| i.label == "STEP_ONE" && i.kind == "label"));
    }

    #[test]
    fn formatter_indents_cleanly() {
        let messy = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\nIF TRUE THEN\nWAIT 5;\nENDIF;\nENDSEQUENCE\n";
        let formatted = analyzer::format_hlbl(messy);
        assert!(formatted.contains("    IF TRUE THEN\n        WAIT 5;\n    ENDIF;"));
    }

    #[test]
    fn catches_undeclared_variables_and_scope_errors() {
        let src = r#"
INDEPENDENT_SEQUENCE S1
VARIABLES
    declared_x : I;
SUBROUTINES
    SUBROUTINE helper(arg_a : R);
    VARIABLES
        local_only : B;
    STATEMENTS
        local_only := (arg_a > 0.0);
        undeclared_in_sub := 1;
    ENDSUBROUTINE
STATEMENTS
    declared_x := 1;
    declared_y := declared_x + 1;
    local_only := FALSE;
ENDSEQUENCE
"#;
        let res = analyzer::analyze(src);
        let hlbl017: Vec<_> = res.diagnostics.iter().filter(|d| d.code == "HLBL017").collect();
        assert_eq!(hlbl017.len(), 3, "Expected 3 HLBL017 errors, got: {:#?}", hlbl017);
        assert!(hlbl017.iter().any(|d| d.message.contains("undeclared_in_sub")));
        assert!(hlbl017.iter().any(|d| d.message.contains("declared_y") && d.message.contains("Did you mean 'declared_x'")));
        assert!(hlbl017.iter().any(|d| d.message.contains("local to subroutine")));
    }

    #[test]
    fn catches_missing_then_do_bad_types_and_const_assign() {
        let src = r#"
INDEPENDENT_SEQUENCE S1
CONSTANTS
    MY_CONST = 10;
VARIABLES
    bad_var : FLOAT;
    x : I;
STATEMENTS
    MY_CONST := 20;
    OP_ERR := 0;
    x := ;
    IF x > 5
        WAIT 1;
    ENDIF;
    WHILE x > 0
        WAIT 1;
    ENDWHILE;
ENDSEQUENCE
"#;
        let res = analyzer::analyze(src);
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL018" && d.message.contains("THEN")));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL018" && d.message.contains("DO")));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL019" && d.message.contains("FLOAT")));
        assert!(res.diagnostics.iter().any(|d| d.code == "HLBL020"));
        assert_eq!(res.diagnostics.iter().filter(|d| d.code == "HLBL021").count(), 2);
    }

    #[test]
    fn block_exception_closes_with_endexception_and_double_colon_statements_are_valid() {
        let src = r#"
INDEPENDENT_SEQUENCE S1
VARIABLES
    flag : B;
STATEMENTS
    flag := TRUE;
    ::PUMP1.OUT := TRUE;
    ::PUMP2.OUT:=FALSE;
    ::101XV.OUT := flag;
    ACTIVATE(::DRAIN_DEP);
    BLOCK_EXCEPTION
        ::PUMP1.OUT := FALSE;
        ::101XV.OUT:=FALSE;
        SENDMSG("Safe state", 1);
    ENDEXCEPTION
ENDSEQUENCE
"#;
        let res = analyzer::analyze(src);
        let errs_and_warns: Vec<_> = res
            .diagnostics
            .iter()
            .filter(|d| matches!(d.severity, Severity::Error | Severity::Warning))
            .collect();
        assert!(
            errs_and_warns.is_empty(),
            "Expected zero errors/warnings for BLOCK_EXCEPTION + :: statements, got: {:#?}",
            errs_and_warns
        );

        // Hover over ::PUMP1.OUT describes same-compound external OM connection
        let lines: Vec<&str> = src.lines().collect();
        let ln = lines.iter().position(|l| l.contains("::PUMP1.OUT :=")).unwrap() as u32;
        let col = lines[ln as usize].find("::PUMP1.OUT").unwrap() as u32 + 3;
        let hov = analyzer::hover_at(src, ln, col).expect("hover ::PUMP1.OUT");
        assert!(hov.markdown.contains("Same compound"));

        // Unclosed BLOCK_EXCEPTION still produces HLBL004
        let unclosed = "INDEPENDENT_SEQUENCE S1\nSTATEMENTS\n    BLOCK_EXCEPTION\n        ::PUMP1.OUT := FALSE;\nENDSEQUENCE\n";
        let unclosed_res = analyzer::analyze(unclosed);
        assert!(unclosed_res.diagnostics.iter().any(|d| d.code == "HLBL004"));
    }
}
