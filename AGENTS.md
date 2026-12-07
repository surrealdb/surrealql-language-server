# Agent Guide

How an AI coding agent works *on* this repository and *with* the shipped
binary. This is not user documentation — that is the [README](README.md) —
and it states rules, not aspirations: every claim below is pinned by a test
or a generated file.

## What this is

A Language Server Protocol implementation for
[SurrealQL](https://surrealdb.com/docs/surrealql), with two headless
surfaces built for machines:

- **`surreal-lsp check`** — one-shot diagnostics for files,
  directories, or stdin. The generate → check → repair loop.
- **[`builtins.json`](builtins.json)** — every builtin function SurrealDB
  accepts (signatures, return types, arity, renames, method receivers),
  generated from the engine's own source. Use it instead of guessing a
  function's shape.

The opportunity map behind both is [`docs/ai-plan.md`](docs/ai-plan.md).

## Build and test

The build needs a sibling checkout of the tree-sitter grammar — this is the
first thing that bites every fresh clone:

```bash
bash scripts/setup-grammar.sh   # or: TREE_SITTER_SURREALQL_DIR=/path cargo build
cargo test
```

`make help` lists every maintenance target. The catalogue tests additionally
want a SurrealDB checkout (`SURREALDB_DIR`, or `../surrealdb`); without one
they skip and say so.

## Checking SurrealQL

Run `check` after every `.surql` edit, exactly as you would run `cargo check`
after a Rust edit:

```bash
surreal-lsp check queries/                          # a directory
surreal-lsp check --stdin --stdin-filename src/feed.surql \
    --workspace schema/                             # an unsaved buffer
surreal-lsp check queries/ --json --fail-on warning
```

`surreal lsp check` (through the `surreal` CLI) and
`surrealql-language-server check` (the older name, kept for the editor
extensions) are the same command.

| Exit | Meaning |
| --- | --- |
| 0 | Ran to completion; nothing at or above `--fail-on` (default `error`). |
| 1 | Ran to completion; diagnostics at or above the threshold. |
| 2 | Usage error, unreadable input, or a skipped target file. Exit 0 never claims coverage the run did not have. |

Facts a machine consumer must know:

- **`--json` prints one JSON object on stdout.** It is the documented
  spelling of `--format json`, which is still accepted and prints the same
  bytes.
- **Under `--json` (or `--format json`), a failure is the JSON error
  envelope on stderr** and stdout is empty: a usage error (`"kind":
  "usage"`, exit 2, `command` naming the failing command's `--help`), or a
  run that could not start, such as a missing file (`"kind": "not_found"`)
  or an invalid `--config` (`"kind": "invalid"`), still exit 2. Every key is
  present, `null` when unknown: `kind`, `message`, `status`, `code`,
  `request_id`, `hint`, `command`, `docs`, `retry_after_secs`, `exit_code`.
  A completed run (exit 0 or 1, or 2 for a skipped target) prints the report
  on stdout instead.
- **JSON diagnostics are LSP wire objects verbatim**: 0-based lines, UTF-16
  columns, camelCase keys, integer severity (1 error, 2 warning), string
  `code`. Text output is 1-based in both line and column.
- **`--workspace <dir>` supplies schema context** (definitions in other
  files) and is never reported on. Without it, cross-file table references
  look undefined.
- **`--stdin-filename` shadows the on-disk file** of the same path, so an
  edited-but-unsaved buffer checks against the rest of the workspace.
- **`--param <name>` declares a variable your caller binds at runtime**
  (`db.query(sql).bind(("id", id))`), suppressing `undefined-variable` for
  it. `--config file.json` accepts the same JSON an editor sends the LSP.
- **`check` never connects to a database.** `SURREALDB_ENDPOINT` has no
  effect on it.
- **Exit 0 is not proof that SurrealDB accepts the statement.** `check`
  parses with the pinned grammar and does not run the query. The README
  section "What `check` cannot detect" lists what it misses.

## Diagnostic codes

Stable, wire-visible strings from
[`src/semantic/codes.rs`](src/semantic/codes.rs) — never renamed, only
added. Key repairs on the code, not the message text.

| Code | Severity | Meaning |
| --- | --- | --- |
| `parse` | error | Tree-sitter could not parse the source (see the false-positive list below). |
| `unknown-type` | error | A type position holds a word SurrealQL's kind grammar does not have. |
| `unknown-function` | error | A call to a builtin path SurrealDB does not have (`math::nope(1)`, `foo::bar(1)`); `data` carries the suggestion. Paths under `fn::`, `ext::`, `mod::`, `silo::` and `ml::` are user code and never judged. |
| `unknown-table` | warning | A queried table reads as a typo of an explicitly defined one. |
| `unknown-field` | warning | A field not defined on an explicit (closed-schema) table. |
| `permission-denied` | error | Static permission evaluation proved the configured auth context (`authContexts` in `--config`) is denied. |
| `permission-unknown` | warning | Permission evaluation could not decide: a row-level rule, or a `NONE` or `$auth.roles` rule with no `authContexts` configured. |
| `dynamic-target` | warning | A statement target only resolvable at runtime. |
| `argument-type` | error | An argument cannot satisfy the declared parameter type. |
| `argument-count` | error | Too many or too few arguments. |
| `let-type` | error | A `LET $x: T = …` value cannot satisfy `T`. |
| `return-type` | error | A function body returns a value its declared return type rejects. |
| `operator-type` | error | Operand types SurrealDB's operator tables reject (`"a" + 1`). |
| `unknown-method` | error | A method the receiver's type does not have. |
| `undefined-variable` | error | A `$variable` nothing in scope binds (see `--param`). |
| `renamed-function` | error | A builtin called by a name SurrealDB has renamed (`type::thing`). The engine rejects the old name at parse time; `data` carries the new name. |
| `not-callable` | warning | A name the parser accepts but no implementation backs in call form. |
| `field-type` | error | A `DEFINE FIELD` whose `DEFAULT`/`VALUE`/`COMPUTED` cannot satisfy the declared type. |
| `too-deep` | warning | A statement nested more than 256 levels deep, left out of the analysis. Nothing in it was checked. |

Several diagnostics carry structured hints in `data` — for example
`unknown-table` includes `{"table": …, "suggestion": …}`. Prefer the hint
over re-deriving the fix.

## Known false positives — do not "fix" these

The pinned tree-sitter grammar rejects a few shapes that are **valid
SurrealQL**. They surface as `parse` errors. A `parse` error on one of these
shapes is a known grammar gap: **do not change the query**, and do not
"repair" it into something else. The full list with evidence is
[`docs/grammar-gaps.md`](docs/grammar-gaps.md); the shapes:

- A `GRAPHQL_ALIAS` or `GRAPHQL_DEPRECATED` clause on `DEFINE TABLE` or
  `DEFINE FIELD`: `DEFINE FIELD name ON person TYPE string GRAPHQL_ALIAS "fullName";`
- A comma after the last `PERMISSIONS` group:
  `DEFINE TABLE t PERMISSIONS FOR select FULL,;`
- An `enum` with two or more values (SurrealDB 4.0):
  `DEFINE FIELD f ON t TYPE enum<'a', 'b'>;`

These are grammar fixes in the `surrealql-tree-sitter` repository, not
query bugs. Treat any other `parse` error as a real syntax error.

## Contributing rules

- **Compat discipline.** Wire shapes, config keys, diagnostic codes, the
  `check` JSON report, and the `builtins.json` entry shape are pinned by
  [`tests/compat.rs`](tests/compat.rs). Never update a golden to make a
  failure go away; a compat failure is a client-visible change that needs a
  reviewed decision.
- **No new shared dependencies.** The `[dependencies]` section of
  `Cargo.toml` is also the WASM dependency graph. Native-only crates go
  under `cfg(not(target_arch = "wasm32"))`; prefer zero new dependencies.
  The command line is the exception, native-only and deliberate: it is
  parsed with clap, as every component of the `surreal` CLI parses its own
  (`src/native/cli.rs`). `xtask`'s parser stays hand-rolled.
- **Serving writes only the protocol.** stdout is the JSON-RPC channel and
  editors parse stderr, so the stdio server writes no banner, notice or
  deprecation line on either stream, under either executable name.
  [`tests/stdio.rs`](tests/stdio.rs) pins this byte for byte.
- **Never hand-edit a generated file.** `src/grammar_generated.rs` and
  `builtins.json` come from `make builtins`; CI fails if they drift.
- **Small, focused pull requests**, one concern each, with tests in the
  same PR.
