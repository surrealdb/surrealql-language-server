#![cfg(feature = "server")]

//! End-to-end tests for the `check` subcommand, driving the real binary.
//!
//! These spawn `surreal-lsp check …` the way an agent, a CI
//! job, or a pre-commit hook does, and assert on the observable contract:
//! exit codes, output formats, and the flag surface. The JSON *shape* is
//! pinned separately in `tests/compat.rs`; this file covers behavior.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_surreal-lsp")
}

/// A unique per-test scratch directory. Tests run concurrently in one
/// process, so the name carries the test's own tag.
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("surql-check-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(&path, content).expect("write fixture");
    path
}

fn run_check(cwd: &Path, args: &[&str]) -> Output {
    Command::new(binary())
        .arg("check")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn check")
}

fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("exit code")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_clean_file_exits_zero() {
    let dir = scratch("clean");
    write(&dir, "schema.surql", "DEFINE TABLE person SCHEMALESS;\n");
    let output = run_check(&dir, &["schema.surql"]);
    assert_eq!(exit_code(&output), 0, "stderr: {:?}", output);
    assert!(stdout(&output).contains("0 errors, 0 warnings in 1 file"));
}

#[test]
fn a_parse_error_exits_one() {
    let dir = scratch("parse-error");
    write(&dir, "broken.surql", "SELEC * FRM person\n");
    let output = run_check(&dir, &["broken.surql"]);
    assert_eq!(exit_code(&output), 1);
    let text = stdout(&output);
    assert!(text.contains("error[parse]"), "got: {text}");
    assert!(text.contains("broken.surql:1:"), "got: {text}");
}

/// Issue #66: SurrealDB rejects both statements at parse time, so a clean exit
/// would tell a CI gate they run.
#[test]
fn statements_the_engine_rejects_at_parse_time_exit_one() {
    let dir = scratch("engine-parse-errors");
    for (name, source, code) in [
        (
            "where.surql",
            "SELECT * FROM person WHERE;\n",
            "error[parse]",
        ),
        (
            "nope.surql",
            "RETURN math::nope(1);\n",
            "error[unknown-function]",
        ),
    ] {
        write(&dir, name, source);
        let output = run_check(&dir, &[name]);
        assert_eq!(exit_code(&output), 1, "{source}");
        let text = stdout(&output);
        assert!(text.contains(code), "{source} got: {text}");
    }
}

#[test]
fn a_sized_number_type_is_not_an_unknown_type() {
    // surrealdb/surrealql-language-server#65: SurrealDB 4.0 accepts `i8` and
    // `f16`, but a name it does not have, such as `int32`, is still reported.
    let dir = scratch("sized-kind");
    write(
        &dir,
        "schema.surql",
        "DEFINE TABLE t SCHEMAFULL;\n\
         DEFINE FIELD c ON t TYPE i8;\n\
         DEFINE FIELD d ON t TYPE f16;\n\
         DEFINE FIELD e ON t TYPE int32;\n",
    );
    let output = run_check(&dir, &["schema.surql"]);
    let text = stdout(&output);
    assert_eq!(exit_code(&output), 1, "got: {text}");
    assert!(
        text.contains("schema.surql:4:26 error[unknown-type]"),
        "got: {text}"
    );
    assert!(
        text.contains("1 error, 0 warnings in 1 file"),
        "got: {text}"
    );
}

#[test]
fn an_unknown_table_is_a_warning_and_fail_on_raises_it() {
    let dir = scratch("unknown-table");
    // Schema inference from usage is a feature, so a bare unknown name
    // stays silent; the diagnostic fires when the name reads as a typo
    // of an explicitly defined table.
    write(
        &dir,
        "query.surql",
        "DEFINE TABLE person SCHEMALESS;\nSELECT * FROM persn;\n",
    );
    // `unknown-table` is a warning by design, so the default threshold
    // (error) lets it pass…
    let lenient = run_check(&dir, &["query.surql"]);
    assert_eq!(exit_code(&lenient), 0, "stdout: {}", stdout(&lenient));
    assert!(stdout(&lenient).contains("warning[unknown-table]"));
    // …and `--fail-on warning` turns it into a failure.
    let strict = run_check(&dir, &["query.surql", "--fail-on", "warning"]);
    assert_eq!(exit_code(&strict), 1);
}

#[test]
fn a_missing_file_exits_two() {
    let dir = scratch("missing");
    let output = run_check(&dir, &["not-there.surql"]);
    assert_eq!(exit_code(&output), 2);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not-there.surql"),
        "stderr names the file"
    );
}

