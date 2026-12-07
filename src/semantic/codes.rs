//! Stable diagnostic codes attached to every LSP `Diagnostic`.
//!
//! These strings are wire-visible: clients (and this server's own code
//! actions) match on them, so treat them like a public API — never
//! rename an existing code, only add new ones.

use ls_types::NumberOrString;

/// Tree-sitter parse failures (both `ERROR` and `MISSING` nodes).
pub const PARSE: &str = "parse";
/// A query targets a table with no known definition.
pub const UNKNOWN_TABLE: &str = "unknown-table";
/// A query touches a field that isn't defined on an explicit table.
pub const UNKNOWN_FIELD: &str = "unknown-field";
/// Static permission evaluation proved the active auth context is
/// denied.
pub const PERMISSION_DENIED: &str = "permission-denied";
/// Static permission evaluation could not decide (row-level rules).
pub const PERMISSION_UNKNOWN: &str = "permission-unknown";
/// The statement target could not be resolved to a static table name.
pub const DYNAMIC_TARGET: &str = "dynamic-target";
/// An argument's type cannot satisfy the declared parameter type.
pub const ARGUMENT_TYPE: &str = "argument-type";
/// A call passes too many or too few arguments.
pub const ARGUMENT_COUNT: &str = "argument-count";
/// A `LET $x: T = …` value cannot satisfy the declared type `T`.
pub const LET_TYPE: &str = "let-type";
/// A `RETURN` inside `DEFINE FUNCTION … -> T` yields a value that cannot
/// satisfy `T`. The engine coerces a function's result to its declared type and
/// fails with `Couldn't coerce return value from function …`.
pub const RETURN_TYPE: &str = "return-type";
/// An arithmetic operator whose operand types SurrealDB rejects, such as
/// `"a" + 1` or `-"a"`. The engine fails with `Cannot perform addition with …`
/// (`err/mod.rs`), and the operand tables it checks against are transcribed in
/// [`crate::semantic::operate`].
pub const OPERATOR_TYPE: &str = "operator-type";
/// A method the receiver's type does not have, such as `"abc".nonsense()`. The
/// engine refuses it with `no such method found for the string type`. Only
/// reported when the receiver's type is certain — see
/// [`crate::semantic::method::receiver_kind`].
pub const UNKNOWN_METHOD: &str = "unknown-method";
/// A `$variable` reference that nothing in scope binds.
pub const UNDEFINED_VARIABLE: &str = "undefined-variable";
/// A builtin function called by a name SurrealDB has renamed, such as
/// `type::thing`. The engine rejects the old name at parse time with `Invalid
/// function/constant path` and suggests `type::record` (3.3.5 and 4.0.1), so
/// this is an error, reported from the syntax pass with a quick fix. `data`
/// holds `{"function": …, "suggestion": …}`, as [`UNKNOWN_FUNCTION`] does.
pub const RENAMED_FUNCTION: &str = "renamed-function";
/// A builtin the parser accepts that no implementation backs in call form, so
/// the query parses and then fails at run time. A warning rather than an error,
/// because the claim rests on reading the engine's dispatch tables.
pub const NOT_CALLABLE: &str = "not-callable";
/// A `DEFINE FIELD … TYPE T` whose `DEFAULT`, `VALUE` or `COMPUTED` expression cannot
/// satisfy `T`. The engine coerces all three to the declared type and fails with
/// `Couldn't coerce value for field …`.
///
/// `ASSERT` is deliberately **absent**: it is a predicate over `$value`, not a value
/// coerced to `T`, so nothing may compare it against the declared type. Kept separate
/// from [`LET_TYPE`] because this is the first check that fires on `DEFINE FIELD` at
/// all, and a client must be able to suppress it alone.
pub const FIELD_TYPE: &str = "field-type";
/// A type position holds a word SurrealDB's kind grammar does not have, such as
/// `LET $x: xxx = 2`. Unlike every other code here this is a *syntax* fault, not a
/// judgement about a value: the engine refuses to parse it at all
/// (`syn/parser/kind.rs:218`, `expected a kind name`), so the query never runs. It is
/// therefore reported from the syntax pass and is not gated by
/// `analysis.enable_type_checking` — see [`crate::semantic::type_name`].
pub const UNKNOWN_TYPE: &str = "unknown-type";
/// A call to a builtin path that SurrealDB does not have, such as
/// `math::nope(1)` or `foo::bar(1)`. Every path is a builtin path except one
/// under `fn::`, `ext::`, `mod::`, `silo::` or `ml::`, which name user code.
/// Like [`UNKNOWN_TYPE`] this is a syntax fault: the engine
/// rejects the path at parse time with `Invalid function/constant path`, so it
/// is reported from the syntax pass and is not gated by
/// `analysis.enable_type_checking`.
pub const UNKNOWN_FUNCTION: &str = "unknown-function";
/// A statement whose parse tree is deeper than
/// [`crate::semantic::analyzer::MAX_TREE_DEPTH`], so it is left out of the
/// analysis rather than overflowing the stack. A fact about this server, not
/// the query, hence a warning: `check` still says the statement went unchecked.
pub const TOO_DEEP: &str = "too-deep";

