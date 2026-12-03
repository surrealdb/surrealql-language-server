//! The receiver tables that decide which function a `value.method()` call runs.
//!
//! SurrealQL lets most builtins be called as a method, and the mapping from
//! method to function is **not** `<receiver type>::<method>`. `(5).round()` is
//! `math::round`, `123.to_float()` is `type::float`, `"abc".is_alphanum()` is
//! `string::is_alphanum`. A language server that guesses the convention gets
//! roughly half of them.
//!
//! The whole mapping lives in one engine function, `build_method_registry` in
//! `exec/function/method.rs`, as a list of registrations:
//!
//! ```text
//! m.register_generic("to_float", get(funcs, "type::float"));
//! m.register_typed("len", ValueKind::String, get(funcs, "string::len"));
//! m.register_alias("every", "all");
//! ```
//!
//! A typed method serves one `ValueKind` and wins over a generic one of the same
//! name. A generic method is the fallback for every receiver, so it is in every
//! table here, and alone in the catch-all. The calls wrap across lines, so this
//! reads tokens rather than lines.

use std::collections::BTreeMap;
use std::path::Path;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::Item;

/// One method, and the SurrealQL function it runs.
#[derive(Debug, Clone)]
pub struct MethodArm {
    /// The name written after the dot.
    pub method: String,
    /// The function name an author would write, such as `string::is_alphanum`.
    pub function: String,
}

/// The methods available on one receiver.
#[derive(Debug, Clone)]
pub struct Receiver {
    /// The engine `Value` variant, or an empty string for the catch-all table
    /// that serves `bool`, `uuid`, `regex`, `range`, `none` and the rest.
    pub kind: String,
    pub methods: Vec<MethodArm>,
}

/// Read every receiver table out of `exec/function/method.rs`.
pub fn parse(method_rs: &Path) -> Result<Vec<Receiver>, String> {
    let source = std::fs::read_to_string(method_rs)
        .map_err(|error| format!("cannot read {}: {error}", method_rs.display()))?;
    parse_source(&source).map_err(|error| format!("{}: {error}", method_rs.display()))
}

/// The typed registrations the engine makes today, give or take. The floor
/// catches a partial loss that leaves every kind with at least one method.
const TYPED_REGISTRATIONS_FLOOR: usize = 280;

