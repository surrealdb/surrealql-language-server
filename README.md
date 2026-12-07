# SurrealQL Language Server

A Language Server Protocol (LSP) implementation for [SurrealQL](https://surrealdb.com/docs/surrealql), the query language of [SurrealDB](https://surrealdb.com).

## Features

- Syntax diagnostics via tree-sitter
- Semantic analysis with schema inference from DDL and query flow
- Hover with type info, permission posture, function signatures, and language badges (SurrealQL vs JavaScript)
- Contextual completions for `record<table>` types, field names, builtin functions, and statement keywords
- Go-to definition and references for tables, fields, functions, and params
- Safe rename of local function definitions
- Code actions for missing `PERMISSIONS` clauses
- Signature help for builtin and user-defined functions
- Call hierarchy with inbound/outbound function call tracking
- Document symbols outlining tables, fields, events, indexes, and functions
- `function() { ... }` bodies parse cleanly with no false diagnostics; `DEFINE FUNCTION` bodies containing scripting functions are detected and labelled as JavaScript

## Requirements

The language server compiles against a [tree-sitter SurrealQL grammar](https://github.com/surrealdb/surrealql-tree-sitter) that must be checked out as a sibling directory:

```
parent/
├── surrealql-language-server/   ← this repo
└── surrealql-tree-sitter/       ← grammar (sibling checkout)
```

Run the setup script to clone or update the grammar:

```bash
bash scripts/setup-grammar.sh
```

Or set `TREE_SITTER_SURREALQL_DIR` to point to an existing checkout:

```bash
TREE_SITTER_SURREALQL_DIR=/path/to/surrealql-tree-sitter cargo build
```

The grammar is **pinned** to a specific commit (`GRAMMAR_REF` in
[`scripts/setup-grammar.sh`](scripts/setup-grammar.sh) and the checkout steps
in CI) because the analysis layer is coupled to the grammar's node kinds.
Bump it deliberately alongside any [`src/semantic/node_kind.rs`](src/semantic/node_kind.rs)
change. Known grammar parse gaps (and the tests that track them) are listed in
[`docs/grammar-gaps.md`](docs/grammar-gaps.md).

## Building

### Native binary

```bash
cargo build --release
# binary at: target/release/surreal-lsp
```

The `server` feature is on by default. It is the language-server program, the
SurrealDB Rust SDK used for live metadata, and the workspace walk. A crate
that only needs `semantic::analyzer::analyze_document` leaves that SDK out:

```bash
cargo add surrealql-language-server --no-default-features
```

`tokio` stays in that build: the portable core uses it. `surrealdb`, `clap`,
`tower-lsp-server` and `walkdir` do not. Building the binaries without
`server` produces a program that exits immediately and says the feature is
required.

The build also produces `target/release/surrealql-language-server`, the same
program under the name the editor extensions look for. Both serve the LSP over
stdio with `stdio`, and both write nothing but the protocol while they do.
Run directly, no arguments (or `--stdio`) also serves, the legacy behaviour
the editor extensions rely on.

### With the `surreal` CLI

The [`surreal`](https://github.com/surrealdb/surrealdb-cli) command installs
and runs the server as its `lsp` component, from download.surrealdb.com:

```bash
surreal install lsp
surreal lsp            # prints help
surreal lsp stdio      # what an editor starts; stdio, nothing else written
surreal lsp check queries/
```

Through the launcher, which sets `SURREAL_CLI_LAUNCHER`, no command prints
help instead of serving, as with every other `surreal` component. Configure
editors with `surreal lsp stdio`; `surreal lsp --stdio` still works.

See [`docs/publishing.md`](docs/publishing.md) for how it gets there.

### Browser WASM package

Build the wasm-bindgen npm package (outputs to `pkg/`):

```bash
bash scripts/build-wasm.sh
```

Requirements:

- `wasm-bindgen` CLI (`cargo install wasm-bindgen-cli --version 0.2.108`)
- `wasm-opt` (`cargo install wasm-opt`)
- On macOS, a wasm-capable clang (e.g. `brew install llvm`; the script auto-detects Homebrew LLVM)

#### Browser hosts (Surrealist, etc.)

Initialize the module with `fetch` + `arrayBuffer`, then pass the bytes to the default export — the same pattern used by [`@surrealdb/wasm`](https://github.com/surrealdb/surrealdb.js/tree/main/packages/wasm). Avoid passing a URL string directly to `init()` when the build pipeline pre-gzips `.wasm` assets in place: browsers only gunzip automatically when the response carries `Content-Encoding: gzip` (S3 production uploads do; many static preview servers do not).

```ts
import init, { WasmLanguageServer } from "@surrealdb/surrealql-language-server";
import wasmUrl from "@surrealdb/surrealql-language-server/surrealql_language_server_bg.wasm?url";

const wasmCode = await fetch(wasmUrl).then((response) => response.arrayBuffer());
await init({ module_or_path: wasmCode });

const server = new WasmLanguageServer({ /* callbacks */ });
```

The `./surrealql_language_server_bg.wasm` export is declared in `pkg/package.json` for bundlers that resolve deep imports.

## Testing

Tests need the grammar sibling checkout (see Requirements above) —
run `bash scripts/setup-grammar.sh` or set `TREE_SITTER_SURREALQL_DIR`
first, then:

```bash
cargo test
```

## Repository Layout

```text
.
├── src/
│   ├── main.rs               # LSP stdio entry point (+ panic hook)
│   ├── config.rs             # workspace settings (+ validation warnings)
│   ├── grammar.rs            # tree-sitter language binding, curated builtin prose
│   ├── grammar_generated.rs  # @generated builtin catalogue — do not edit by hand
│   ├── core/
│   │   ├── server.rs         # transport-agnostic request handlers
│   │   ├── dispatch.rs       # JSON-RPC dispatch table (shared with WASM)
│   │   ├── client.rs         # LspNotifier / WorkspaceLoader / MetadataProvider traits
│   │   ├── state.rs          # shared server state
│   │   └── completion_context.rs
│   ├── native/               # tower-lsp adapter, walkdir loader, SurrealDB metadata,
│   │                         #   and the headless `check` subcommand (check.rs)
│   ├── wasm/                 # wasm-bindgen adapter (Surrealist)
│   └── semantic/
│       ├── analyzer.rs       # document analysis (parse + extract + syntax diagnostics)
│       ├── model.rs          # merged workspace model, semantic diagnostics, code actions
│       ├── codes.rs          # stable Diagnostic.code registry
│       ├── types.rs          # DocumentAnalysis, TableDef, FunctionDef, ...
│       ├── type_expr.rs      # SurrealQL type expression parser
│       └── text.rs           # LSP range utilities
├── xtask/                    # code generator (see Builtin Function Catalogue)
│   └── src/
│       ├── engine_tables.rs  # names, dispatch and rename tables
│       ├── signatures.rs     # argument types, from the `fnc/` and `runtime/` implementations
│       ├── returns.rs        # return types, from the function registry
│       ├── methods.rs        # method receiver tables
│       ├── probe.rs          # `verify-returns`: checks the engine by running it
│       ├── emit.rs           # joins them and renders the catalogue as Rust
│       └── emit_json.rs      # renders the same catalogue as builtins.json
├── tests/
│   ├── lsp.rs                # analyzer/model integration tests
│   ├── core_server.rs        # end-to-end server tests (mock notifier)
│   ├── dispatch.rs           # JSON-RPC wire tests
│   ├── check.rs              # end-to-end tests for the check subcommand
│   ├── conformance.rs        # silence sweep over SurrealDB's own corpus
│   ├── generated_catalogue.rs # catalogue freshness + shape invariants
│   ├── compat.rs             # backwards-compatibility tripwires
│   └── common/               # shared mocks for the three boundary traits
├── docs/
│   ├── ai-plan.md            # opportunity map for the AI-agent surfaces
│   ├── grammar-gaps.md       # known gaps at the pinned grammar revision
│   ├── pain-points.md        # audited pain-point catalog + status
│   ├── perf-baseline.md      # latency baseline measurements
│   └── perf-plan.md          # latency targets `cargo bench` gates on
├── AGENTS.md                 # agent-facing contract: check loop, codes, gaps
├── llms.txt                  # machine-readable resource index
├── builtins.json             # @generated catalogue-as-data — do not edit by hand
├── build.rs                  # compiles tree-sitter grammar (C)
└── scripts/
    └── setup-grammar.sh      # clones/updates the grammar sibling repo
```

## Editor Integration

The server communicates over `stdio` and works with any LSP-compatible editor.

### Settings

Settings arrive via `initializationOptions` or `workspace/didChangeConfiguration`,
either under a `surrealql` key or at the root. Every key accepts both `camelCase`
and `snake_case`. An unknown key is reported through `window/logMessage` with a
did-you-mean suggestion rather than ignored.

#### `analysis.schemalessDiagnostics`

Decides which diagnostics apply to a table declared `SCHEMALESS`, where ad-hoc
fields are legal SurrealQL.

| Value | Behavior |
| --- | --- |
| `quiet` *(default)* | Report none of `unknown-field`, `field-type`, `unknown-type`, `permission-denied`, `permission-unknown` on such a table. |
| `errors` | Report only `field-type` and `unknown-type` — the two faults SurrealDB itself raises. The advisory three stay quiet. |
| `strict` | No exemption: check a `SCHEMALESS` table exactly as a `SCHEMAFULL` one. |

```jsonc
{ "surrealql": { "analysis": { "schemalessDiagnostics": "errors" } } }
```

`errors` is worth preferring over the default if you want a quiet editor without
hiding real failures. SurrealDB coerces `DEFAULT`, `VALUE` and `COMPUTED` to the
declared type on a `SCHEMALESS` table too, and it refuses to parse an unknown
type name at all — so under `quiet` a file that always fails can look clean.

The setting keys on the **keyword**. A bare `DEFINE TABLE t` is schemaless to the
engine, but it declares nothing, so it keeps the diagnostics it would have had
anyway.

#### `analysis.maxSyntaxDiagnostics`

Upper bound on **syntax** diagnostics (`parse`, `unknown-type`,
`unknown-function`, `renamed-function`) per document, so a pathological buffer
cannot flood the problems panel. Default `2000`, raised from `100`. Set it to
`0` to report every one.

```jsonc
{ "surrealql": { "analysis": { "maxSyntaxDiagnostics": 0 } } }
```

This counts **diagnostics, not lines** — no setting limits how long a document
may be. Semantic and type diagnostics are uncapped; they are derived from the
definitions and query facts in the file, so the code itself bounds them.

Two unrelated limits do apply to the *workspace scan*, and neither is
configurable: files over 2 MB are skipped, and at most 5,000 `.surql` files are
indexed. Both are reported through `window/logMessage` when they bite. They
affect which files contribute schema, not the diagnostics on the file you have
open.

#### Other analysis settings

| Key | Default | Effect when `false` |
| --- | --- | --- |
| `analysis.enableTypeChecking` | `true` | Turns off the whole type pass: `argument-type`, `argument-count`, `let-type`, `return-type`, `operator-type`, `unknown-method`, `undefined-variable`, `field-type`, `not-callable`. `unknown-type`, `unknown-function` and `renamed-function` survive — they are syntax faults. |
| `analysis.enablePermissionAnalysis` | `true` | Turns off `permission-denied` and `permission-unknown` on every table. |
| `analysis.externalParams` | `[]` | Not a toggle: names the variables your caller binds at runtime (`db.query(sql).bind(("id", id))`, or Surrealist's variables panel) so `undefined-variable` does not flag them. |

## Using with AI agents

The same analysis the editor shows is available headless, so coding agents,
CI jobs and pre-commit hooks can run the generate → check → repair loop:

```bash
surreal-lsp check queries/
surreal-lsp check --stdin --stdin-filename src/feed.surql --workspace schema/
surreal-lsp check queries/ --json --fail-on warning
```

`surreal lsp check`, through the `surreal` CLI, and `surrealql-language-server
check`, under the older name, are the same command.

| Exit | Meaning |
| --- | --- |
| 0 | Ran to completion; nothing at or above `--fail-on` (default `error`). |
| 1 | Ran to completion; diagnostics at or above the threshold. |
| 2 | Usage error, unreadable input, or a skipped target file. |

`--json` (or `-j`) prints one object whose diagnostics are LSP wire objects
verbatim (stable codes, 0-based UTF-16 ranges, structured `data` hints),
plus a `summary`, the `scan` losses, and the `exitCode`. `--format json`,
the older spelling, still works and prints the same bytes.

```jsonc
{
  "files": [{ "path": "queries/feed.surql", "diagnostics": [ /* LSP Diagnostic */ ] }],
  "summary": { "filesChecked": 1, "errors": 0, "warnings": 1, "information": 0, "hints": 0 },
  "scan": { "walkErrors": 0, "skippedOversize": 0, "skippedUnreadable": 0, "fileCapHit": false },
  "exitCode": 0
}
```

### What `check` cannot detect

`check` reads the source and does not run it. Exit code 0 means that `check`
found no fault. It does not prove that SurrealDB accepts the statement.

These faults are outside what `check` can see:

- **Syntax that the grammar and the engine disagree on.** `check` parses with
  the pinned tree-sitter grammar, not with the SurrealDB parser. Each accepts
  some statements that the other rejects.
  [`docs/grammar-gaps.md`](docs/grammar-gaps.md) lists the known differences.
- **Faults that depend on data.** `check` does not connect to a database, so
  it cannot see record contents, `$param` values bound at run time, or the
  result of a row-level permission.
- **Functions that it cannot see.** A call to a `fn::` function that is not
  defined in the checked files or in `--workspace` is not checked. Calls to
  `ext::`, `mod::`, `silo::` and `ml::` functions are never checked.
- **Builtins from a different SurrealDB release.** The builtin catalogue,
  [`builtins.json`](builtins.json), comes from one SurrealDB release. A
  function or a namespace that a later release adds is reported as
  `unknown-function`, and a function that a later release removes is not
  reported.

[`AGENTS.md`](AGENTS.md) is the agent-facing contract: the check loop, the
diagnostic-code table, and the known grammar gaps an agent must not "fix".
[`llms.txt`](llms.txt) indexes the machine-consumable resources, including
[`builtins.json`](builtins.json).

Recipes:

- **CI**: run `check` over your `.surql` directories with
  `--fail-on warning`; exit codes 1 and 2 fail the job.
- **pre-commit**: `surreal-lsp check $(git diff --cached --name-only -- '*.surql')`
  (skip when the list is empty).
- **Claude Code**: add "Run `surreal-lsp check <file>` after
  every `.surql` edit" to `CLAUDE.md`, or point it at [`AGENTS.md`](AGENTS.md).
- **Cursor**: the same instruction in `.cursor/rules`.
- **Zed**: the extension already ships this server for editing; use `check`
  for the headless loop.

## Grammar Development

The tree-sitter grammar lives in the sibling [`surrealql-tree-sitter`](https://github.com/surrealdb/surrealql-tree-sitter) repo. After editing `grammar.js`:

```bash
cd ../surrealql-tree-sitter
npx tree-sitter generate
npx tree-sitter test
```

The `src/parser.c` is auto-generated and should not be edited directly. JavaScript scripting function bodies (`function() { ... }`) are handled by an external C scanner at `src/scanner.c` which tracks brace depth, strings, template literals, and comments.

## Builtin Function Catalogue

`src/grammar_generated.rs` holds every builtin SurrealDB accepts — 434 functions with their argument types, return types, arity and method receivers. It is committed, and generated from a SurrealDB checkout rather than written by hand:

```bash
make builtins            # or: cargo xtask generate-builtins --surrealdb ../surrealdb
make builtins-check      # compare without writing
```

Pass `--surrealdb <path>` or set `SURREALDB_DIR` (`make builtins SURREALDB=/path/to/surrealdb`). The checkout must be at the revision the catalogue header records. `--check` is what `tests/generated_catalogue.rs` runs. Never edit the generated files by hand.

The same generator run also writes [`builtins.json`](builtins.json) — the
catalogue as data, for anyone building SurrealQL tooling outside this crate.
It is committed, freshness-checked in CI alongside the Rust rendering,
attached to every GitHub release, and shipped in the npm package
(`@surrealdb/surrealql-language-server/builtins.json`). One encoding rule
matters to consumers: `params: null` means the signature is unknown —
never read it as zero-arity.

These targets do not need the grammar checkout: `cargo run --package xtask` never builds the root package, so `build.rs` does not run.

The generator reads five places in the engine: `expr/src/expr/builtin_paths.rs` for the names, `core/src/fnc/mod.rs` for the dispatch tables, `core/src/exec/function/method.rs` for the method tables, the `pub fn` signatures under `core/src/fnc/` and `runtime/src/` for the argument types, and `core/src/exec/function/builtin/` for the return types.

SurrealDB never reads its own return-type registry, so a wrong declaration there would compile and ship. To check them by running them:

```bash
make verify-returns      # or: cargo run -p xtask --features probe -- verify-returns --surrealdb ../surrealdb
```

This boots an in-memory engine, calls every function with synthesised arguments, and compares the answer with what the catalogue records. It compiles the whole engine, hence the feature flag and the few minutes on a cold build. Run it after a SurrealDB version bump.

The engine it runs is the published `surrealdb-core` that `xtask/Cargo.toml` names, not the checkout, and the task refuses a checkout of another major version. That crate is still 3.x: raising it to 4.x also needs the root crate's `wasm-bindgen-futures` pin at 0.4.79 or later, which the WASM build depends on.

## CI

`check.yml` runs `cargo fmt --check`, `cargo test` and `cargo test -p xtask` on every push and pull request, and checks that `scripts/package.sh` still packages `surreal-lsp` in the launcher's layout. The grammar and SurrealDB sibling repos are cloned automatically, both pinned, so the catalogue freshness check runs in CI. `publish.yml` runs the same checks before it publishes anything.

## Releases

Publishing a GitHub release runs `publish.yml` on its tag, which checks the
commit, then publishes it everywhere at once:

- **GitHub release**: the platform binaries the editor extensions download,
  `builtins.json`, and the npm `.tgz`.
- **[crates.io](https://crates.io)**: the Rust crate.
- **npm**: the scoped browser WASM package
  [`@surrealdb/surrealql-language-server`](https://www.npmjs.com/package/@surrealdb/surrealql-language-server),
  built with `scripts/build-wasm.sh` (`cargo` → `wasm-bindgen` → `wasm-opt`).
- **download.surrealdb.com**: `surreal-lsp` under `cli/lsp/`, in the layout
  the `surreal` launcher installs from, on five platforms including Intel
  macOS. This job waits for approval in the `release` environment.

Release checklist:

1. Bump `version` in [`Cargo.toml`](Cargo.toml) and [`pkg/package.json`](pkg/package.json), and merge.
2. Publish a GitHub release with the tag `vX.Y.Z`. Tick *Set as latest
   release* if `surreal install lsp` should install it.
3. Approve the *Publish to download.surrealdb.com* job when it asks.
4. Confirm the run succeeds, the package appears on npm, and the release
   assets include the platform binaries, the npm `.tgz`, and `builtins.json`.

[`docs/publishing.md`](docs/publishing.md) describes the bucket layout, which
pointers a release moves, the safety checks and the one-time setup.

npm publishing uses [Trusted Publishing](https://docs.npmjs.com/trusted-publishers/) (OIDC from GitHub Actions). Before the first publish, an `@surrealdb` org admin must configure a trusted publisher on the package's npm **Access** page ([`@surrealdb/surrealql-language-server`](https://www.npmjs.com/package/@surrealdb/surrealql-language-server)) with:

- Repository owner: `surrealdb`
- Repository name: `surrealql-language-server`
- Workflow filename: `publish.yml` (exact match, case-sensitive)

The publish workflow intentionally does **not** set `registry-url` on `actions/setup-node` — that option writes an `.npmrc` which forces token auth and breaks OIDC ([npm/cli#8730](https://github.com/npm/cli/issues/8730)). Do not add a `NODE_AUTH_TOKEN` secret for this job.

If the first publish still fails with a misleading `404`, an org admin can bootstrap the package once locally (`bash scripts/build-wasm.sh && npm publish --access public` from `pkg/`), then configure the trusted publisher for subsequent releases.
