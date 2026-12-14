# Grammar Gaps

The language server compiles against the tree-sitter SurrealQL grammar
pinned to commit `329dcec0a057e4bc25d71e2c97e16c391573ecb0`
(`GRAMMAR_REF` in [`scripts/setup-grammar.sh`](../scripts/setup-grammar.sh),
which CI and the release workflow both call).
The analysis layer in [`src/semantic/node_kind.rs`](../src/semantic/node_kind.rs)
is coupled to that revision's node kinds — bump the pin and the
constants together.

## Fixed by the `329dcec` pin

The pin moved from `cb2e6b5` to `329dcec` (upstream `master`, ten commits:
#16–#23). Those commits converge the grammar on the engine's parser — seven
shapes the engine accepts (#16, #17), `EXPLAIN` (#18), `DELETE FROM`, `WITH`,
`SEQUENCE` and `NS`/`DB` (#19), `DEFINE ACCESS` and `DEFINE USER` (#20), bare
constants, `not()` and s-strings (#21), `ACCESS`, `INFO`, `REMOVE` and
`IF … { } ELSE { }` bodies (#22), and the remaining language-test
inconsistencies (#23). For this server that means:

- **Seven shapes the engine accepts** (#16). Each was an open gap on this
  page and reported a `parse` error at `cb2e6b5`: the `%` operator
  (`RETURN 8 % 3`), a prefix `-` or `+` on anything but a number literal
  (`RETURN -[1, 2, 3]`), mock syntax outside a `CREATE` target
  (`RETURN |test:1..4|`), a decimal with a fraction
  (`math::ceil(-102023.1dec)`), a union type in a `LET` or `DEFINE FUNCTION`
  parameter (`LET $a: int | float = 2`), a sized collection
  (`array<float, 10>`, `set<int, 3>`) and a nested `SET` target
  (`CREATE person SET name.first = 'John'`). A closure parameter still takes
  a union only in brackets, `|$x: <int | float>| $x`: the engine also reads
  a bare `|` there as the end of the list. Guard tests: `tests/lsp.rs` (the
  *Grammar gaps — closed by the `329dcec` pin, and still open* section).
- **A block `IF` as an expression.** `PERMISSIONS FOR create WHERE (IF kind =
  'a' { true } ELSE { false })` and `RETURN { acc: IF $skip { 1 } ELSE { 2 } }`
  each reported a `parse` error at `cb2e6b5`.
- **`SYSTEM`, `RETRY` and `MAXDEPTH`** are grammar keywords, so they leave
  `OFFERS_THE_GRAMMAR_CANNOT_PARSE` in
  [`src/core/statement_shape.rs`](../src/core/statement_shape.rs); the two
  `GRAPHQL_*` words remain.

No node the analysis reads was renamed, so `node_kind.rs` needed no change.
One analyzer test fed `PERMISSIONS FOR select FULL, create WHERE …`, which
SurrealDB 3.3.5 and 4.0.0 both reject (`surreal validate`); `cb2e6b5`'s error
recovery happened to keep the table, `329dcec`'s does not. The test now uses
the form the engine accepts, `FOR select FULL, FOR create WHERE …`.

Two tests depended on the old gaps. `ALTER FIELD`, which both engines accept,
now parses, so `stays_silent_on_a_line_the_parser_already_failed_on` asserts
it parses cleanly; its original failed-line path needs a new fixture. A legacy
`IF … THEN … END` branch now parses with its `RETURN` inside a `Legacy` node,
which exposed that return-type inference never implemented the refusal
`node_kind::LEGACY` documents: `{ IF $c THEN RETURN 1 END; RETURN 'a'; }`
inferred `string`. `body_return_type` now refuses such a body.

Two more tests had reached their guards only through shapes #16 fixed, and
passed without reaching them after the move:
`a_call_with_an_unparseable_argument_is_never_flagged` (a decimal with a
fraction) and `a_fragment_beside_a_parse_error_is_not_reported` (a mock).
Each now uses a shape that no grammar revision accepts, and asserts the
`parse` diagnostic it depends on.

Across an 83-file production schema written for SurrealDB 3.3, the move
reduced files with a `parse` error from 45 (230 diagnostics) to 2 (2
diagnostics), and regressed none. Guard tests: `tests/lsp.rs` (the *Grammar
pin `329dcec`* section).

## Fixed by the `cb2e6b5` pin

The pin moved from `df12d94` to `cb2e6b5` for the `DEFINE INDEX` kinds
SurrealDB 3 reads. At `df12d94`, `IndexClause` was
`choice(UniqueClause, SearchAnalyzerClause, MtreeClause, HnswClause)` — the
full-text form keyed on the pre-3.0 `SEARCH` keyword — so
`DEFINE INDEX … FULLTEXT ANALYZER english BM25` reported ``Invalid SurrealQL
syntax near `FULLTEXT ANALYZER english BM25`.`` on valid SurrealQL, and every
`COUNT` and `DISKANN` index failed the same way. The new revision mirrors the
engine's `parse_define_index` (`syn/parser/stmt/define.rs`):

- **`FullTextClause`** — `FULLTEXT [ANALYZER <name>] [BM25 [(k1, b)]]
  [HIGHLIGHTS]`, the options in any order and none required. The statement
  above is `IndexClause(FullTextClause(Keyword, Keyword, Ident,
  Bm25Clause(Keyword)))`; the analyzer name is the `Ident` child, as in
  `SearchAnalyzerClause`.
- **`CountClause`** — `COUNT [WHERE <condition>]`; the condition is an
  ordinary `WhereClause` child.
- **`DiskAnnClause`** — `DISKANN DIMENSION <n>` followed, in any order, by
  `DiskAnnDistClause`, `IndexTypeClause`, `IndexDegreeClause`,
  `IndexLBuildClause`, `IndexAlphaClause` and `IndexHashedVectorClause`.
- **`HnswClause`** gains `IndexHashedVectorClause`, and both vector `DIST`
  clauses accept the `DISTANCE` spelling the engine lexes as the same
  keyword.
- **`IndexTypeClause`** covers the engine's `VectorTypeKind` set (`F16`,
  `I8`, `U8` were missing) and **`Distance`** its `DistanceKind` set
  (`COSINE_NORMALIZED`, `INNER_PRODUCT` were missing).

`SearchAnalyzerClause` and `MtreeClause` are unchanged, so 2.x schemas still
parse, and no existing node is renamed or reshaped — `node_kind.rs` needed no
change, and `extract_index` in
[`src/semantic/analyzer.rs`](../src/semantic/analyzer.rs) captures the new
clauses verbatim as index options, as it did for `HNSW`. Guard tests:
`tests/lsp.rs` (the *Grammar pin `cb2e6b5`* section) and the
`accepts_*_index_variants` tests in `src/semantic/analyzer.rs`. `DISKANN`
leaves `OFFERS_THE_GRAMMAR_CANNOT_PARSE` in
[`src/core/statement_shape.rs`](../src/core/statement_shape.rs).

Across SurrealDB's own `language-tests/` corpus the move fixed the parse of
42 files and regressed none.

## Fixed by the `df12d94` pin

The pin moved from `826d0c2` to `df12d94` (upstream `master`) for four
shapes the earlier revision rejected or mis-nested on valid SurrealQL.
Each produced a false `parse` diagnostic, or a wrong tree, and each has a
guard test in `tests/lsp.rs` (the *Grammar pin* section):

- **A closure may have a bare-expression body.** `|$x: int| $x * 2` parses
  as `Closure(Pipe, ParamDefinition, Pipe, BinaryExpression)`; before, only
  a `Block` body was accepted and the expression form was an `ERROR`. This
  is what lets `semantic::infer` type a `LET`-bound closure at all.
- **`UNSET` takes a field list.** `UPDATE person:tobie UNSET name, email`
  is `UnsetClause(Keyword, Predicate(Ident)…)`, the same shape as `OMIT`.
  Before, `UNSET` was read as a list of `FieldAssignment`s, so the first
  bare field name broke the statement.
- **`SHOW CHANGES … SINCE` accepts a versionstamp.** `SINCE 1` is a
  `Number` child; before, only a `String` was accepted.
- **Binary operators carry the engine's precedence.** `BinaryExpression`
  is split into tiers mirroring `BindingPower`, so `1 + 1 * 3` nests as
  `1 + (1 * 3)`. The re-grouping in `semantic::infer` is kept regardless:
  it flattens a chain on *both* sides and regroups it with the engine's
  binding powers, which reproduces this grammar's tree and would correct a
  future one, and it is what judges a nested chain exactly once.
- **Mock syntax parses as a `CREATE` target.** `CREATE |test:1..4|` is a
  `RangeRecordId`; anywhere else it waited for the `329dcec` pin. The
  `has_broken_sibling` guard in `semantic::infer` that this shape motivated
  is kept, because the failure mode is tree-sitter's recovery rather than
  one rule.

Across SurrealDB's own `language-tests/` corpus the move fixed the parse
of 91 files and regressed none.

## Known parse/shape gaps at the pinned revision

- **No `FromClause` node.** `SELECT … FROM target` lays the targets
  out as direct children after the bare `FROM` keyword. The analyzer's
  target extraction handles both shapes
  (`target_nodes_for_statement` in
  [`src/semantic/analyzer.rs`](../src/semantic/analyzer.rs)).
- **Keyword tokens are aliased.** Every keyword is a hidden `_kw_<word>`
  token aliased to the public `Keyword` kind. `Node::grammar_name()`
  recovers the concrete keyword for MISSING-node diagnostics, but the
  lookahead table only exposes the alias — "expected *which* keyword"
  cannot be derived from parser states (that's why syntax hints use
  the build-generated `KEYWORDS` list instead).
- **Error recovery is coarse.** A single typo often produces one ERROR
  node spanning the rest of the statement (or file); nested statements
  inside the error region may re-parse. The diagnostics layer clamps
  those spans to the first line and surfaces nested errors separately.
- **Statement coverage.** DEFINE ANALYZER / USER / NAMESPACE /
  DATABASE / MODEL / TOKEN / CONFIG parse but get no structured
  analysis; CRUD statements nested in FOR/IF blocks and INSERT
  statements produce no query facts (see
  [`docs/pain-points.md`](pain-points.md)).

- **`GRAPHQL_ALIAS` and `GRAPHQL_DEPRECATED` do not parse.** Neither word
  is in `grammar.js`, so `DEFINE TABLE person GRAPHQL_ALIAS "people"` and
  `DEFINE FIELD name ON person TYPE string GRAPHQL_DEPRECATED "gone"` raise
  a false `parse` diagnostic. SurrealDB 3.3.5 and 4.0.1 accept either
  clause, with a string argument, on `DEFINE TABLE` and `DEFINE FIELD`.
  Completion offers both words anyway, which `OFFERS_THE_GRAMMAR_CANNOT_PARSE`
  in [`src/core/statement_shape.rs`](../src/core/statement_shape.rs) records.
- **A comma after the last `PERMISSIONS` group does not parse.**
  `PermissionsForClause` takes an optional comma *between* groups only, so
  `DEFINE TABLE t PERMISSIONS FOR select FULL,;` and
  `… FOR select FULL, COMMENT "x";` raise a false `parse` diagnostic.
  SurrealDB 3.3.5 and 4.0.1 accept both.
- **An `enum` with two or more values does not parse.**
  `ParameterizedType` takes one type argument and an optional length bound,
  so `enum<'a'>` parses and the second value of `enum<'a', 'b'>` has no
  slot. SurrealDB 4.0.1 accepts both; 3.3.5 has no `enum` kind.

- **A graph hop names no fields.** `Lookup` is
  `seq(choice($.LookupRight, $.LookupLeft, $.LookupBoth), choice($.Ident,
  $.Any, $.LookupSelection))`, and `node-types.json` gives it `"fields": {}`.
  The arrow and the thing it reaches are therefore *siblings*, and direction
  has to be read by scanning the children for an arrow kind rather than by a
  field lookup. `LookupLeft` covers both `<-` and `<~`. The same is true of
  `TableTypeClause`, where `RELATION`, `IN`, `OUT`, `FROM` and `TO` all arrive
  as generic `Keyword` nodes and only their order says which table list
  follows — see `parse_relation_clause` in
  [`src/semantic/analyzer.rs`](../src/semantic/analyzer.rs).

  Two further shape notes, both load-bearing:

  * A `Path` may *start* with a `Lookup`. `SELECT ->knows->person FROM person`
    writes no base, so the first child is a hop and the anchor table is the
    statement's own `FROM` target (`anchor_type` in
    [`src/semantic/infer.rs`](../src/semantic/infer.rs)).
  * A `RelateStatement` does **not** wrap its arrows in a `Lookup`. There the
    `LookupRight` / `LookupLeft` tokens are direct children of the statement,
    between the three subjects, so `RELATE` needs its own walk
    (`relate_edge_observation`).

- **An empty argument list is a field access.** `'abc'.slice(` parses as
  `Path(String, Subscript(Ident))` with the `(` left over as an `ERROR`
  sibling; only once an argument is typed does it become
  `Subscript(IdiomFunction(FunctionName, ArgumentList))`. Signature help is
  most useful on the `(` keystroke, so it resolves the receiver from the text
  rather than waiting for the tree — see `signature_help` in `core/server.rs`.

## Tracking tests

`cargo test --test lsp` carries the guard tests that pin known-good
parses (the `*_no_diagnostic` / `*_produces_no_syntax_diagnostics`
cases). When bumping the grammar pin, run the full suite: those tests
are the drift alarm for node-kind changes.

The false `parse` diagnostics in the open list above are the ones
[`AGENTS.md`](../AGENTS.md) tells agents to leave alone, and
`the_known_grammar_gaps_still_fail_to_parse` pins them the other way: a
pin move that fixes one fails it until the entry moves to that pin's
*Fixed by* section here, leaves `AGENTS.md`, and its source moves to that
pin's *Grammar pin* section of `tests/lsp.rs`.
