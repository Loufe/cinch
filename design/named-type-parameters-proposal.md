# Named type parameters and defaults

See [named type parameters](../reference/04-types-and-kinds.md#named-type-parameters) for the language rules. The SQL examples show how a library could opt in. The existing SQL library keeps its positional declarations.

A reader of [the SQL backend](../seed/prelude/effect/sql/backend.cinch) currently has to scan ten arguments to find the one type returned by `tx-conn`.

```cinch
tx-conn:
  forall d (r: Region) conn cfg stmt_key prepared exec_meta srv_err tx_opts cancel_tok.
  TxHandle d r conn cfg stmt_key prepared exec_meta srv_err tx_opts cancel_tok ->
  conn
```

With named slots, the signature states the relationship directly.

```cinch
tx-conn: TxHandle { conn, .. } -> conn
tx-conn h = h.slot.conn

pool-stats: Pool { .. } -> [STM] PoolStats
close-pool: Pool { region = r, .. } -> [IO r, STM] Unit
```

Each type owns its labels. A reader can see which slots matter to the function without looking up a separate declaration for a group of parameters.

## Declare the slots on the type

```cinch
data Pool @{
  dialect: Type,
  region: Region,
  conn: Type,
  cfg: Type = Unit,
  stmt-key: Type = String,
  prepared: Type,
  exec-meta: Type = Unit,
  server-error: Type = String,
  tx-opts: Type = Unit,
  cancel-token: Type = Unit,
} = {
  ops: BackendOps {
    dialect, region, conn, cfg, stmt-key, prepared,
    exec-meta, server-error, tx-opts, cancel-token,
  },
  config: cfg,
  state: TVar PoolState,
  idle-slots: TVar (List (PooledSlot conn stmt-key prepared cancel-token)),
}
```

The first block binds parameters. The second declares runtime fields. Each label also names a type variable in the body. The example assumes `BackendOps` and `TxHandle` each declare the same ten labels and kinds. Their defaults can differ. The defaults here illustrate a lightweight backend and are an API choice for the library author.

Use one `@{…}` block on a `data` or transparent `type` declaration. The marker distinguishes even a single slot from an existing inferred binder such as [`data Empty {a: Type}`](../seed/tests/cinch/interface_kinds/interfaces_preserve_indexed_constructors_and_method_visibility.cinch). Keep the existing meaning of `forall {a}.`, value records and term-level `f @{…}` supplies.

## Choose a specialization

[The SQL mock](../seed/tests/cinch/lib_sql_v2/sql_v2_e2e_main.cinch) currently returns `BackendOps MockPg r MockConn Unit String String U64 String Unit U64`. With the defaults above on `BackendOps`, it can say exactly what it customizes.

```cinch
mock-ops: forall (r: Region). MockCounters -> BackendOps {
  dialect = MockPg,
  region = r,
  conn = MockConn,
  prepared = String,
  exec-meta = U64,
  cancel-token = U64,
}
```

[PostgreSQL](../packages/postgres/src/postgres/pool.cinch) makes different choices for every optional slot. Keep its short public alias and name each choice once in the alias body.

```cinch
type PgPool (r: Region) (ver: Nat) access = Pool {
  dialect = Postgres,
  region = r,
  conn = PgConn r ver access,
  cfg = PgConnectConfig r,
  stmt-key = PgStmtKey,
  prepared = PgPreparedStmt,
  exec-meta = PgExecMeta,
  server-error = PgServerError,
  tx-opts = PgTxConfig,
  cancel-token = PgCancelToken,
}
```

A field accepts a complete type expression up to the next top-level comma or closing brace. A pun such as `conn` expands to `conn = conn`. Only the right side is a variable occurrence. It follows normal scoping and implicit generalization rules.

## Omission and polymorphism

| Form | Meaning |
| --- | --- |
| `T { x = A }` | Set `x` to `A`. Fill omitted slots from defaults. Report every missing required slot. |
| `T { x, .. }` | Name `x`. Quantify a fresh variable for every other slot, including those with defaults. |
| `T { x, ..rest }` | Name `x`. Share the remaining variables with other uses of `..rest` in this signature. |
| `T {}` | Request all defaults. Valid when every slot has one. |
| `T` | Keep the unsaturated constructor and its ordinary kind. |

The distinction is observable even with two slots.

```cinch
data Change @{ before: Type, after: Type = before } = {
  old: before,
  new: after,
}

same: Change { before = String } -> String
same c = c.new

latest: Change { after, .. } -> after
latest c = c.new
```

`same` accepts a change from `String` to `String`. A `Change { before = String, after = U64 }` works with `latest` and fails with `same`. An expected result of `U64` cannot silently override the default on `same`.

Check defaults at the declaration, in the defining module. A default may reference earlier slots, so a cycle or forward reference is an error. Collect explicit assignments first, then substitute in declaration order. An explicit assignment always wins. Start with defaults on ordinary `Type` slots. Require explicit or quantified regions and preserve the usual kind checks.

## Forward the same choices

Two independent `..` wildcards would allow the input and result to disagree. Give the remainder a name when a function must preserve it.

```cinch
open-pool:
  BackendOps { cfg, ..db } ->
  cfg -> U64 -> U64 -> U64 ->
  [STM] Pool { cfg, ..db }

with-tx:
  Pool { region = r, tx-opts, server-error, ..db } ->
  tx-opts ->
  Bool ->
  (TxHandle { region = r, tx-opts, server-error, ..db } ->
    [IO r, STM] Result (BackendError server-error) a) ->
  [IO r, STM] Result (BackendError server-error) a
```

In `open-pool`, the configuration argument must match the backend. The pool preserves the nine other choices, even if its own defaults differ. In `with-tx`, the callback receives a handle for the same backend and region.

A named remainder is local shorthand for a finite set of variables. Each occurrence must leave exactly the same labels and kinds, matched by name regardless of declaration order. Reject a mismatch and list the differing labels. There is no standalone `db` type, projection, subtyping or runtime record. Anonymous remainders are independent on every occurrence.

Allow remainders in function signatures. Introduce their hidden variables as inferred binders at the enclosing signature's quantifier, skipped by positional `@T`. They are rigid while checking the definition and fresh at each use. With explicit `forall`, source variables such as `cfg` must still be listed. Replacing an explicit ten-variable `forall` with `..` changes which arguments positional `@T` can select. Keep the explicit binders and supply their names in full on APIs that promise that order. Keep remainders out of aliases and data fields so they cannot silently introduce new declaration parameters.

## Compatibility and checking

- Opt in per type. Retain the original declaration order and kinds so positional uses and partial applications keep working, subject to the brace ambiguity below. Require a single argument style per application. Defaults apply only inside a closed named application.
- Preserve brace refinements (`{ n: Nat | … }`) and existing row arguments such as `Thunk {e} Int`. Resolve ambiguous puns and empty braces against the declared head. For a positional row argument to an opted-in type, use parentheses around the row. A named application is saturated and acts as one type atom.
- Reject unknown or duplicate labels, including a pun followed by an assignment to the same label. Point at the offending field. For a missing required slot, suggest `..` only where a polymorphic signature is legal. Allow one trailing remainder and an optional trailing comma.
- Resolve named applications to ordinary arguments before type checking the expanded application. Preserve source labels and spans for diagnostics. A change to a public label, kind, order or default changes the interface contract. Importers must see the same resolved defaults as local code.
- Confirm equivalent named and positional applications have identical type identity, layout and specialization. Exercise both compilers with the SQL mock and PostgreSQL alias, a non-default configuration forwarded through `open-pool`, an invalid cross-region callback, an incompatible remainder, dependent defaults, and regressions for inferred binders, rows and refinements.
