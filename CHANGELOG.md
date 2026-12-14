# Changelog

## Unreleased

### Added

- **`unknown-function`, a new diagnostic code (error).** A call to a builtin
  path that SurrealDB does not have, such as `math::nope(1)` or `foo::bar(1)`,
  is now reported, with the engine's own did-you-mean in the message and as
  `{"function", "suggestion"}` in `data`. SurrealDB rejects such a call at
  parse time, so the check runs in the syntax pass and type checking does not
  turn it off. Calls under `fn::`, `ext::`, `mod::`, `silo::` and `ml::` name
  user code and are never judged.
  ([#66](https://github.com/surrealdb/surrealql-language-server/issues/66))

### Fixed

- **`unknown-type` reported type names SurrealDB 4.0 accepts.** `DEFINE
  FIELD c ON t TYPE i8` and `… TYPE f16` failed `check` with exit 1. The
  sized number types (`i8` … `u64`, `f16` … `f64`), `bigdecimal`, `date`,
  `time`, `timestamp`, `interval`, `enum` and the `tb` alias of `table` are
  now known. A name SurrealDB does not have, such as `int32`, is still
  reported. An `enum` with two or more values (`enum<'a', 'b'>`) is still a
  `parse` error: the pinned grammar does not parse it yet.
  ([#65](https://github.com/surrealdb/surrealql-language-server/issues/65))
- `SELECT * FROM person WHERE;` is now a `parse` error. The grammar accepts a
  `WHERE` with no condition, but SurrealDB does not, so `check` exited 0 on a
  statement that cannot run.
  ([#66](https://github.com/surrealdb/surrealql-language-server/issues/66))
- **`unknown-field` flagged nested `SET` targets SurrealDB accepts.** Since
  the `329dcec` grammar pin (0.6.4), `UPDATE $r SET dragon.name = "Fatalis"`
  parses, and the `parse` error #56 reports is gone. The whole path then had
  to match a `DEFINE FIELD`, so on a SCHEMAFULL table `unknown-field` flagged
  writes SurrealDB 3.3.5 accepts: a key below an `any`, `FLEXIBLE` or
  literal-typed field, an array element (`tags[0]`), and a write below an
  undefined field on the way to a defined one (`SET a.c = 1` or
  `SET a = { b: 1 }` with `a.b` defined). A nested target is now judged by
  its root field: a root with a TYPE admits what is below it, and a root with
  no TYPE admits array elements but no undefined key. The did-you-mean fixes
  the root and keeps the rest of the path (`dragons.name`, not `dragons`).
  Still not reported, though SurrealDB refuses them: a typo below a closed
  `object` (`dragon.nmae`), a key a literal type does not name, and
  `SET a = 5` with only `a.b` defined.
  ([#56](https://github.com/surrealdb/surrealql-language-server/issues/56))

### Changed

- **The builtin catalogue now comes from SurrealDB v4.0.1** (`1126de404`),
  not `9d9a5b069` (3.3). It has 479 functions instead of 434, so hover,
  signature help and completion now know `type::i32`, `time::trunc` and the
  other functions 4.0 added, such as the `interval::` and `enum::` families
  (#68). `duration::set_*` and `object::matches`, which 4.0 removed, are gone,
  so no name reports `not-callable` now. `builtins.json` keeps its shape. Its
  method tables add the `Date`, `Time`, `Timestamp` and `Interval` receivers,
  and no file method is marked experimental.
- `cargo xtask generate-builtins` reads the SurrealDB 4 source layout: the
  names from `expr/src/expr/builtin_paths.rs`, the methods from
  `exec/function/method.rs`, and the signatures from `runtime/src` as well as
  `fnc/`. It no longer reads a 3.x checkout.
- **`renamed-function` is now an error, not a warning.** SurrealDB 3.3.5 and
  4.0.1 reject an old spelling such as `type::thing(…)` at parse time, so
  `check` exited 0 on a statement that cannot run. The check moved to the
  syntax pass, so type checking no longer turns it off, and `data` now holds
  `{"function", "suggestion"}`. The quick fix is unchanged.
  ([#66](https://github.com/surrealdb/surrealql-language-server/issues/66))
- `grammar::is_builtin_function` no longer resolves old spellings, so
  `is_builtin_function("type::thing")` is now `false`, as its documentation
  already said. It now also accepts constants such as `math::PI`.

### Fixed

- **Table and field `PERMISSIONS` clauses were ignored** (#67). `DEFINE
  TABLE user SCHEMAFULL PERMISSIONS FULL; CREATE user …` reported
  `permission-unknown` ("No explicit permission rule found"), and so did
  `PERMISSIONS FOR select, create, update, delete FULL`. The analyzer read
  the clause in the shape of an older grammar, so it found no actions and no
  `FULL` or `NONE`. A SCHEMALESS table showed no warning only because the
  default `analysis.schemalessDiagnostics` hides `permission-unknown` there.
  Now the table's rules decide a write, as in the engine:
  - `FULL` allows it. When two groups name one action, the last one wins.
    When a `DEFINE FIELD` or `DEFINE FUNCTION` has two `PERMISSIONS` clauses,
    the last one replaces the first, and so does a `DEFINE TABLE` on
    SurrealDB 3.x. SurrealDB 4.0 refuses a `DEFINE TABLE` with two.
  - `NONE` and a `$auth.roles` rule give `permission-denied` or nothing for
    an auth context you set in `authContexts`. Without one, they give
    `permission-unknown`: the built-in `viewer` context does not say whether
    a record user or a root, namespace or database user runs the query, and
    those bypass table permissions.
  - Any other `WHERE` rule stays `permission-unknown`.
  - A field's rule takes no part. The engine keeps a denied field's old
    value and lets the write through.
- **A `DEFINE FIELD`'s `PERMISSIONS FOR delete` passed `check`.** SurrealDB
  refuses to parse it ("Can't define permission DELETE for fields"). It is
  now a `parse` error. An `ALTER FIELD` with `FOR delete` stays valid, as in
  the engine.
- **An unfinished `PERMISSIONS FOR create` read as `NONE`.** The analyzer
  took tree-sitter's MISSING placeholder for the keyword.
- **The hover's `Permissions:` line.** A table is `public` when `FULL`
  covers every action, and `gated` when one action is left out, because that
  action is `NONE`. `PERMISSIONS FULL` showed `gated`.
- **`ALTER TABLE … PERMISSIONS` and `ALTER FIELD … PERMISSIONS` were
  ignored.** `DEFINE TABLE t; ALTER TABLE t PERMISSIONS FULL; CREATE t;` still
  reported `permission-unknown`. An `ALTER` now replaces the defined table's or
  field's whole rule set, as in the engine, in the same file or in another
  workspace file:
  - An `ALTER FIELD` makes the field actions it leaves out `NONE`, which a
    `DEFINE FIELD` does not.
  - When one `ALTER` has two `PERMISSIONS` clauses, the last one counts.
  - An `ALTER` of a table or field that no `DEFINE` creates changes nothing.
  - A later `DEFINE` of the same table or field in the same file wins over the
    `ALTER`.
  - Across files, an `ALTER` applies after every `DEFINE`. When two files
    alter one table, the later path wins.
  - The "Add PERMISSIONS clause" code action is not offered for a table that
    an `ALTER` gives rules.

  The other `ALTER` clauses are still not read.

- **The "Add PERMISSIONS clause to table" code action wrote a clause that
  does not parse, and that opened the table to reads.** It inserted
  `PERMISSIONS FOR select FULL, create NONE, update NONE, delete NONE`,
  which SurrealDB and the grammar both reject: every group needs its own
  `FOR`. Fixed by hand, that clause also let every record user select from
  a table that had denied them, because a table with no PERMISSIONS clause
  is `PERMISSIONS NONE`. It now inserts `PERMISSIONS FOR select NONE, FOR
  create NONE, FOR update NONE, FOR delete NONE`: the same access the table
  had, with one group per action to edit.
- **The "Add PERMISSIONS clause to table" action was listed for every table
  in the file, wherever the cursor was.** A schema file with 50 tables
  without a PERMISSIONS clause showed 50 entries in the quick-fix menu on
  any line. It is now offered only for a `DEFINE TABLE` on a line the
  request covers.

### Compatibility

- `check` exits 1 for a write that a `NONE` or `$auth.roles` table rule
  denies to an auth context set in `authContexts`. That write gave a
  `permission-unknown` warning before.
- `unknown-field` no longer reports a nested `SET` target below a root
  defined with a TYPE, so `check --fail-on warning` can exit 0 where it
  exited 1, also for a typo below a closed `object` that SurrealDB refuses.
- Rust API, breaking: `MergedSemanticModel::code_actions` takes the request
  `range` after `analysis`.

## 0.6.4 — 2026-11-17

### Grammar

- The grammar pin moves from `cb2e6b5` to `329dcec`. A block `IF … { } ELSE
  { }` in expression position, `SYSTEM`, `RETRY` and `MAXDEPTH` now parse; across an 83-file
  production schema, files with a `parse` error fell from 45 to 2. See
  `docs/grammar-gaps.md`.
- `ALTER FIELD` and a legacy `IF … THEN … END` branch now parse too. A
  function body that can return from inside such a legacy branch is no
  longer given an inferred return type: `{ IF $c THEN RETURN 1 END; RETURN
  'a'; }` inferred `string`.

### Added

- **A `server` Cargo feature, on by default.** It is the language-server
  program, the SurrealDB Rust SDK used for live metadata, and the workspace
  walk. A crate that only calls `semantic::analyzer::analyze_document` can
  leave it out (`cargo add surrealql-language-server --no-default-features`)
  and then does not link `surrealdb`, `clap`, `tower-lsp-server` or
  `walkdir`; `tokio` stays, because the portable core uses it. `cargo build`
  and `cargo install` still produce `surreal-lsp`. Built without `server`,
  the binaries exit immediately and say the feature is required.

### Fixed

- **The wasm build faulted once about 20K characters of schema had been
  parsed.** `setLiveMetadata` with 2000 `DEFINE TABLE` statements, or a
  realistic 400-statement schema, trapped with `memory access out of bounds`
  or `unreachable` (Electron on Linux turns that into a renderer `SIGSEGV`).
  On `wasm32-unknown-unknown`, tree-sitter's C runtime allocated through
  `tree-sitter-language`'s `stdlib.c`, a bump allocator meant for a wasmtime
  store. Nothing set its heap, so it started at address 0 and grew through
  the Rust stack and heap, then aborted at 4 MiB. The module now hands
  tree-sitter Rust's allocator when it starts.
- **A deeply nested statement overflowed the stack.** The semantic walks
  recurse once per tree level, so a 2000-term `1 + 1 + …`, or about 1000
  nested parentheses, trapped the wasm build and could overflow a native
  thread. A top-level statement deeper than 256 levels is now left out of the
  analysis with a `too-deep` warning; the rest of the document is analysed as
  before. Hover and go-to-definition no longer recurse over a nested type
  under the cursor either.

### Compatibility

- LSP wire: one new diagnostic code, `too-deep` (warning), and none renamed.
- Cargo: the `server` feature is new and on by default, so a default build
  is unchanged.

### Build and release

- Publishing to download.surrealdb.com signs in through a GitHub OIDC role
  instead of the organisation's shared AWS key pair. The role trusts only
  `publish.yml` on a `v*` tag in the `release` environment, and can only
  list, read and write `cli/lsp/`, with no deletes.
  [`docs/publishing.md`](docs/publishing.md) describes the role and the
  environment and tag ruleset it relies on.
- The release workflows clear zizmor's high-severity findings: workflow
  inputs reach scripts through step environment variables, no build cache
  feeds a published artifact, and the notification App token asks only for
  `contents: write`.
- `rustls` 0.23.42 → 0.23.46 in `Cargo.lock`.

## 0.6.3 — 2026-10-15

### Added

- **`--version` (or `-v`) prints `X.Y.Z for <os> on <arch>`**, the line
  every component of the `surreal` CLI prints, such as `0.1.0 for macos on
  aarch64`. It no longer starts with `surreal-lsp`, or names the source and
  grammar the binary was built from: `initialize`'s `serverInfo.version` and
  `check --json`'s `version` still do. `-V` still works, hidden from help.
  With `--json` (or `-j`), before or after it, it prints `{"arch", "os",
  "version"}` instead.
- **`check --json`** (or `-j`), the flag every component of the `surreal` CLI
  shares, is the documented spelling of `check --format json` and prints the
  same bytes. `--format` is still accepted, and hidden from help; `--json`
  beside `--format json` is redundant, beside `--format text` a usage error.
- **The JSON error envelope.** With `--json` (or `-j`, alone or among other
  short flags, or `--format json`) among the arguments, a usage error, clap's
  included, is one JSON object on stderr instead of clap's text, as in every
  other component of the `surreal` CLI: `kind` `"usage"`, clap's message
  (with the lines it sets under it, such as the missing arguments), and the
  failing command's `--help` as `command`, exit 2.
  `check --json` reports a run that cannot start (a missing file, an invalid
  `--config`) the same way, with nothing on stdout; the exit code stays 2.
  Without `--json`, errors read as before.

## 0.6.2 — 2026-10-14

### Changed

- **`surreal lsp` prints help; `surreal lsp stdio` serves.** Under the
  `surreal` launcher (`SURREAL_CLI_LAUNCHER` set and not empty), running with
  no command now prints help and exits 2, as every other `surreal` component
  does, instead of silently waiting on stdin for an editor. The new `stdio`
  command serves the LSP, and accepts the `--stdio` that LSP clients append.
  Started any other way, the executable keeps the legacy behaviour: no command,
  or `--stdio`, serves, so the editor extensions are unaffected.

## 0.6.1 — 2026-10-14

### Added

- **`check`: diagnostics without an editor.** `surreal-lsp check [paths…]`
  runs the parse and semantic diagnostics the editor shows, with no LSP
  lifecycle, over files, directories or stdin (`--stdin`,
  `--stdin-filename`), and exits 0, 1 or 2 (`--fail-on` sets the
  threshold). `--workspace <dir>` supplies schema context, `--config` takes
  the JSON an editor sends, and `--format json` prints the LSP wire
  diagnostics verbatim. It never connects to a database. A skipped target
  file is exit 2, so exit 0 never claims coverage the run did not have. See
  [`AGENTS.md`](AGENTS.md).
- **`surreal-lsp`, run as `surreal lsp` by the `surreal` CLI.** The server's
  executable is now `surreal-lsp`, and every release publishes it to
  download.surrealdb.com under `cli/lsp/`, in the launcher's layout, for
  `linux-amd64`, `linux-arm64`, `darwin-arm64`, `windows-amd64` and, for the
  first time, `darwin-amd64` (Intel macOS). `surrealql-language-server` is
  still built, as the same program under the old name, and the GitHub release
  assets keep their names, so editor extensions find the server as before.
  Serving over stdio writes only the protocol under either name: no banner,
  notice or deprecation line on stdout or stderr. See
  [`docs/publishing.md`](docs/publishing.md).
- **The command line is parsed with clap**, as in every other component of
  the `surreal` CLI. `--help` names the command the way it was typed: `surreal
  lsp check` when started by the launcher (`SURREAL_INVOKED_AS`).

- **Closures are typed, and calls through them are checked.**
  `LET $double = |$x: int| $x * 2;` now binds `$double` to `|$x: int| -> int`
  instead of `unknown`. The parameters come from the closure as written; the
  result is the declared `-> T` when there is one, otherwise what the body was
  read to produce — a `Block` body through its `RETURN`s and trailing
  expression, a bare-expression body through the expression itself. Hover,
  completion detail and signature help (`$double(`) all show it, and
  `LET $y = $double(20)` binds `$y` to `int`.

  A call through the variable is checked as the engine checks it
  (`exec/physical_expr/function/closure.rs`): `$double("asdasd")` reports
  ``Argument 1 of `$double` expects `int`, found `string`.`` (`argument-type`),
  and `$double()` reports ``expects 1 argument, found 0`` (`argument-count`).
  Two engine facts shape the count check: an unannotated parameter is `any`,
  which may be omitted, and extra arguments are dropped rather than rejected,
  so only the lower bound is ever reported. A closure declared `-> T` has its
  result checked against `T` (`return-type`), as a `DEFINE FUNCTION` does.

  The new type fits a parameter declared with the bare kind `function` — the
  engine's own spelling for every closure, and what every closure-taking
  builtin declares — and nothing else. A variable typed only as `function` is
  never judged: its parameters are not visible.

- **`builtins.json`**: every builtin function SurrealDB accepts, with
  signatures, return types, arity, renames and method receivers, generated
  from the engine's source by `cargo xtask generate-builtins` beside the Rust
  catalogue and held fresh by the same test. It is committed at the
  repository root, attached to every GitHub release, and shipped in the npm
  package as `@surrealdb/surrealql-language-server/builtins.json`.

### Changed

- **`DEFINE INDEX … FULLTEXT`, `COUNT` and `DISKANN` no longer report a false
  syntax error.** `DEFINE INDEX OVERWRITE article_body_search ON article FIELDS
  body FULLTEXT ANALYZER english BM25;` reported ``Invalid SurrealQL syntax
  near `FULLTEXT ANALYZER english BM25`.`` — the grammar's `IndexClause` knew
  only the pre-3.0 `SEARCH ANALYZER` spelling. The grammar pin moves to
  `cb2e6b5`, which parses every index kind SurrealDB 3 reads
  (`syn/parser/stmt/define.rs`, `parse_define_index`): `FULLTEXT` with
  `ANALYZER`, `BM25 [(k1, b)]` and `HIGHLIGHTS` in any order and none
  required; `COUNT [WHERE …]`; `DISKANN` with `DIST`, `TYPE`, `DEGREE`,
  `L_BUILD`, `ALPHA` and `HASHED_VECTOR`; `HASHED_VECTOR` on `HNSW`; the
  `DISTANCE` spelling of `DIST`; the `F16`, `I8` and `U8` vector types; and
  the `COSINE_NORMALIZED` and `INNER_PRODUCT` distances. The clauses appear
  verbatim among the index's options in hover, as `HNSW` already did — and
  `OVERWRITE` / `IF NOT EXISTS` no longer do, which they wrongly had. The
  pre-3.0 `SEARCH ANALYZER` and `MTREE` forms still parse. Across SurrealDB's
  own `language-tests/` corpus the move fixes the parse of 42 files and
  regresses none; `DISKANN` leaves the list of completions the grammar cannot
  parse. Recorded in `docs/grammar-gaps.md`.

- **Grammar pin moved to `df12d94`** (upstream `master` of
  `surrealql-tree-sitter`), from `826d0c2`. Four shapes the earlier revision
  rejected or mis-nested on valid SurrealQL no longer produce a false `parse`
  diagnostic: a closure with a bare-expression body (`|$x: int| $x * 2`),
  `UNSET` with a field list (`UPDATE person:tobie UNSET name, email, age`),
  `SHOW CHANGES FOR TABLE person SINCE 1` with a versionstamp, and mock
  syntax (`|test:1..4|`). Binary operators now nest by the engine's
  precedence. Across SurrealDB's own `language-tests/` corpus the move fixes
  the parse of 91 files and regresses none. `docs/grammar-gaps.md` records
  what the new revision still rejects.

- **Arithmetic chains are flattened on both sides.** With operators nested
  by precedence, `1 + "a" * 3` carries `"a" * 3` as the *right* operand of
  `+`, and a chain nested there used to be typed with its diagnostics
  discarded. `semantic::infer` now flattens a chain on either side before
  regrouping it with the engine's binding powers, so every nested chain is
  judged exactly once — and the regrouping now distinguishes every rank of the
  engine's `BindingPower`, not only the arithmetic three. That matters for
  what is *provable*: `$a AND $b = "x" + 1` groups as
  `$a AND ($b = ("x" + 1))`, whose right side may never run, and is no longer
  reported.

### Compatibility

- `--version` (or `-V`) is new, and prints the executable's name, the
  release, and the source and grammar it was built from: `surreal-lsp 0.6.1
  (…)`. `initialize`'s `serverInfo.version` is unchanged. 0.6.3 changes the
  `--version` line.
- `check`'s flags, exit codes and JSON report are pinned by
  `tests/compat.rs` from this release on. Its usage errors are worded by clap
  and exit 2.

## 0.6.0 — 2026-08-17

### Performance

Editor-facing latency, measured on a 3200-line (166 KB) file and a 200-document
workspace, release profile:

| Operation | Before | After |
|-----------|--------|-------|
| Semantic tokens, whole document | 2510 ms | 13.5 ms |
| Semantic tokens, 40-line viewport | 2513 ms | 0.64 ms |
| `analyze_document` | 6309 ms | 59.3 ms |
| Hover and go-to cursor lookup | 2.44 ms | under 1 µs |
| Table completion, 800 tables | 21.5 ms | 0.22 ms |
| Unknown-table check, 200 documents | 8.90 ms | 0.80 ms |
| SurrealDB corpus sweep, 1897 files | ~130 s | 4.5 s |

Every document operation is now linear in file size; the cost per line no longer
grows. Details below.

The editor-facing operations were quadratic in document size. One function was
the cause: `offset_to_position` scanned the document from byte 0 to convert a
single byte offset, and it is called once per emitted semantic token and about
ten times per extracted query fact. `LineIndex` records each line start once and
finds the line by binary search, with a fast path where the UTF-16 column equals
the byte column.

Measured on a 3200-line (166 KB) file, release profile, and on a 200-document
workspace. The cost per line is now flat across 200, 800 and 3200 lines, so the
quadratic term is gone rather than reduced.

| Operation | Before | After |
|-----------|--------|-------|
| Semantic tokens, whole document | 2510 ms | 13.1 ms |
| Semantic tokens, 40-line viewport | 2513 ms | 0.65 ms |
| `analyze_document` | 6309 ms | 69.7 ms |
| Hover and go-to cursor lookup | 2.44 ms | under 1 µs |
| Table completion, 800 tables | 21.5 ms | 0.23 ms |
| SurrealDB corpus sweep, 1897 files | ~130 s | 4.7 s |

Also:

- The **"did you mean" sweep** for an unknown table or field now skips candidates
  that provably cannot clear the similarity threshold, and reads an index of the
  explicitly-defined tables rather than every table the server has inferred from
  usage. Which names are suggested is unchanged — the bound is derived from the
  metric and tested against it directly.
- **Comment lookup no longer scans the whole document.** Reading the comment above
  a `DEFINE` split the entire file into lines, once per definition, whenever the
  statement had no `COMMENT` clause — so a large schema file scanned itself once
  per definition.
- **The extraction walk reuses one tree cursor** instead of allocating a fresh one
  at every node it visits.
- A **viewport request for semantic tokens** now walks only the nodes covering
  the requested range. It used to walk the whole tree and filter afterwards, so
  asking for 40 lines cost the same as asking for the whole file.
- **Table completion items ship without documentation** and get it from
  `completionItem/resolve`, so opening the dropdown no longer renders hover
  markdown for every table in the schema. `completionProvider.resolveProvider`
  is now `true`.
- **`fields_for_table` and the unknown-table check read indexes** instead of
  filtering the whole field map and flattening every query fact in the
  workspace.
- The cursor helpers (`token_at`, `word_range`, `token_prefix`) and the two
  backward walks in the completion-context table **no longer allocate a vector
  of the whole document** to read the few characters around one cursor.
- **The merged-model rebuild allocates less.** `MergedSemanticModel::build` runs
  on every keystroke and was within 3% of its 2 ms budget at 200 documents.
  Three allocation patterns were removed from it:

  | Model rebuild, 200 documents | Before | After |
  |------------------------------|--------|-------|
  | Distinct definitions per document | 1.96 ms | 1.49 ms |
  | Overlapping definitions across documents | 0.37 ms | 0.28 ms |

  `MergedSemanticModel::fields` is now `HashMap<String, HashMap<String, FieldDef>>`
  rather than a flat map keyed by a `(table, field)` tuple. A tuple key cannot be
  borrowed from a pair of `&str`, so *every* read of the old map built two
  `String`s and dropped them again — `fields_for_table` paid that per field, on a
  path completion runs once per table. The outer map also subsumes the separate
  `fields_by_table` index, which is removed: the inner map's keys are a table's
  field names.

  `absorb_analysis` also cloned every table and field before the merge decided
  whether the candidate won, so a losing candidate was cloned and dropped. It now
  passes them by reference, which is what the surrounding merge functions already
  did. The second row above measures exactly this case: one schema document plus
  199 that only query it, so every inferred definition loses to the explicit one.

  Counting how often each table is targeted no longer clones the name on every
  sighting, only on the first.

### Added

- **Graph traversals, columns and query results resolve.** A traversal, a
  column after a comma, the column under the pointer and the value a query
  produced all used to resolve to nothing.
  - Edges are read from `DEFINE TABLE … TYPE RELATION IN a OUT b` and from
    every `RELATE a->edge->b` in the workspace, so `->knows->person` from
    `person` is `array<record<person>>`, and `FROM person->likes->product`
    no longer reports the edge as an `unknown-table`.
  - Column completion works after a comma and in a projection not yet
    written (`SELECT  FROM person`), and offers `id` on every table and
    `in`/`out` on an edge. Hovering a column describes it.
  - A `SELECT` is typed from its projection and the schema, so a bound
    query carries a shape instead of `unknown`; `ONLY` yields the row
    rather than a list of one. A member is read off an object, off a record
    through its table's schema, and off a list element-wise, and
    `FOR $person IN $people` binds `$person` to an element of `$people`.
  - Hover, go-to-definition and the completion prefix resolve the first
    character of a word, and each name inside a `->`/`<-` traversal.

- **`analysis.diagnosticDebounceMs`** (default `200`) waits for typing to settle
  before analysing an edited buffer. Every keystroke used to trigger a full
  reparse, a workspace-model rebuild and a diagnostic publish; at ten characters
  a second that is ten of each, and only the last describes what is on screen.
  `0` disables the wait. `didOpen` is never delayed.

  Parsing and extraction now also run off the thread that serves requests, so a
  hover or completion arriving mid-keystroke is not queued behind a reparse, and
  a result the client has already superseded is dropped rather than published.

- **`analysis.schemalessDiagnostics`** decides which diagnostics apply to
  a table declared `SCHEMALESS`. Three values:
  - `quiet` (**default**) — report none of `unknown-field`, `field-type`,
    `unknown-type`, `permission-denied`, `permission-unknown` on such a
    table.
  - `errors` — report only the two the engine itself raises. It coerces
    `DEFAULT`/`VALUE`/`COMPUTED` to the declared type regardless of schema
    mode (`field-type`), and it refuses to parse an unknown type name at
    all (`unknown-type`). The advisory three stay quiet.
  - `strict` — no exemption; a `SCHEMALESS` table is checked exactly as a
    `SCHEMAFULL` one.

  An unrecognized value repairs to `quiet` with a `window/logMessage`
  warning, as `metadata.mode` already does.

- **`analysis.maxSyntaxDiagnostics`** overrides the per-document cap on
  `parse` / `unknown-type` diagnostics. `0` reports every one. Changing it
  re-analyzes the open documents, so a raised cap takes effect without
  touching each buffer.

  Keyed on the **keyword**, not on the engine's effective schema mode. A
  bare `DEFINE TABLE t` is schemaless to SurrealDB but declares nothing,
  so it keeps exactly the diagnostics it had before this setting existed.
  Writing `SCHEMALESS` is the signal; omitting the clause is not.

### Changed

- **A nested `SET` target is read whole.** `field_assignment_target` in
  `src/semantic/analyzer.rs` now accepts either grammar shape for the
  assigned-to side of a `FieldAssignment` — an `Ident` (pinned grammar
  revision) or an `Idiom` (once `FieldAssignment` takes one).

  No behavior change at the pinned revision, where `CREATE person SET
  name.first = 'John'` still reports ``Invalid SurrealQL syntax near
  `.first`.`` — the grammar's `FieldAssignment` takes a single `Ident`,
  so the `.first` lands in an `ERROR` node. The fix for that is one token
  in `surrealql-tree-sitter`'s `grammar.js` (`$.Ident` → `$.Idiom`) and
  the pin bump that follows; this change is what lets the pin move
  without a matching code change. Recorded in `docs/grammar-gaps.md`.

- **`SCHEMALESS` tables are quiet by default.** Before this release the
  only schema-mode rule was that `unknown-field` fired solely on
  `SCHEMAFULL` tables; `field-type`, `unknown-type` and the two permission
  codes ignored schema mode entirely. Under the new `quiet` default all
  five stand down on a declared `SCHEMALESS` table. *(Behavior change. Set
  `analysis.schemalessDiagnostics` to `errors` to keep the two faults the
  engine raises, or to `strict` for the pre-0.6.0 behavior.)*
- **The syntax-diagnostic cap is 2000, was 100.** The cap counts
  diagnostics per document, not lines — nothing limits document length.
  100 was low enough that a large schema file mid-edit hit it and read as
  the server having given up. *(Behavior change: a document with more than
  100 parse errors now publishes up to 2000. Set
  `analysis.maxSyntaxDiagnostics` to `100` for the old value.)*
- **`analysis.enablePermissionAnalysis` is honored.** It was parsed,
  defaulted, alias-mapped and asserted in tests, but no code ever read it
  — setting it to `false` did nothing. It now suppresses
  `permission-denied` and `permission-unknown` on every table.
  *(Behavior change for anyone who set it `false` and worked around its
  having no effect.)* Recorded as a defect in `docs/pain-points.md`.

### Compatibility

- LSP wire: no new or renamed diagnostic codes. `unknown-type`
  diagnostics gain an additive `data.table` key naming the `DEFINE FIELD`
  target they belong to; `data.type` and `data.suggestion` are unchanged,
  so the existing quick fix is unaffected.
- `>` joins the completion trigger characters, so `->` opens the list as
  `<-` already did. Graph completion items carry an explicit `textEdit`
  range and `filterText`.
- `analysis.schemalessDiagnostics` and `analysis.maxSyntaxDiagnostics`
  accept both `camelCase` and `snake_case`, like every other setting.
- Rust API: `collect_syntax_diagnostics_at` takes a trailing `limit`
  argument, and `analyze_document_with_limit` is new.
  `analyze_document` and `collect_syntax_diagnostics` are unchanged and
  use the default cap.
- Rust API, breaking: `MergedSemanticModel::fields` changes from
  `HashMap<(String, String), FieldDef>` to
  `HashMap<String, HashMap<String, FieldDef>>`, and
  `MergedSemanticModel::fields_by_table` is removed — the outer map replaces
  it. Read a single field with `model.fields.get(table)?.get(name)` and a
  table's fields with `model.fields_for_table(table)`, which is unchanged.
  `insert_field` and `insert_table` keep their owned parameters, so callers
  that build a model by hand are unaffected. No LSP wire behaviour changes.

## 0.5.2 — 2026-08-05

### Added

- **`unknown-type`** (error). A type position holding a word SurrealQL's
  kind grammar does not have, such as `LET $x: xxx = 2`, reported nothing;
  the engine refuses to parse it. It is reported from the syntax pass, so
  `analysis.enableTypeChecking` does not turn it off. An unknown name also
  no longer silences later checks: `LET $x: strng = 1` typed `$x` as
  `strng`, which hid every later fault on `$x`.
- **Collection elements are checked against the declared type.**
  `LET $ages: set<int> = { "20", "30" }` and `array<int> = ["20", 30]` were
  silent. Each element is now judged, uniformly for `array` and `set` and by
  position and length for a tuple, in `LET`, call arguments and declared
  return types.
- **`field-type`** (error). A `DEFINE FIELD … TYPE T` whose `DEFAULT`,
  `VALUE` or `COMPUTED` cannot satisfy `T`, which the engine fails with
  ``Couldn't coerce value for field …``. `ASSERT` is not compared: it is a
  predicate over `$value`, not a value coerced to `T`.

### Compatibility

- LSP wire: two new diagnostic codes, `unknown-type` and `field-type`, both
  errors, and none renamed.

## 0.5.1 — 2026-08-03

0.5.1 has no section of its own: its changes were written into the 0.5.0
section below as they landed. They are *Builtin return types come from the
engine* (with *The registry is unverified, so it is verified here*),
*Undeclared function return types are inferred*, *Arithmetic operands are
checked*, *Method calls resolve against the engine's own receiver tables*,
*Completion offers every builtin, not just the curated 79*, *Three wrong
answers this replaced* and *Methods reach the rest of the LSP*, and their
entries under *Testing* and *Known gaps*.

## 0.5.0 — 2026-07-30

Engine-parity release. Two things the server claimed to do but did not:
completion ignored where the cursor was, and the builtin functions were
not type-checked at all. Both are now derived from the SurrealDB source
rather than from a hand-maintained table, and validated against
SurrealDB's own test corpus.

The last tag is `v0.3.0`, so 0.4.0 below never shipped on its own and
both sections land together. They are kept apart because 0.4.0 is a
self-contained story — declared types becoming real — that this release
builds directly on. The minor bump rather than a patch is required by the
breaking changes listed below.

The catalogue moves from 79 hand-written functions covering 2 of the 20
advertised namespaces to **434 generated from the engine**, with argument
types read from the implementations and return types read from the function
registry. `cargo xtask generate-builtins` rebuilds it; a test fails when
the committed file is stale, and that test finally runs in continuous
integration.

The same doctrine as 0.4.0 applies, and mattered more here than
anywhere: a diagnostic that fires on working code costs far more than one
that never fires. Every new check was swept across all 1,897 files of
`language-tests/` before shipping. That sweep found five distinct
false-positive sources — four of them in code this release did not
otherwise touch — and the release ships with **zero false positives** and
51 diagnostics that match an error SurrealDB itself declares, in its own
words.

### Completion now respects the cursor

- `INFO FOR ` returned about 375 items, of which nine were legal: every
  keyword, every builtin and user function, and every table. It now
  returns exactly the nine targets the engine accepts. The cause was a
  single unguarded fallthrough in the completion handler, reached
  whenever the three positive gates above it missed — which was every
  statement form outside a nine-keyword allowlist.
- New `core::statement_shape`: a flat table of literal keyword prefixes
  covering the heads of `INFO FOR`, `USE`, `DEFINE`, `REMOVE`, `ALTER`,
  `REBUILD`, `SHOW CHANGES`, `ACCESS`, and the `ON`/`TYPE`/`PERMISSIONS`
  slots inside them, every entry transcribed from the parser that defines
  it.
- **No clause spine, deliberately.** Classifying a position inside
  `SELECT` needs to tell a clause keyword from a field of the same name,
  and SurrealQL accepts `SELECT order FROM t`. Guessing there hides
  fields, variables and functions in `WHERE … AND `, the busiest position
  in the language. Unrecognised positions keep the list they returned
  before, so the set of changed positions equals the set of table rows.
- `DEFINE PARAM` names and `DEFINE ANALYZER` names are offered. Both were
  already in the model — hover and go-to-definition resolved them — but
  nothing ever put them in the dropdown.

### Builtin functions are type-checked

- `string::len(42)` reports `argument-type`; `string::len('a', 'b')`
  reports `argument-count`. Neither reported anything before: the checker
  read `model.functions`, which holds only `DEFINE FUNCTION fn::…`, and
  returned early for every other name.
- Argument counts use the engine's own wording (`1 argument`,
  `2 to 3 arguments`, `zero or more arguments`).
- **An empty argument list is never reported.** `ArgumentList` is
  `seq('(', optional(…), ')')`, so `string::len()` parses clean, and every
  editor that closes brackets produces exactly that on the `(` keystroke.
- Method syntax is checked too — `{ a: 9 }.extend('9')` was previously
  invisible. The receiver counts as argument one, matching how the engine
  numbers the error.
- A signature the generator could not read is checked for nothing.
  `signature_known` keeps "unknown" distinct from "takes no arguments";
  without it every call to such a function would have been reported as
  expecting zero.

### Builtin return types come from the engine

A call to a namespaced builtin had no type. `rand::uuid::v4()` inferred
`unknown`, and the checker is required to stay silent on `unknown`, so
everything downstream of such a call went unchecked. Return types existed
for **79 of 434** functions, all of them hand-written, all of them in
`string::` and `type::`.

The engine turned out to declare them after all. Not in `fnc/`, where
every implementation is `-> Result<Value>` and carries no SurrealQL type,
but in the function registry at `exec/function/builtin/`, one line each:

```rust
define_pure_function!(RandUuidV4, "rand::uuid::v4", () -> Uuid, crate::fnc::rand::uuid::v4);
```

`cargo xtask generate-builtins` reads that registry, and
`GeneratedFunction` gained a `returns` field. **286 of the 425 callable
functions now carry a return type**, against about 124 before.

- `LET $x = rand::uuid::v4();` types `$x` as `uuid`. Using it as a number
  reports `argument-type`, `let-type` or `return-type` as the position
  demands, and none of those fired before.
- `time::now()` is a `datetime`, which reaches the arithmetic check for
  the first time. `$t + 1h` stays silent and `$t + 1` does not, because
  the engine has a `(Datetime, Duration)` arm for `+` and no
  `(Datetime, Int)` one.
- **One resolver answers both call forms.** `math::abs(-1)` and
  `(-1).abs()` gave different types before this release: the call path
  read the curated table and the method path read three hand-written
  tables covering `math::` and the `duration::`/`time::` accessors. The
  engine declares all of them, so those tables are gone —
  `semantic::method::return_type` is now one line.
- A signature carries its return type: `math::clamp(arg: number, min:
  number, max: number) -> number` in hover, signature help, completion
  detail and inlay hints. A function whose arity could not be read still
  states the type as a fact, which is how `rand::int` reports `int`.
- Where the curated table is more specific it still wins. The registry's
  macros take the return kind as a bare identifier, so no kind carrying a
  payload fits through them and `string::split` declares `Any` there
  against `array<string>` in the curated table.
- **139 return types are `any`, and that is the right answer for most of
  them.** `array::first` returns whatever the array holds. A hand-written
  overlay fills in the ~25 that are certain and payload-shaped anyway
  (`object::keys` is `array<string>`, the `vector::` arithmetic is
  `array<number>`, the `type::` constructors return what they name).
- `type::table(…)` was curated as `-> string`. It returns a table value,
  and the old entry could report a wrong argument type.

#### The registry is unverified, so it is verified here

SurrealDB never reads its own return types: `ScalarFunction::signature`
carries `#[allow(unused)]` and no engine test asserts on it. A wrong kind
there compiles, ships, and would make this server report against working
SurrealQL.

So `cargo run -p xtask --features probe -- verify-returns` boots an
in-memory datastore, calls every function with arguments built from the
parameter types the catalogue already holds, and asks `type::of` what came
back. It probes twice with different argument types, because a function
whose answer changes with its input has no single return type and must be
recorded as `any`.

It found one wrong declaration on its first run. `crypto::joaat` is
declared `-> String`, but `fnc/crypto.rs:12` hashes to a `u32` and returns
an `int`. The corpus sweep did **not** catch this — the corpus never
composes `crypto::joaat` into a numeric position — so nothing but running
the function would have. It is corrected in `CORRECTIONS`, an override
table that matches on the declared value as well as the name, so a fix
upstream retires the entry loudly instead of leaving it to rot.

302 functions were probed and 77 gave no usable answer, either because
they need a context the probe cannot build or because they answer `NONE`
for synthesised input.

### Declared function return types are checked

`DEFINE FUNCTION … -> T` declared a return type that nothing verified, so
this reported nothing:

```surql
DEFINE FUNCTION fn::beau::number($input: int) -> int {
    RETURN "";
};
```

It now reports ``fn::beau::number` returns `int`, but this value is
`string`.`` under the `""`, with the new `return-type` code. The engine
coerces a function's result to its declared type and fails with
`Couldn't coerce return value from function …`
(`expr/function.rs:330`), using the same coercion relation the argument
checks already model — so this needed no new type machinery.

- A body ending in a bare expression returns it, so
  `DEFINE FUNCTION fn::x() -> int { '' }` is reported too.
- **`RETURN`s inside `IF` branches and `FOR` bodies are checked**, at any
  nesting depth. A `RETURN` there returns from the enclosing function, not
  from the branch — SurrealDB's own `fn::fib($n: int) -> int` is written
  that way, and its recursion would not terminate otherwise.
- The walk descends only through constructs that propagate a return, as an
  allowlist rather than a blocklist: the two directions do not cost the
  same. Descending somewhere it should not reports against a value the
  function never returns, while failing to descend merely misses one. So a
  `RETURN` inside a closure, inside a nested `DEFINE FUNCTION`, or inside a
  block bound as a value (`LET $y = { RETURN 5 }`, which returns from that
  block) is not the function's return and is left alone.
- A body the parser could not read is not checked; a syntax diagnostic
  already covers it.

### Undeclared function return types are inferred

The other half of the same problem. `DEFINE FUNCTION` without `-> T` made
every call site `unknown`, which switched off every downstream check and left
hover with nothing to say — and most functions carry no annotation. Of the 29
definitions in `tests/fixtures/adversarial.surql`, 25 declare no return type.

```surql
DEFINE FUNCTION fn::custom::slug($input: string) {
    RETURN string::slug($input);
};

LET $slug = fn::custom::slug("some random string");
```

`$slug` now hovers as `string`, completes with `string` as its detail, and is
checked wherever it flows. The return type is read from the body — every
`RETURN` plus the block's trailing expression — and it reaches the argument
check exactly as a declared type does.

- **Across files, and along chains.** The pass runs in
  `MergedSemanticModel::build`, the only place holding every document's tree
  *and* every symbol, and a `fn::` definition routinely lives in another file.
  A body returning another unannotated function's result resolves on the next
  round, up to eight deep.
- **It cannot recurse.** A round reads what earlier rounds wrote out of a map;
  it never descends into a callee. An unannotated `fn::fib`, or a mutually
  recursive pair, simply never resolves and stays silent — no visited set, no
  depth guard, no stack risk. A whole round is computed before it is written,
  so the answer does not depend on `HashMap` order.
- **A declared type always wins**, and an inferred one is never checked
  against the body it came from: `check_one_function_body` reads the
  annotation from the tree, not from `FunctionDef`.
- **One unresolvable return path makes the whole answer unknown.** An inferred
  type feeds a diagnostic, so a type *narrower* than the truth would report
  against a value the function really returns.
  `{ IF $n > 0 { RETURN 'yes'; }; }` yields NONE when the branch does not
  fire, so it infers nothing rather than `string`.
- **Return paths that disagree infer a union.** A union on the value side of
  the assignability relation can never come back incompatible, so it informs
  hover and stays silent in the checker.
- **A body sees only its own parameters**, which is a correctness requirement
  and not an optimisation. Given `LET $g = 'hi';` then
  `DEFINE FUNCTION fn::f() { RETURN $g; }`, `$g` is unset inside the body and
  the engine yields NONE — so resolving bindings over the whole document would
  infer a type the function cannot produce.
- Hover writes `Return type inferred from the body.` beside the signature. The
  `->` alone cannot distinguish an inference from an annotation.
- No new diagnostic code and no new configuration key. The new reports go out
  under the existing `argument-type`, `let-type` and `return-type` codes —
  which makes the blast radius *wider* than a new code would be, not narrower.
  Swept across all 1,897 files of `language-tests/` with **zero** new
  diagnostics.
- `tests/conformance.rs` now sweeps `let-type` too. It was outside the filter,
  so this feature's likeliest false positive would have been invisible to the
  one test that reads real SurrealQL at scale. Widening it surfaced two true
  positives, both matching an `error =` those corpus files declare themselves.

### Arithmetic operands are checked

`RETURN "" + "222" + 3;` fails in SurrealDB with `Cannot perform addition
with 'string' and 'int'`, and the server said nothing: `infer_expr_type`
had no `BinaryExpression` arm, so every operator expression was `unknown`
and every check downstream of it stayed silent.

```surql
RETURN "" + "222" + 3;            -- reported
RETURN "" + "222" + <string>3;    -- silent, gives "2223"
RETURN <int>"0" + <int>"222" + 3; -- silent, gives 225
```

The operand rules are transcribed from the engine's own `TryAdd` /
`TrySub` / `TryMul` / `TryDiv` / `TryPow` impls for `Value` into the new
`semantic::operate`, with the file and lines cited on each table. They had
to be read rather than reasoned about, because they are irregular per
operator: `+` concatenates two strings but rejects a string and an int,
`*` scales a duration in one direction only (`1s * 2` works, `2 * 1s`
does not), `array + set` yields an array while `set + array` yields a
set, and `/` never fails at all.

**The documentation cannot answer this.** It never states a rule for
`string + int`, and never states one for numeric promotion in arithmetic —
its operators page shows same-type examples only. It also puts `??`/`?:`
*above* `**` in precedence, which the engine's own
`language/expression/operators/precedence.surql` disproves.

- **The tree is re-grouped before it is checked.** The pinned grammar puts
  every binary operator on one left-associative precedence level, so it
  parses `1 + 1 * 3` as `(1 + 1) * 3` while SurrealDB answers `4`. Reading
  the tree as parsed would name operand pairs the engine never formed, so
  the chain is flattened back to its written sequence and re-grouped with
  the engine's binding powers. `RETURN "" + 1 * 2;` reports `string` and
  `int`, not `int` and `int`.
- **Three operators are excluded, each for a different reason.** `/` and
  `÷` because the engine wraps their failures as
  `unwrap_or(f64::NAN.into())`, so `[1,2,3] / 1` evaluates to `NaN`;
  `+=`/`-=` because they take the looser `increment` path; and every
  comparison, containment and logical operator because none of them can
  fail — `1 < "a"` has a defined answer.
- **The right side of a short circuit is never reported.** `?:`, `??`,
  `&&` and `||` may leave it unevaluated, and `precedence.surql` relies on
  it: `2 + 1 ?: true + 1` is `3`, so the `true + 1` that would fail never
  runs.
- **`value_kind` is the gate**, and it is the only way this can produce a
  false positive. It answers "not provably one concrete kind" for
  `unknown`, `any`, `value`, an `option<T>`, a union, and any type name it
  has not been taught, and a single such operand silences the pair. An
  `option<int>` is deliberately *not* treated as a number: it may hold
  NONE.
- **A concrete kind that appears in no arm is reported**, which is what
  makes `true + 1` and `person:tobie + 1` errors rather than shrugs.
- The message follows the engine's wording, with the operand's type where
  the engine prints a value. Note `**` has its own sentence there:
  `Cannot raise the value …`.
- No new configuration key. One new wire-visible code, `operator-type`.
- **An arithmetic expression now has a type**, so this closes the first
  gap the return-type-inference change above recorded: a body of
  `RETURN $a + $b` is inferrable, and `LET $n: string = 1 + 2` is caught.
  Two existing tests asserted that `1 + 2` stays untyped; both were pinning
  a miss rather than a policy, and both now assert the opposite.
- Swept across all 1,897 files of `language-tests/`. It found **two** false
  positives, both now fixed and both regression-tested: the short circuit
  above, and a fragment left beside `ERROR` nodes by mock syntax
  (`|test:1..4|`) that the grammar cannot parse, where
  `test:..=-9223372036854775806` looks like a record id minus an int.
  `tests/conformance.rs` also sweeps `operator-type` now, and four corpus
  files gained expected entries — every one of them declaring the matching
  `Cannot perform …` in its own front matter.

### Method calls resolve against the engine's own receiver tables

SurrealQL lets most builtins be called as a method, and the mapping is **not**
`<receiver type>::<method>`. The server guessed that convention, which is right
for the eight receivers whose namespace happens to be their type name and wrong
for everything else. Of the 236 distinct method names SurrealDB's own
`method_syntax.surql` exercises, it resolved **124**.

```surql
RETURN (5).round();          -- math::round
RETURN 123.to_float();       -- type::float
RETURN "abc".is_alphanum();  -- string::is_alphanum
RETURN $point.area();        -- geo::area
```

`cargo xtask generate-builtins` now also reads `fnc::idiom` — one engine function
holding a `match` on the receiver's `Value` variant, **11 typed tables plus a
catch-all, 820 arms**. The receiver grouping sits outside the `dispatch!` macro,
so `syn` reads the twelve keys as typed patterns and the scrape depends on no
indentation. Each table is emitted in full rather than layered over the shared
block, because layering would be wrong — see below.

- **Three receivers use a foreign namespace**: `Number` (which covers int, float
  and decimal) dispatches into `math::`, `Geometry` into `geo::`, `Datetime` into
  `time::`.
- **52 method names flatten a path**, so `is_alphanum` is `string::is::alphanum`
  and `sort_asc` is `array::sort::asc`. Another 42 in the shared block do the
  same, such as `to_string_lossy` for `type::string_lossy`.
- **`String` shadows four shared arms and drops one.** `.repeat()` is
  `string::repeat`, not `array::repeat`, and `.is_datetime()` /`.is_uuid()` /
  `.is_record()` come from `string::is::…` with a *different arity* —
  `string::is::datetime` takes an optional format argument. `.is_set()` is absent
  from `String` and is a hard error there. This is why the tables are emitted
  whole.
- **The catch-all table is emitted too.** It serves `bool`, `uuid`, `regex`,
  `range`, `none` and `null` with 48 methods, and without it `true.to_string()`
  would report a false error.
- **A method past link one still resolves nothing**, except an optional chain.
  `$v.?.trim()` reads the same value as `$v.trim()`, and that shape appears six
  times across the two test fixtures; `$a.b.trim()` needs field resolution the
  server does not have.
- **An unknown method is now reported**, under the new `unknown-method` code.
  `"abc".nonsense()` was silent, because a miss in the old name guess was
  indistinguishable from a remapped name.
- **An object is exempt from that report.** When method dispatch fails on an
  object the engine retries the name as a *closure-valued field*
  (`val/value/get.rs`), so `{ a: |$x| $x }.a(1)` is legal and the field can be
  called anything. Three corpus files rely on it.
- **A GeoJSON object literal reaches the geometry table too.**
  `{ type: "Point", coordinates: […] }` is a `Value::Geometry` to the engine but
  an object to the lattice. `Object` and `Geometry` share no method name outside
  the shared block, so both tables are tried rather than one guessed — the same
  resolution `xtask/src/kinds.rs` already records for geometry *parameters*.
- **`value::chain` is method-only.** It is in the parser's `PATHS` but has no
  callable dispatch arm, so `value::chain(x, f)` parses and then fails while
  `x.chain(f)` works. The method path deliberately does not check `not_callable`.
- **A method call now has a type**, folded link by link, so
  `"019535d9-…".to_uuid().is_uuid()` is `bool`. Return types stay **partial**:
  the catalogue holds none, because every builtin returns `Value` in Rust. Three
  sources fill the gap — the 79 curated signatures, the `type::is_*` predicates,
  and an explicit list of the `type::` conversions plus the `math::` and
  `duration::`/`time::` accessors. Everything else stays `unknown`.
- Swept across all 1,897 files of `language-tests/`. It found **one** false
  positive — the closure-field fallback above — now fixed and regression-tested.
  `tests/conformance.rs` also sweeps `unknown-method`, and
  `language/functions/method_syntax.surql` is committed as a fixture: 198 calls
  the engine itself declares error-free.

### Completion offers every builtin, not just the curated 79

Reported from the Surrealist query editor: typing `rand::` completed the
namespace and then nothing inside it, and the same for every other namespace.

The cause was that completion iterated `BUILTIN_FUNCTIONS`, the **curated**
table, which carries prose and a docs link for 79 entries and covers exactly two
namespaces — `string::` and `type::`. The 434-entry generated catalogue, added in
this release for type checking, was never wired into the dropdown. So **355 of
the 434 functions the parser accepts were invisible**: all 62 of `array::`, 42 of
`math::`, 37 of `time::`, 24 each of `set::`, `string::` and `duration::`, and
all 12 of `rand::` including `rand::uuid::v4`.

- Completion now reads both tables, and a curated entry wins so it keeps its
  summary and docs link. `rand::` offers 15 items, `rand::uuid::` narrows to
  three, `math::` offers 66.
- **Constants are offered too.** `math::PI` and the other 26 take no arguments,
  so they are not function entries at all and nothing had ever suggested them.
  They are matched case-insensitively, since a constant is spelled in upper case
  while the prefix is lowered.
- A name the parser accepts but nothing implements — the nine such names,
  `object::matches` among them — is marked deprecated rather than offered
  silently, so the dropdown cannot hand out a query that parses and then fails.

### Three wrong answers this replaced

- **`$s.` returned an empty completion popup.** `$` is not a table-qualifier
  character, so the scan stopped just after it and `$s.` yielded the *table* name
  `s`; no fields were found on a table called `s`, and the handler answered with
  an empty list rather than falling through. This was the sharpest completion
  defect in the server.
- **`.at()` and `.split()` hovered as the `AT` and `SPLIT` keywords.** `token_at`
  treats `.` as a boundary, so hover saw the bare word and fell through to the
  keyword table. Method hover now runs first and resolves through the receiver.
- **Namespace completion offered `not::` and `sleep::`**, which are bare
  functions and not namespaces, and hid eight real ones: `api::`, `bytes::`,
  `eval::`, `file::`, `schema::`, `sequence::`, `set::` and `value::`. `set::`
  was the costly one — 24 functions the method checker already resolved but
  completion never suggested. The correct list had been generated as
  `GENERATED_NAMESPACES` all along, with a test in
  `tests/generated_catalogue.rs` describing the defect; no code ever read it.

### Methods reach the rest of the LSP

- **Completion after a `.`** offers that receiver's methods, with the resolved
  function and its parameters as the detail, and marks the twelve `file::`
  methods experimental. When the receiver's type is unknown — still common, since
  a field access types as `unknown` — every method is offered instead, ranked
  below the type-matched ones. An empty list there would read as a broken
  feature. Field names the position already offered are kept: a `.` admits both.
- **Hover** names the function a method resolves to, its return type where one is
  known, and its experimental target.
- **Signature help** works inside a method's argument list and drops parameter
  zero, since the receiver fills it. It resolves the receiver from the text
  rather than from the tree, because on the `(` keystroke there is no
  `IdiomFunction` node yet — with an empty argument list the grammar reads
  `.slice` as a field access and leaves the `(` as an ERROR sibling.

### What the structured parameters unlocked

- Hover answers for all 20 namespaces. `math::abs` used to answer nothing.
- Signature help covers all 434 functions, with parameters read from the
  catalogue instead of recovered by splitting a prose string on `,` —
  which covered 79 functions and broke on `array<string, 5>`.
- Inlay hints name builtin arguments. Suppressed for single-parameter
  calls, where `arg:` says nothing the reader cannot see.
- New `renamed-function` **warning** plus a rename quick fix, from the
  engine's own 62-pair table. `type::thing` → `type::record` is one.
- New `not-callable` **warning** for the nine names the parser accepts
  that no implementation backs in call form.

### Fixed

- **`DEFINE ACCESS` was never indexed.** The grammar wraps it in an
  `AccessDefinition` node, so the "second keyword child" lookup returned
  `None` and the extraction arm was unreachable — despite the arm, the
  type and the merge path all existing. `DEFINE SCOPE` was dead the same
  way.
- **`MIDDLEWARE fn::x()` was reported as a wrong argument count.** It
  registers a function; the API runtime supplies `(request, next)`. 33
  occurrences in SurrealDB's own corpus.
- **A parameter typed `any` was treated as required.** SurrealDB
  substitutes `NONE` for a missing argument when the declared type admits
  it, so `fn::any_arg()` is legal where `fn::one_arg()` is not.
- **An unparseable argument was counted as an argument.** The pinned
  grammar cannot read a closure (`|| 'x'`) or a signed decimal suffix
  (`-1.5dec`), both valid SurrealQL, so an `ERROR` node inflated the
  count. A call whose arguments contain a parse error is no longer
  checked.
- `TypeExpr::parse` had no `set<>` case, and read the length of
  `array<string, 5>` as part of the element type. Both silently disabled
  the check for those types.
- `docs/pain-points.md` listed three gaps that commit 345cc7a had already
  closed; corrected.

### Breaking

- `ColumnSlot::Loose` is removed. The completion handler never matched on
  it, so `WHERE`, `AND`, `OR` and `BY` already behaved as `None` and
  their behaviour is unchanged.
- `DocumentAnalysis` and `MergedSemanticModel` each gained an `analyzers`
  field. Both are constructed with struct-literal syntax, so downstream
  code that builds one needs the new field.
- `assign.rs` now reports a scalar flowing **into** a collection as
  unknown rather than incompatible. An aggregate hands a function the
  whole group where the source names one field, so `math::sum(price)`
  inside `AS SELECT … GROUP BY …` is valid; reporting it flagged
  SurrealDB's own view tests. The reverse direction is unchanged.
- Three new diagnostic codes: `renamed-function`, `not-callable` and
  `return-type`. Codes are wire-visible; clients matching on the existing
  set are unaffected.

### Testing

- `tests/conformance.rs` sweeps the whole SurrealDB corpus and asserts the
  exact set of diagnostics in both directions, so a new false positive and
  a check that silently stops working both fail. Ignored by default at
  about two minutes: `cargo test --test conformance -- --ignored`.
- `tests/fixtures/builtin_calls_valid.surql` holds 151 calls across 20
  namespaces, lifted verbatim from corpus files that expect no error, and
  runs everywhere — including where there is no SurrealDB checkout. The
  last 14 are composed rather than lifted: one function's return type
  feeding another's argument is the surface the return types opened, and
  the corpus sweep that would otherwise cover it is ignored by default.
- `tests/generated_catalogue.rs` pins the catalogue's freshness against
  the generator, and the invariants the argument checks depend on. Among
  them: the curated and generated return types may not contradict each
  other, and the curated table may only be *wider*.
- **Continuous integration now checks the catalogue.** The freshness test
  skipped for the whole life of the generator, because the runner had no
  SurrealDB checkout, so the catalogue could have drifted from the engine
  with nothing failing. The `rust` job pins one the way it already pins the
  grammar, and runs `cargo test -p xtask` — those tests never ran in CI
  either, since `cargo test` acts on the root package alone.
- The suite is 456 tests in the crate and 43 for the generator, plus one
  ignored corpus sweep. That includes the first end-to-end completion
  tests: the handler previously had none.

### Known gaps

- The pinned tree-sitter grammar cannot parse `DEFINE SEQUENCE` at all,
  and has no `INFO FOR USER` or `INFO FOR INDEX` branch. Completion
  follows the engine, so six offered keywords (`GRAPHQL_ALIAS`,
  `GRAPHQL_DEPRECATED`, `SYSTEM`, `DISKANN`, `RETRY`, `MAXDEPTH`) draw a
  syntax error from the grammar if selected. Declared in
  `OFFERS_THE_GRAMMAR_CANNOT_PARSE`, with tests keeping the list honest.
- Ten callable functions have no readable signature, so their *arguments* are
  checked for nothing: the seven `api::` middleware functions, whose leading
  arguments the runtime supplies, and `rand::float`/`int`/`time`, whose
  zero-or-two arity this catalogue cannot express. Their return types are
  known — the registry declares those separately from the arity.
- A method past link one of a path resolves nothing, apart from an optional
  chain: in `$a.b.trim()` the receiver is `$a.b`, which needs field resolution.
- 139 of the 434 functions have no return type, so a call to one types as
  `unknown` and stays silent. The engine's registry declares `Kind::Any` for
  each: its macros take the kind as a bare identifier, so `array<string>` and
  `record` cannot be written there. For many of them `any` is also the true
  answer — `array::first` returns whatever the array holds — and the overlay
  fills in only the ones a reader can be sure of.
- The probe cannot reach every function. 77 of the 379 it tries give no usable
  answer: `http::`, `search::`, `session::`, `sequence::`, `schema::`, `file::`,
  `eval::`, `api::` and `sleep` are skipped outright, and others answer `NONE`
  for synthesised arguments. Those return types rest on the engine's
  declaration alone.
- Too few arguments on a method is never reported. The check bails on an empty
  argument list, because an editor that closes brackets writes `.at()` on the
  `(` keystroke and this server has no debounce.
- Nine names parse but have no implementation, `object::matches` and the seven
  `duration::set_*` among them. They are recorded but not flagged in method form.
- Return-type inference reaches a body only as far as expression typing does,
  so it declines more often than it succeeds. A body returning a `SELECT`,
  `CREATE`, `UPDATE` or `DELETE` result infers nothing, because no statement
  kind has a type yet; nor does a `BinaryExpression` (`RETURN $a + $b`) or
  field access (`RETURN $x.name`). Those three arms are where the remaining
  value is — every unannotated function in `adversarial.surql` returns a CRUD
  result and so infers nothing today.
- The arithmetic check cannot reach `%` or unary minus, because the pinned
  grammar parses neither (see [`docs/grammar-gaps.md`](docs/grammar-gaps.md)).
  The engine rejects `"8" % "3"` and `-[1,2,3]`, and a grammar bump would
  unlock both with no change to the tables.
- An arithmetic operand is judged only when its type is provably one
  concrete kind, so field access (`$x.count + 1`), a method call, and any
  statement result still type as `unknown` and stay silent.
- Return-type inference also declines a body containing `IF … THEN … END`.
  The return walk does not descend through that form, and a `RETURN` it cannot
  see would make the inferred type too narrow. The brace form of `IF` is
  handled.
- `MergedSemanticModel::build` takes no `ServerSettings`, so return-type
  inference runs even when `analysis.enableTypeChecking` is false. It only
  feeds hover and completion in that case, which is the intent, but the work
  is still done.

## 0.4.0 — not tagged; shipped in 0.5.0

Type-inference release. Parameter annotations were being discarded
wholesale — `FunctionParam.type_expr` was *always* `None` — so nothing
could type-check a call. This release makes declared types real and uses
them.

The checker's failure mode is **silence**: anything the inference engine
cannot pin down yields `Unknown`, and the assignability relation turns
any doubt into a verdict that reports nothing. A noisy checker gets
switched off and then protects nobody.

### Added

- **Argument type checking** on `fn::` calls (`argument-type`,
  `argument-count`), ranged at the offending argument rather than the
  whole statement. Object literals report per property, so one bad field
  in six names that field:
  ``Argument 2 of `fn::doc::add`: property `line` expects
  `record<orderLine>`, found `int`.``
- **`undefined-variable`** with a did-you-mean. SurrealDB substitutes
  `NONE` for an unset parameter rather than failing, so a typo silently
  changes what a query means and nothing at runtime tells you.
  `analysis.externalParams` declares names the caller binds at runtime
  (SDK `.bind(…)`, Surrealist's variables panel).
- **`let-type`** when a `LET $x: T = v` value cannot satisfy `T`.
- **A binding table** for `LET`, function/closure parameters and `FOR`
  loop variables, with block scoping and shadowing. `$variable` hover
  and completion, neither of which existed.
- **Structural types**: `TypeExpr` gained `Object`, `Tuple`, `Set` and
  `Literal`, read from the grammar's own nodes. Builtin return types are
  parsed from the signature table, with `type::record`/`type::thing`
  narrowed to the table their argument names.
- **Build provenance** in `serverInfo.version`
  (`0.4.0 (branch-sha, grammar rev)`). The bare crate version is
  identical on a branch and on the published release, so it could not
  identify which binary an editor was talking to.
- `analysis.enableTypeChecking` (default on) and
  `analysis.externalParams`.

### Fixed

Each of these was a silent no-op: a node-kind constant naming a node the
grammar never emits compiles fine and simply disables whatever matches
on it.

- Function **parameter types** were always `None` — `ParamDefinition`
  puts a named `Colon` between the name and the type, so positional
  adjacency never matched. Measured on the test fixture: **0/64 → 64/64**
  extracted.
- **Return types** looked for a `ReturnsClause` node that does not exist.
- **`TYPE 'a' | 'b'` and `TYPE [string, string]`** were dropped, because
  the type-payload lookup omitted `UnionType` and `LiteralType`.
- **`LET`/`FOR`/`IF`/`RETURN` bodies were never descended into**, so
  nested statements and bindings were invisible to analysis. Combined
  with 0.3.0's tight diagnostic ranges, those statements now get
  diagnostics for the first time.
- Bindings inside `DEFINE EVENT … THEN { }` were never registered — the
  block sits inside a `ThenClause`, not as a direct child.
- Expression-bodied closures (`|$x| $x != 'Done'`) bound no parameters.
- **`record<a | b>`** parsed as one table literally named `a | b`, which
  then registered a phantom table.
- **Inlay hints** looked up `model.functions` with the `fn::` prefix
  stripped from a map keyed *with* it, so they never fired.
- 17 dead node-kind constants removed. `node_kind.rs` now documents that
  every constant must exist in `node-types.json`.

### Compatibility

- LSP wire: capabilities unchanged (pinned by `tests/compat.rs`);
  `Diagnostic.source` and the syntax `parse` code unchanged. The four new
  codes are additions.
- New diagnostics are ERROR severity and on by default; the kill switch
  is `analysis.enableTypeChecking`.
- Config: both new keys accept camelCase and snake_case, like every
  existing key, and are registered in the unknown-key sweep.
- `serverInfo.version` now carries a build suffix after the semver. No
  test pinned it; clients parsing it strictly should read the leading
  version.
- **Still outstanding:** 0.3.0 promised the legacy message-text quick-fix
  fallback in `unknown_table_payload` would be removed in 0.4. It is
  still present — removing it changes behaviour for clients that strip
  `Diagnostic.data`, and no test covers that path, so it wants a
  deliberate decision rather than being folded into this release.

## 0.3.0 — 2026-07-27

Error-handling and diagnostics release. Everything the server used to
swallow silently — connection failures, malformed configuration,
workspace-scan truncation, host-callback failures — now reaches the
IDE, and syntax/semantic diagnostics carry precise ranges, stable
codes, and actionable wording. Full audit trail in
[`docs/pain-points.md`](docs/pain-points.md).

### Added

- **Stable diagnostic codes** on every diagnostic
  (`src/semantic/codes.rs`): `parse` (pre-existing), `unknown-table`,
  `unknown-field`, `permission-denied`, `permission-unknown`,
  `dynamic-target`. `Diagnostic.data` carries structured payloads
  (`{table, field?, suggestion?}`) and `relatedInformation` points at
  the relevant definition.
- **Typo detection that actually fires.** `CREATE prson …` next to
  `DEFINE TABLE person` now yields ``Unknown table `prson`. Did you
  mean `person`?`` with a one-click replace quick fix — this path was
  previously dead code because schema inference masked it. Unknown
  fields on SCHEMAFULL tables get the same treatment. Guarded against
  false positives (PR #18 review): singular/plural sibling names
  (`orders`/`order`) never trigger, names used in more than one
  statement are treated as deliberate tables, and detection stands
  down entirely while the live-metadata connection is failing (remote
  tables missing from the model would otherwise light up local
  near-misses in bulk).
- **Syntax-error hints**: misspelled keywords are detected against the
  grammar's own keyword list (``… Did you mean `FROM`?``); MISSING
  tokens name what was expected (``Expected `)`.``, ``Expected
  `THEN`.``) with visible (non-zero-width) squiggles.
- **Live-metadata failure surfacing**: SurrealDB connection, auth, and
  timeout errors now produce a `window/showMessage` toast (once per
  distinct failure set) plus per-error `window/logMessage` entries,
  and an INFO log when the connection recovers.
- **Configuration validation**: malformed `surrealql` settings
  payloads, unknown `metadata.mode` values, and unknown
  `activeAuthContext` names are reported via `window/logMessage`
  instead of being silently ignored. Misspelled setting *keys* are
  detected too (serde otherwise ignores unknown fields):
  ``unknown setting `connection.endpint` — did you mean `endpoint`?``.
  Warning sets are deduplicated — a persistently bad configuration
  logs once per distinct set, with an INFO line when the warnings
  resolve.
- **Workspace-scan reporting**: unreadable entries, oversized files,
  and the file-count cap are counted and summarized in the log; a
  toast fires when the cap truncates indexing.
- **`window/showMessage` support**: new `LspNotifier::show_message`
  (default impl falls back to `log_message`); WASM hosts can pass an
  optional `onShowMessage` callback — the existing three-callback
  constructor keeps working unchanged.
- **Native panic hook**: panics are printed to stderr (visible in the
  editor's output panel) before the process aborts.
- New test infrastructure: end-to-end core-server suite with recording
  mocks (`tests/core_server.rs`), native JSON-RPC wire tests
  (`tests/dispatch.rs`), and backwards-compatibility tripwires
  (`tests/compat.rs` — capabilities golden, config shape/alias/env
  tables, diagnostic identity).

### Changed

- **Semantic diagnostics anchor to the offending token** (the `prson`
  in `CREATE prson`), not the whole statement. Quick-fix edits
  therefore replace exactly the token.
- **Giant syntax squiggles are clamped**: a multi-line ERROR region is
  reported on its first line with the full extent in
  `relatedInformation`, and nested errors inside it are surfaced
  separately (capped at 100 diagnostics per document).
- **"Target could not be resolved statically" is quieter**: suppressed
  for `$parameter` and expression (function call / subquery / block)
  targets, and SELECT target extraction now understands the current
  grammar shape (previously *every* SELECT warned).
- **`workspace/didChangeConfiguration` merges** partial payloads over
  the in-flight settings instead of resetting them — a payload that
  omits the connection block no longer wipes the endpoint configured
  via `initializationOptions`. A `null` settings payload triggers a
  configuration pull. *(Behavior change for clients that relied on
  partial payloads resetting everything.)*
- **Unknown `metadata.mode` strings repair to the default**
  (`workspace+db`) with a warning instead of silently disabling all
  schema sources. *(Behavior change; the supported off-switches remain
  `enableLiveMetadata: false` and the explicit mode strings.)*
- **Unknown-field checks are restricted to SCHEMAFULL tables** —
  explicit SCHEMALESS tables legitimately accept ad-hoc fields. The
  builtin `id`/`in`/`out` fields are always allowed, and RELATE
  statements are exempt (their SET fields belong to the edge table,
  not the subject tables).
- **Settings and metadata application is serialized** behind an
  internal lock — concurrently spawned `didChangeConfiguration` /
  `didSave` handlers can no longer lose each other's updates or
  invert the reported metadata-connection status.
- WASM: diagnostics that fail to serialize are no longer published as
  `NULL` (the host keeps its previous set and the failure is logged);
  malformed notifications and skipped `replaceWorkspace` entries are
  logged; `onRequestConfiguration` failures are logged per cause.
- Versions realigned: crate and npm package both ship 0.3.0 (they had
  drifted to 0.2.0 / 0.2.1), so `serverInfo.version` matches npm.

### Compatibility

- LSP wire: capabilities unchanged; `Diagnostic.source` remains
  `"surreal-language-server"`; syntax code remains `"parse"`; the
  severity mapping is unchanged. New `code`/`data`/
  `relatedInformation` fields are standard optional LSP fields.
- Quick fixes now match on `Diagnostic.code` + `data`; the legacy
  message-text fallback is retained for **one release** and will be
  removed in 0.4.
- WASM JS API: constructor, method names, and JSON-RPC response
  strings are unchanged; `onShowMessage` is optional.
- Config: all existing shapes, aliases, defaults, and `SURREALDB_*`
  environment fallbacks are preserved (pinned by `tests/compat.rs`).
- Crate API: `LspNotifier` gained `show_message` with a default impl;
  `QueryFact` gained `#[serde(default)]` fields (`target_refs`,
  `field_refs`, `target_resolution`); `WorkspaceIndex` gained
  `scan_stats`. Exhaustive struct literals of these types need
  updating — hence the 0.3.0 bump.