/// Under `--json` a run that cannot start is the JSON error envelope on
/// stderr, with nothing on stdout. The exit code stays the `check` contract's
/// 2; the envelope's `kind` says which failure it was.
#[test]
fn a_missing_file_under_json_is_the_error_envelope() {
    let dir = scratch("missing-json");
    for args in [
        &["not-there.surql", "--json"][..],
        &["not-there.surql", "--format", "json"],
    ] {
        let output = run_check(&dir, args);
        assert_eq!(exit_code(&output), 2, "{args:?}");
        assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
        let value: serde_json::Value =
            serde_json::from_slice(&output.stderr).expect("stderr is one JSON object");
        assert_eq!(value["kind"], "not_found");
        assert!(
            value["message"]
                .as_str()
                .is_some_and(|message| message.starts_with("cannot read `not-there.surql`")),
            "{value}"
        );
        assert_eq!(value["exit_code"], 2);
        for key in ["status", "code", "request_id", "hint", "command", "docs"] {
            assert_eq!(value[key], serde_json::Value::Null, "{key}: {value}");
        }
    }
}

#[test]
fn an_invalid_config_under_json_is_the_error_envelope() {
    let dir = scratch("config-bad-json");
    write(&dir, "query.surql", "RETURN 1;\n");
    write(&dir, "surql.json", "{ not json ");
    let output = run_check(&dir, &["query.surql", "--config", "surql.json", "--json"]);
    assert_eq!(exit_code(&output), 2);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr is one JSON object");
    assert_eq!(value["kind"], "invalid");
    assert_eq!(value["exit_code"], 2);
}

#[test]
fn an_unknown_flag_exits_two() {
    let dir = scratch("unknown-flag");
    write(&dir, "schema.surql", "DEFINE TABLE person SCHEMALESS;\n");
    let output = run_check(&dir, &["schema.surql", "--frobnicate"]);
    assert_eq!(exit_code(&output), 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("--frobnicate"));
}

#[test]
fn an_unknown_top_level_argument_exits_two() {
    let output = Command::new(binary())
        .arg("--frobnicate")
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn version_prints_and_exits_zero() {
    let output = Command::new(binary())
        .arg("--version")
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(0));
    assert!(!output.stdout.is_empty());
}

#[test]
fn json_format_is_one_parseable_object() {
    let dir = scratch("json");
    write(&dir, "broken.surql", "SELEC * FRM person\n");
    let output = run_check(&dir, &["broken.surql", "--format", "json"]);
    assert_eq!(exit_code(&output), 1);
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout is one JSON object");
    assert_eq!(value["exitCode"], 1);
    assert_eq!(value["summary"]["filesChecked"], 1);
    assert_eq!(value["files"][0]["path"], "broken.surql");
    // The wire diagnostic rides along verbatim: stable code, 0-based range.
    assert_eq!(value["files"][0]["diagnostics"][0]["code"], "parse");
    assert_eq!(
        value["files"][0]["diagnostics"][0]["range"]["start"]["line"],
        0
    );
}

/// `--json` is the documented spelling of `--format json`: the same bytes on
/// stdout and the same exit code, so a script can switch without a diff.
#[test]
fn json_is_byte_identical_to_format_json() {
    let dir = scratch("json-flag");
    write(&dir, "broken.surql", "SELEC * FRM person\n");
    write(
        &dir,
        "queries/clean.surql",
        "DEFINE TABLE person SCHEMALESS;\n",
    );
    for target in ["broken.surql", "queries"] {
        let format = run_check(&dir, &[target, "--format", "json"]);
        for flag in ["--json", "-j"] {
            let json = run_check(&dir, &[target, flag]);
            assert_eq!(exit_code(&json), exit_code(&format), "{target} {flag}");
            assert_eq!(json.stdout, format.stdout, "{target} {flag}");
            assert_eq!(json.stderr, format.stderr, "{target} {flag}");
        }
    }
}

#[test]
fn a_directory_target_walks_only_surql_files() {
    let dir = scratch("dir-walk");
    write(&dir, "queries/a.surql", "DEFINE TABLE person SCHEMALESS;\n");
    write(
        &dir,
        "queries/b.surrealql",
        "DEFINE TABLE animal SCHEMALESS;\n",
    );
    write(&dir, "queries/readme.md", "not sql\n");
    let output = run_check(&dir, &["queries", "--format", "json"]);
    assert_eq!(exit_code(&output), 0);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("json");
    assert_eq!(value["summary"]["filesChecked"], 2);
}