fn parse_source(source: &str) -> Result<Vec<Receiver>, String> {
    let file = syn::parse_file(source).map_err(|error| format!("cannot parse: {error}"))?;
    let registry = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fn(function) if function.sig.ident == "build_method_registry" => Some(function),
            _ => None,
        })
        .ok_or("no `fn build_method_registry` — the engine's method dispatch moved")?;
    // Every kind the engine classifies a receiver into. Each has typed methods,
    // so a kind with none means the scan missed its registrations.
    let kinds: Vec<String> = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Enum(definition) if definition.ident == "ValueKind" => Some(
                definition
                    .variants
                    .iter()
                    .map(|variant| variant.ident.to_string())
                    .collect(),
            ),
            _ => None,
        })
        .ok_or("no `enum ValueKind` — the engine's receiver kinds moved")?;

    let mut calls = Vec::new();
    registrations(registry.block.to_token_stream(), &mut calls);

    let mut generic: BTreeMap<String, String> = BTreeMap::new();
    let mut typed: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut typed_registrations = 0;
    for (register, args) in calls {
        let strings = string_literals(args.clone());
        match (register.as_str(), strings.as_slice(), value_kind(args)) {
            // A later fallback replaces an earlier one.
            ("register_generic", [method, function], None) => {
                generic.insert(method.clone(), function.clone());
            }
            // The engine checks typed implementations in order, so the first wins.
            ("register_typed", [method, function], Some(kind)) => {
                typed_registrations += 1;
                typed
                    .entry(kind)
                    .or_default()
                    .entry(method.clone())
                    .or_insert_with(|| function.clone());
            }
            // The alias becomes a copy of the target, replacing whatever it held.
            // With no target the engine does nothing.
            ("register_alias", [alias, target], None) => {
                let exists = std::iter::once(&generic)
                    .chain(typed.values())
                    .any(|table| table.contains_key(target));
                if exists {
                    for table in std::iter::once(&mut generic).chain(typed.values_mut()) {
                        match table.get(target).cloned() {
                            Some(function) => table.insert(alias.clone(), function),
                            None => table.remove(alias),
                        };
                    }
                }
            }
            _ => {
                return Err(format!(
                    "unrecognised method registration `{register}({})`",
                    strings.join(", ")
                ));
            }
        }
    }

    let untabled: Vec<&str> = kinds
        .iter()
        .filter(|kind| !typed.contains_key(*kind))
        .map(String::as_str)
        .collect();
    if !untabled.is_empty() {
        return Err(format!(
            "no typed method for {} — the engine's registration layout probably \
             changed, so the tables are not trustworthy",
            untabled.join(", ")
        ));
    }
    if typed_registrations < TYPED_REGISTRATIONS_FLOOR {
        return Err(format!(
            "read only {typed_registrations} typed method registrations, expected \
             about 316 — the engine's registration layout probably changed, so the \
             tables are not trustworthy"
        ));
    }

    let arms = |table: BTreeMap<String, String>| {
        table
            .into_iter()
            .map(|(method, function)| MethodArm { method, function })
            .collect()
    };
    let mut receivers: Vec<Receiver> = typed
        .into_iter()
        .map(|(kind, methods)| {
            let mut table = generic.clone();
            table.extend(methods);
            Receiver {
                // `ValueKind::Record` classifies `Value::RecordId`, the name the
                // tables have always used.
                kind: if kind == "Record" {
                    "RecordId".to_string()
                } else {
                    kind
                },
                methods: arms(table),
            }
        })
        .collect();
    receivers.push(Receiver {
        kind: String::new(),
        methods: arms(generic),
    });
    Ok(receivers)
}

/// Every `register_*( … )` call in `tokens`, as its name and argument tokens.
fn registrations(tokens: TokenStream, out: &mut Vec<(String, TokenStream)>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (index, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Ident(ident) if ident.to_string().starts_with("register_") => {
                if let Some(TokenTree::Group(args)) = tokens.get(index + 1) {
                    out.push((ident.to_string(), args.stream()));
                }
            }
            // The file methods sit inside an `if`.
            TokenTree::Group(group) => registrations(group.stream(), out),
            _ => {}
        }
    }
}

/// The string literals in `tokens`, in order, including those inside `get(…)`.
fn string_literals(tokens: TokenStream) -> Vec<String> {
    tokens
        .into_iter()
        .flat_map(|token| match token {
            TokenTree::Literal(literal) => {
                let text = literal.to_string();
                text.strip_prefix('"')
                    .and_then(|rest| rest.strip_suffix('"'))
                    .map(str::to_string)
                    .into_iter()
                    .collect()
            }
            TokenTree::Group(group) => string_literals(group.stream()),
            _ => Vec::new(),
        })
        .collect()
}