/// The codes whose behavior on a `SCHEMALESS` table the
/// `analysis.schemalessDiagnostics` setting decides. Every other code is
/// unconditional: it judges an expression, not the schema, so a loose schema
/// says nothing about whether it is right.
pub const SCHEMALESS_SCOPED_CODES: &[&str] = &[
    UNKNOWN_FIELD,
    PERMISSION_DENIED,
    PERMISSION_UNKNOWN,
    FIELD_TYPE,
    UNKNOWN_TYPE,
];

/// Whether `code` is reported on a table declared `SCHEMALESS`, under the
/// `analysis.schemalessDiagnostics` value `mode`.
///
/// Stated in the positive so one predicate drives both directions: the
/// `unknown-field` check is an *allowlist* (it fires only where the schema is
/// closed, [`crate::semantic::model`]), while the other four are emitted
/// unconditionally and have to be filtered out.
///
/// `strict` answers `true` for everything — it is the opt-in that makes a
/// `SCHEMALESS` table behave exactly like a `SCHEMAFULL` one. `errors` keeps
/// only the two faults the engine itself raises: it coerces `DEFAULT`/`VALUE`/
/// `COMPUTED` to the declared type regardless of schema mode ([`FIELD_TYPE`]),
/// and it refuses to parse an unknown type name at all ([`UNKNOWN_TYPE`]).
///
/// An unrecognized `mode` answers as `quiet`, the default. `validate_and_repair`
/// in [`crate::config`] already replaced it and warned, so this is unreachable
/// in practice.
pub fn reports_on_schemaless(code: &str, mode: &str) -> bool {
    match mode {
        "strict" => true,
        "errors" => matches!(code, FIELD_TYPE | UNKNOWN_TYPE),
        _ => false,
    }
}

/// Wrap a code constant in the LSP `Diagnostic.code` representation.
pub fn as_code(value: &str) -> Option<NumberOrString> {
    Some(NumberOrString::String(value.to_string()))
}

/// True when the diagnostic carries the given stable code.
pub fn has_code(diagnostic: &ls_types::Diagnostic, code: &str) -> bool {
    matches!(&diagnostic.code, Some(NumberOrString::String(value)) if value == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_reports_nothing_in_scope() {
        for code in SCHEMALESS_SCOPED_CODES {
            assert!(
                !reports_on_schemaless(code, "quiet"),
                "`{code}` must stay silent under `quiet`"
            );
        }
    }

    #[test]
    fn errors_reports_only_the_faults_the_engine_raises() {
        assert!(reports_on_schemaless(FIELD_TYPE, "errors"));
        assert!(reports_on_schemaless(UNKNOWN_TYPE, "errors"));
        assert!(!reports_on_schemaless(UNKNOWN_FIELD, "errors"));
        assert!(!reports_on_schemaless(PERMISSION_DENIED, "errors"));
        assert!(!reports_on_schemaless(PERMISSION_UNKNOWN, "errors"));
    }

    #[test]
    fn strict_reports_everything_in_scope() {
        for code in SCHEMALESS_SCOPED_CODES {
            assert!(
                reports_on_schemaless(code, "strict"),
                "`{code}` must report under `strict`"
            );
        }
    }

    /// An unknown value must not accidentally select `strict`; the config
    /// layer repairs it to the default, and this is the belt-and-braces half.
    #[test]
    fn an_unknown_mode_behaves_as_quiet() {
        for code in SCHEMALESS_SCOPED_CODES {
            assert!(!reports_on_schemaless(code, "nonsense"));
        }
    }
}