#[test]
fn workspace_context_resolves_a_cross_file_table() {
    let dir = scratch("workspace-context");
    // Checked alone, `persn` reads as a typo of the explicit `person`;
    // the schema directory defines `persn` for real, so context resolves
    // it without being reported on itself.
    write(
        &dir,
        "schema/tables.surql",
        "DEFINE TABLE persn SCHEMALESS;\n",
    );
    write(
        &dir,
        "queries/feed.surql",
        "DEFINE TABLE person SCHEMALESS;\nSELECT * FROM persn;\n",
    );
    let alone = run_check(&dir, &["queries/feed.surql", "--fail-on", "warning"]);
    assert_eq!(exit_code(&alone), 1, "stdout: {}", stdout(&alone));
    let with_context = run_check(
        &dir,
        &[
            "queries/feed.surql",
            "--workspace",
            "schema",
            "--fail-on",
            "warning",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        exit_code(&with_context),
        0,
        "stdout: {}",
        stdout(&with_context)
    );
    let value: serde_json::Value = serde_json::from_str(&stdout(&with_context)).expect("json");
    assert_eq!(
        value["summary"]["filesChecked"], 1,
        "context files are not reported"
    );
}

#[test]
fn stdin_with_filename_shadows_the_on_disk_file() {
    let dir = scratch("stdin-shadow");
    let on_disk = write(&dir, "buffer.surql", "SELEC * FRM person\n");
    // Checking the saved file fails…
    let saved = run_check(&dir, &["buffer.surql"]);
    assert_eq!(exit_code(&saved), 1);
    // …but the same path checked from stdin (the unsaved buffer) is clean.
    let mut child = Command::new(binary())
        .args([
            "check",
            "--stdin",
            "--stdin-filename",
            on_disk.to_str().expect("utf-8 path"),
        ])
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"DEFINE TABLE person SCHEMALESS;\n")
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");
    assert_eq!(output.status.code(), Some(0), "stderr: {output:?}");
}

#[test]
fn stdin_rejects_positional_paths() {
    let dir = scratch("stdin-positional");
    let output = run_check(&dir, &["--stdin", "also-a-path.surql"]);
    assert_eq!(exit_code(&output), 2);
}

#[test]
fn param_declares_a_caller_bound_variable() {
    let dir = scratch("param");
    write(&dir, "query.surql", "RETURN $id;\n");
    let without = run_check(&dir, &["query.surql", "--format", "json"]);
    assert!(
        stdout(&without).contains("undefined-variable"),
        "got: {}",
        stdout(&without)
    );
    let with = run_check(&dir, &["query.surql", "--param", "id", "--format", "json"]);
    assert!(
        !stdout(&with).contains("undefined-variable"),
        "got: {}",
        stdout(&with)
    );
}

#[test]
fn a_config_file_is_read_with_the_lsp_settings_shape() {
    let dir = scratch("config");
    write(&dir, "query.surql", "RETURN $id;\n");
    // The same nested shape an editor sends in initializationOptions.
    write(
        &dir,
        "surql.json",
        r#"{ "surrealql": { "analysis": { "externalParams": ["id"] } } }"#,
    );
    let output = run_check(
        &dir,
        &["query.surql", "--config", "surql.json", "--format", "json"],
    );
    assert!(
        !stdout(&output).contains("undefined-variable"),
        "got: {}",
        stdout(&output)
    );
}

#[test]
fn an_unreadable_config_exits_two() {
    let dir = scratch("config-bad");
    write(&dir, "query.surql", "RETURN 1;\n");
    write(&dir, "surql.json", "{ not json ");
    let output = run_check(&dir, &["query.surql", "--config", "surql.json"]);
    assert_eq!(exit_code(&output), 2);
}

/// A config file that is not there reads as a missing target does: the same
/// message, `kind` `not_found`.
#[test]
fn a_missing_config_under_json_is_the_error_envelope() {
    let dir = scratch("config-missing-json");
    write(&dir, "query.surql", "RETURN 1;\n");
    let output = run_check(&dir, &["query.surql", "--config", "absent.json", "--json"]);
    assert_eq!(exit_code(&output), 2);
    assert!(output.stdout.is_empty(), "stdout: {:?}", output.stdout);
    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr is one JSON object");
    assert_eq!(value["kind"], "not_found");
    assert!(
        value["message"]
            .as_str()
            .is_some_and(|message| message.starts_with("cannot read `absent.json`: ")),
        "{value}"
    );
}