/// `String` out of `ValueKind::String`.
fn value_kind(tokens: TokenStream) -> Option<String> {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    tokens
        .windows(4)
        .find_map(|window| match (&window[0], &window[3]) {
            (TokenTree::Ident(head), TokenTree::Ident(kind)) if head == "ValueKind" => {
                Some(kind.to_string())
            }
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: &[&str] = &["Array", "File", "Record", "String"];

    /// A registry over [`KINDS`], with enough typed filler to pass the gates
    /// ahead of `body`.
    fn registry(kinds: &[&str], body: &str) -> String {
        let filler: String = (0..TYPED_REGISTRATIONS_FLOOR)
            .map(|n| {
                let kind = kinds[n % kinds.len()];
                format!("m.register_typed(\"f{n}\", ValueKind::{kind}, get(funcs, \"x::f{n}\"));")
            })
            .collect();
        format!(
            "pub enum ValueKind {{ {} }}
            pub fn build_method_registry(funcs: &F) -> M {{ {filler} {body} m }}",
            kinds.join(", ")
        )
    }

    /// The function `method` runs on a `kind` receiver.
    fn lookup(receivers: &[Receiver], kind: &str, method: &str) -> Option<String> {
        receivers
            .iter()
            .find(|receiver| receiver.kind == kind)?
            .methods
            .iter()
            .find(|arm| arm.method == method)
            .map(|arm| arm.function.clone())
    }

    #[test]
    fn a_typed_method_wins_and_an_alias_copies_its_target() {
        let receivers = parse_source(&registry(
            KINDS,
            "m.register_generic(\"to_string\", get(funcs, \"type::string\"));
            m.register_typed(
                \"to_string\",
                ValueKind::Array,
                get(funcs, \"array::to_string\"),
            );
            m.register_typed(\"len\", ValueKind::Array, get(funcs, \"array::len\"));
            m.register_typed(\"len\", ValueKind::Record, get(funcs, \"record::len\"));
            if funcs.get(\"file::bucket\").is_some() {
                m.register_typed(\"bucket\", ValueKind::File, get(funcs, \"file::bucket\"));
            }
            m.register_alias(\"size\", \"len\");",
        ))
        .unwrap();

        let found = |kind: &str, method: &str| lookup(&receivers, kind, method);
        assert_eq!(
            found("Array", "to_string").as_deref(),
            Some("array::to_string")
        );
        assert_eq!(
            found("RecordId", "to_string").as_deref(),
            Some("type::string")
        );
        assert_eq!(found("", "to_string").as_deref(), Some("type::string"));
        assert_eq!(found("Array", "size").as_deref(), Some("array::len"));
        assert_eq!(found("RecordId", "size").as_deref(), Some("record::len"));
        assert_eq!(found("String", "size"), None);
        assert_eq!(found("File", "bucket").as_deref(), Some("file::bucket"));
    }

    #[test]
    fn registration_order_follows_the_engine() {
        let receivers = parse_source(&registry(
            KINDS,
            "m.register_typed(\"pick\", ValueKind::String, get(funcs, \"first::pick\"));
            m.register_typed(\"pick\", ValueKind::String, get(funcs, \"second::pick\"));
            m.register_generic(\"swap\", get(funcs, \"first::swap\"));
            m.register_generic(\"swap\", get(funcs, \"second::swap\"));
            m.register_generic(\"keep\", get(funcs, \"type::keep\"));
            m.register_alias(\"keep\", \"missing\");",
        ))
        .unwrap();

        let found = |kind: &str, method: &str| lookup(&receivers, kind, method);
        // The first typed implementation wins, the last fallback wins, and an
        // alias of nothing leaves the name alone.
        assert_eq!(found("String", "pick").as_deref(), Some("first::pick"));
        assert_eq!(found("", "swap").as_deref(), Some("second::swap"));
        assert_eq!(found("", "keep").as_deref(), Some("type::keep"));
    }

    #[test]
    fn a_kind_with_no_typed_method_stops_the_run() {
        let source = registry(KINDS, "").replace("String }", "String, Interval }");
        let error = parse_source(&source).unwrap_err();
        assert!(error.contains("no typed method for Interval"), "{error}");
    }

    #[test]
    fn too_few_typed_registrations_stop_the_run() {
        let typed: String = KINDS
            .iter()
            .map(|kind| {
                format!("m.register_typed(\"len\", ValueKind::{kind}, get(funcs, \"x::len\"));")
            })
            .collect();
        let source = format!(
            "pub enum ValueKind {{ {} }}
            pub fn build_method_registry(funcs: &F) -> M {{ {typed} m }}",
            KINDS.join(", ")
        );
        let error = parse_source(&source).unwrap_err();
        assert!(error.contains("read only 4 typed"), "{error}");
    }
}