/// A config file with one auth context the user set, named `member`. Without
/// one, the built-in `viewer` context decides nothing: a root, namespace or
/// database user bypasses table permissions.
fn member_config(dir: &Path, roles: &[&str]) {
    let roles = serde_json::to_string(roles).expect("roles");
    write(
        dir,
        "member.json",
        &format!(r#"{{ "authContexts": [{{ "name": "member", "roles": {roles} }}] }}"#),
    );
}

/// Runs `check` on `source` with `args`, and returns its exit code and output.
fn check_source(dir: &Path, source: &str, args: &[&str]) -> (i32, String) {
    write(dir, "query.surql", source);
    let output = run_check(dir, &[&["query.surql"], args].concat());
    (exit_code(&output), stdout(&output))
}

/// A table's `PERMISSIONS FULL` allows the write, written bare or as `FOR`
/// groups (issue #67). The SCHEMALESS case runs under `strict`, which does not
/// hide `permission-unknown`.
#[test]
fn a_full_permission_clause_allows_the_write() {
    let dir = scratch("permissions-full");
    write(
        &dir,
        "strict.json",
        r#"{ "analysis": { "schemalessDiagnostics": "strict" } }"#,
    );
    let field = "DEFINE FIELD name ON user TYPE string;\n";
    let create = "CREATE user SET name = 'a';\n";
    for schema in [
        "DEFINE TABLE user SCHEMAFULL PERMISSIONS FULL;\n",
        "DEFINE TABLE user SCHEMALESS PERMISSIONS FULL;\n",
        "DEFINE TABLE user SCHEMAFULL PERMISSIONS FOR select, create, update, delete FULL;\n",
    ] {
        let (code, text) = check_source(
            &dir,
            &format!("{schema}{field}{create}"),
            &["--config", "strict.json"],
        );
        assert_eq!(code, 0, "{schema}{text}");
        assert!(text.contains("0 errors, 0 warnings"), "{schema}{text}");
    }
}

/// `NONE` and a `$auth.roles` rule are decided only for an auth context the
/// user set. The built-in `viewer` context leaves them `permission-unknown`.
#[test]
fn none_and_role_rules_decide_only_for_a_configured_context() {
    let dir = scratch("permissions-context");
    let source = "DEFINE TABLE locked SCHEMAFULL PERMISSIONS NONE;\n\
                  DEFINE TABLE post SCHEMAFULL PERMISSIONS FOR select FULL, \
                  FOR create WHERE $auth.roles CONTAINS 'admin';\n\
                  DEFINE TABLE owned SCHEMAFULL PERMISSIONS FOR create WHERE $auth.id = id;\n\
                  CREATE locked;\n\
                  CREATE post;\n\
                  CREATE owned;\n";

    let (code, text) = check_source(&dir, source, &[]);
    assert_eq!(code, 0, "{text}");
    for expected in [
        "query.surql:4:8 warning[permission-unknown]: CREATE on `locked` is denied to record users",
        "query.surql:5:8 warning[permission-unknown]: CREATE on `post` depends on",
        "query.surql:6:8 warning[permission-unknown]: CREATE on `owned` depends on",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }

    member_config(&dir, &[]);
    let (code, text) = check_source(&dir, source, &["--config", "member.json"]);
    assert_eq!(code, 1, "{text}");
    for expected in [
        "query.surql:4:8 error[permission-denied]",
        "query.surql:5:8 error[permission-denied]",
        "query.surql:6:8 warning[permission-unknown]",
    ] {
        assert!(text.contains(expected), "{expected}\n{text}");
    }

    member_config(&dir, &["admin"]);
    let (_, text) = check_source(&dir, source, &["--config", "member.json"]);
    assert!(!text.contains("query.surql:5:"), "{text}");
}

/// Only the table's rules decide a write. The engine keeps a denied field's old
/// value and lets the write through, and a field's `FULL` does not open a
/// table whose `create` is `NONE`.
#[test]
fn a_field_rule_neither_allows_nor_denies_the_write() {
    let dir = scratch("permissions-field");
    member_config(&dir, &[]);
    let fields = "DEFINE FIELD open ON t TYPE int PERMISSIONS FULL;\n\
                  DEFINE FIELD shut ON t TYPE int PERMISSIONS NONE;\n";
    let writes = "CREATE t SET open = 1, shut = 2;\nCREATE t SET shut = 2, open = 1;\n";

    let full = format!("DEFINE TABLE t SCHEMAFULL PERMISSIONS FULL;\n{fields}{writes}");
    let (code, text) = check_source(&dir, &full, &["--config", "member.json"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("0 errors, 0 warnings"), "{text}");

    let none = format!("DEFINE TABLE t SCHEMAFULL PERMISSIONS NONE;\n{fields}{writes}");
    let (code, text) = check_source(&dir, &none, &["--config", "member.json"]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("query.surql:4:8 error[permission-denied]"),
        "{text}"
    );
    assert!(
        text.contains("query.surql:5:8 error[permission-denied]"),
        "{text}"
    );

    // No table rule: the engine's default is `NONE`, not the field's `FULL`.
    let (code, text) = check_source(
        &dir,
        "DEFINE TABLE user SCHEMAFULL;\n\
         DEFINE FIELD name ON user TYPE string PERMISSIONS FULL;\n\
         CREATE user SET name = 'a';\n",
        &[],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("warning[permission-unknown]: No explicit permission rule found"),
        "{text}"
    );
}

/// The engine applies the groups in order, so the last one to name an action
/// wins, with or without commas between the groups.
#[test]
fn the_last_rule_for_an_action_wins() {
    let dir = scratch("permissions-last");
    member_config(&dir, &[]);
    for schema in [
        "DEFINE TABLE t SCHEMAFULL PERMISSIONS FOR select, create FULL, FOR create NONE;\n",
        "DEFINE TABLE t SCHEMAFULL PERMISSIONS FOR select, create FULL FOR create NONE;\n",
        // The comma after a `WHERE`, as `INFO FOR DB` prints it (#53).
        "DEFINE TABLE t SCHEMAFULL PERMISSIONS FOR select, create WHERE id = $auth, FOR create NONE;\n",
    ] {
        let (code, text) = check_source(
            &dir,
            &format!("{schema}CREATE t;\n"),
            &["--config", "member.json"],
        );
        assert_eq!(code, 1, "{schema}{text}");
        assert!(
            text.contains("query.surql:2:8 error[permission-denied]: CREATE is denied on `t` by `FOR create NONE`"),
            "{schema}{text}"
        );
    }
}

/// An unfinished clause is a parse error, and denies nothing: tree-sitter's
/// MISSING `None` is no `NONE`.
#[test]
fn an_unfinished_permission_clause_denies_nothing() {
    let dir = scratch("permissions-unfinished");
    member_config(&dir, &[]);
    let (_, text) = check_source(
        &dir,
        "DEFINE TABLE t SCHEMAFULL PERMISSIONS FOR create;\nCREATE t;\n",
        &["--config", "member.json"],
    );
    assert!(text.contains("query.surql:1:"), "{text}");
    assert!(text.contains("error[parse]"), "{text}");
    assert!(!text.contains("permission-denied"), "{text}");
}

/// `ALTER TABLE … PERMISSIONS` replaces the table's whole rule set, as in the
/// engine, in the same file or from `--workspace`. Unlisted actions go back to
/// no rule.
#[test]
fn alter_table_permissions_replace_the_defined_rules() {
    let dir = scratch("permissions-alter");
    member_config(&dir, &[]);
    let (code, text) = check_source(
        &dir,
        "DEFINE TABLE t SCHEMAFULL;\nALTER TABLE t PERMISSIONS FULL;\nCREATE t;\n",
        &["--config", "member.json"],
    );
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("0 errors, 0 warnings"), "{text}");

    write(&dir, "schema/001.surql", "DEFINE TABLE t SCHEMAFULL;\n");
    write(
        &dir,
        "schema/002.surql",
        "ALTER TABLE t PERMISSIONS NONE;\n",
    );
    let (code, text) = check_source(
        &dir,
        "CREATE t;\n",
        &["--workspace", "schema", "--config", "member.json"],
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("query.surql:1:8 error[permission-denied]"),
        "{text}"
    );

    write(
        &dir,
        "schema/001.surql",
        "DEFINE TABLE t SCHEMAFULL PERMISSIONS FULL;\n",
    );
    write(
        &dir,
        "schema/002.surql",
        "ALTER TABLE IF EXISTS t PERMISSIONS FOR select FULL;\n",
    );
    let (code, text) = check_source(
        &dir,
        "CREATE t;\n",
        &["--workspace", "schema", "--config", "member.json"],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("warning[permission-unknown]: No explicit permission rule found for CREATE"),
        "{text}"
    );

    // The engine rejects an ALTER of a table that nothing defines, and a
    // later DEFINE in the same file replaces an earlier ALTER.
    for (source, expected) in [
        (
            "ALTER TABLE t PERMISSIONS NONE;\nCREATE t;\n",
            "warning[permission-unknown]: No explicit permission rule found for CREATE",
        ),
        (
            "ALTER TABLE t PERMISSIONS NONE;\nDEFINE TABLE t PERMISSIONS FULL;\nCREATE t;\n",
            "0 errors, 0 warnings",
        ),
    ] {
        let (code, text) = check_source(&dir, source, &["--config", "member.json"]);
        assert_eq!(code, 0, "{source}\n{text}");
        assert!(text.contains(expected), "{source}\n{text}");
    }
}
