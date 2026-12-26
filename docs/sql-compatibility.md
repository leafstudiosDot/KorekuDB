# KorekuDB SQL and PostgreSQL Compatibility

**Status:** Strategy and matrix baseline (M0). **No SQL engine, SQL parser,
query execution, or PostgreSQL wire protocol is implemented in M1.** Every SQL
feature below is therefore `Planned` or `Unsupported` — none is `Supported`.
**Related:** PRD-05, PRD-06, PRD-07, ADR-0013, ADR-0014,
[`data-types.md`](data-types.md), OQ-13

## 1. Strategy

KorekuDB provides its own SQL parser, binder, planner, optimizer, executor,
catalog, functions/operators, and stored procedure system (PRD-05). It never
embeds PostgreSQL or reuses a third-party SQL engine (ADR-0001).

Compatibility with PostgreSQL is **progressive**:

- The SQL dialect is PostgreSQL-inspired and targets common PostgreSQL syntax,
  type names/aliases, functions, operators, catalog views, and wire protocol
  behavior over time.
- Compatibility is claimed only where behavior is implemented **and** covered
  by tests. There is no claim of full PostgreSQL compatibility, and none will
  be made without comprehensive testing.
- The matrix below is the authoritative status record. Statuses describe the
  current repository state, not intentions.
- PostgreSQL type OIDs, `pg_catalog` views, and wire encodings are a
  **compatibility surface** mapped by the adapter/compatibility layer. Internal
  type IDs (ADR-0010) and catalogs remain KorekuDB-native.
- KorekuDB does not read or write PostgreSQL data files (see section 6).

## 2. Status definitions

| Status | Meaning |
|---|---|
| **Supported** | Implemented in KorekuDB and covered by automated tests; behavior may be used. |
| **Partial** | A documented subset works and is tested; unsupported parts produce clear errors. |
| **Planned** | On the roadmap, not implemented; no behavioral guarantee yet. |
| **Unsupported** | Explicitly not planned in the current architecture/roadmap. |

(There is no "Supported" row in this M1 baseline: the SQL engine starts in M7.)

## 3. SQL feature matrix

### 3.1 Data definition (DDL)

| Feature | Status | Target milestone / notes |
|---|---|---|
| `CREATE`/`DROP DATABASE`, `ALTER DATABASE` | Planned | M5/M7/M12 (multi-database hierarchy) |
| `CREATE`/`DROP`/`ALTER SCHEMA` | Planned | M5/M7 |
| `CREATE`/`DROP`/`ALTER TABLE` (columns, defaults, NOT NULL, constraints) | Planned | M5/M7 |
| `PRIMARY KEY`, `UNIQUE`, `CHECK`, `FOREIGN KEY`, `REFERENCES` constraints | Planned | M5–M7 |
| `CREATE`/`DROP INDEX` (B+ tree; unique, composite, partial, expression) | Planned | M6/M7 |
| `CREATE`/`DROP`/`ALTER VIEW`, materialized views | Planned | M7 / later refresh support |
| `CREATE`/`DROP`/`ALTER SEQUENCE`; identity columns (`GENERATED ... AS IDENTITY`) | Planned | M5/M7 |
| `CREATE TYPE` ENUM/DOMAIN/COMPOSITE; `CREATE DOMAIN`; `ALTER TYPE` | Planned | M5/M7 |
| `CREATE`/`DROP FUNCTION`, `PROCEDURE`; stored procedure language | Planned | M7 (KorekuDB-owned procedural system; dialect TBD) |
| `CREATE TRIGGER` | Planned | Later M7/M14 depending on executor hooks |
| `CREATE TABLESPACE`, partitioned tables | Planned | M14 |
| `CREATE EXTENSION` | Planned (sandboxed model) | M14, ADR-0022 |
| Transactional DDL | Planned | M4–M7 |

### 3.2 Data manipulation and queries

| Feature | Status | Target milestone / notes |
|---|---|---|
| `SELECT` (projection, `WHERE`, `ORDER BY`, `LIMIT`/`OFFSET`, aliases) | Planned | M7 |
| `INSERT`, `UPDATE`, `DELETE` | Planned | M7 |
| `INSERT ... RETURNING` / `RETURNING` clauses | Planned | M7 |
| `INSERT ... ON CONFLICT` (upsert) | Planned | M7 |
| `JOIN` (INNER/LEFT/RIGHT/FULL/CROSS), self joins | Planned | M7 |
| Subqueries (scalar, `IN`, `EXISTS`, correlated), derived tables | Planned | M7 |
| `GROUP BY`, `HAVING`, aggregates | Planned | M7 |
| Set operations (`UNION [ALL]`, `INTERSECT`, `EXCEPT`) | Planned | M7 |
| Common table expressions (`WITH`, recursive) | Planned | M7 |
| Window functions | Planned | M7/M14 |
| `DISTINCT`, `DISTINCT ON` | Planned | M7 |
| `CASE`, casts (`CAST`, `::`), `COALESCE`, `NULLIF` | Planned | M7 |
| `MERGE` | Planned (low priority) | Later M7/M14 |
| `EXPLAIN`, `EXPLAIN ANALYZE` | Planned | M7 |
| Prepared statements (SQL `PREPARE`/`EXECUTE` and protocol-level) | Planned | M7/M8 |
| `COPY` (bulk load/unload) | Planned | M7/M8 (PG-compatible subset defined then) |
| Cursors (`DECLARE`/`FETCH`) | Planned | Later M7 |
| Multi-database `SELECT` (`database.schema.object`) | Planned | M7 (authorized reads only; ADR-0014) |
| Multi-database writes / distributed transactions | **Unsupported** initially | Explicitly deferred; rejected with clear error |

### 3.3 Transactions, sessions and administration

| Feature | Status | Notes |
|---|---|---|
| `BEGIN`, `COMMIT`, `ROLLBACK` | Planned | M4/M7 |
| Isolation levels `READ UNCOMMITTED`, `READ COMMITTED`, `REPEATABLE READ`, `SERIALIZABLE` | Planned | M4/M7 (see `transactions.md`) |
| Savepoints (`SAVEPOINT`, `ROLLBACK TO`, `RELEASE`) | Planned (later) | Not required in the initial transaction milestone |
| `SET TRANSACTION`, session settings (`SET`/`SHOW`, `SET TIME ZONE`) | Planned | M7 |
| `LOCK TABLE`, `SELECT ... FOR UPDATE/SHARE` | Planned | M4/M7 |
| `GRANT`, `REVOKE`, `CREATE ROLE`/`USER`, `ALTER ROLE`, `DROP ROLE` | Planned | M9 (catalog hooks M7) |
| `ANALYZE`, `VACUUM`, maintenance commands | Planned | M4/M6/M7 (automatic maintenance M14) |
| `LISTEN`/`NOTIFY` | Planned | Later (notifications/events) |

## 4. Data types, functions, and operators

- **Types:** the type catalog (BOOL, integer types, FLOAT32/64, DECIMAL,
  STRING/TEXT, CHAR, VARCHAR, BYTEA/BLOB, UUID, DATE/TIME/TIMESTAMP/TIMESTAMPTZ/
  INTERVAL, JSON/JSONB, ARRAY, ENUM, DOMAIN, COMPOSITE, INET, CIDR, VECTOR)
  and their PostgreSQL aliases are specified in [`data-types.md`](data-types.md).
  All are `Planned` (M5 types/encodings; M7 SQL); none are implemented in M1.
- **Functions and operators:** common PostgreSQL functions (string, numeric,
  date/time, conditional, aggregate, JSON, array, network) and operators are
  `Planned` progressively from M7, tracked per function/operator group in this
  matrix as they are implemented. No function is currently supported.
- **`information_schema` and `pg_catalog` compatibility views** (for example
  `pg_database`, `pg_namespace`, `pg_class`, `pg_attribute`, `pg_type`,
  `pg_proc`, `pg_index`, `pg_constraint`, `pg_roles`, `pg_settings`,
  `pg_stat_activity`): `Planned` as read-only compatibility views over
  KorekuDB catalogs (M7/M8), depth decided in OQ-13. Internal catalogs remain
  KorekuDB-owned tables/formats.
- **Procedural languages:** KorekuDB's own stored procedure system is required
  (PRD-05). PL/pgSQL compatibility is `Planned` (subset TBD); PostgreSQL
  PL/Python, PL/Perl, PL/Tcl and C-language functions are `Unsupported`.

## 5. Wire protocol and client driver compatibility

| Feature | Status | Notes |
|---|---|---|
| PostgreSQL frontend/backend protocol v3: startup, simple query, error/notice, terminate | Planned | M8 |
| Extended query protocol (Parse/Bind/Describe/Execute/Sync, prepared statements, portals) | Planned | M8 (needed for most modern drivers) |
| Authentication: SCRAM-SHA-256 | Planned | M8/M9 |
| Authentication: cleartext password over TLS, MD5 | Planned (TLS-only where offered) / MD5 **Unsupported** | MD5 authentication is obsolete; not planned |
| TLS (`sslmode` negotiation, TLS 1.3) | Planned | M8/M9 |
| `CancelRequest`, `SSLRequest`, `ParameterStatus`, `BackendKeyData` | Planned | M8 |
| `COPY` protocol (text/CSV subset) | Planned | Later M8 |
| PostgreSQL streaming replication protocol / logical decoding plugin ABI | **Unsupported** | KorekuDB uses its own replication protocol (`replication.md`) |
| Client driver compatibility (psql, libpq-based clients, psycopg, pgJDBC, node-postgres, pgx, ...) | Planned, untested | M8; each supported driver/version documented with tests before claimed |
| Full PostgreSQL protocol/extension ecosystem compatibility | **Unsupported** as a blanket claim | Only what the matrix documents is promised |

## 6. Explicitly unsupported PostgreSQL internals

- Reading/writing PostgreSQL heap, WAL, or catalog files.
- Loading PostgreSQL C shared-library extensions in-process.
- PostgreSQL physical/logical replication wire protocols and output plugin ABI.
- PostgreSQL PL/Python/PL/Perl/PL/Tcl and other embedded-language handlers.
- Any claim of "full PostgreSQL compatibility"; compatibility is limited to
  the tested matrix rows.

## 7. Dialect and behavior decisions (initial; refined in M7)

- **Identifiers:** unquoted identifiers fold to lowercase; double-quoted
  identifiers preserve case and support escaped quotes; identifiers otherwise
  follow PostgreSQL lexical rules where practical (exact grammar in M7).
- **Qualified names:** `schema.object` and unqualified names resolved via the
  session search path inside the current database. Cross-database reads use
  `database.schema.object` (or `database..object`? exact syntax fixed in M7)
  as an authorized KorekuDB extension; writes across databases are rejected.
- **String literals:** standard single-quoted literals with doubled-quote
  escaping; dollar-quoting for function bodies planned where supported.
- **Errors:** SQLSTATE codes compatible with PostgreSQL where a matching
  condition exists, plus KorekuDB-specific codes documented as they are added.
- **NULL ordering, casting rules, operator resolution, default isolation
  (proposed READ COMMITTED):** defined with the M7 SQL specification and tests.
- **Case sensitivity and collation:** default binary/code-point comparison for
  text (see `data-types.md`); locale-aware collations are not in the initial
  scope.

## 8. Compatibility governance and testing

1. A feature may change from `Planned` to `Partial`/`Supported` only when its
   behavior is implemented and automated tests (including negative/error tests
   where relevant) exist in the repository.
2. Wire/driver compatibility rows require tests against real clients/drivers at
   specified versions before being marked supported.
3. Changes are recorded in this matrix in the same change as the behavior;
   release notes call out differences and known incompatibilities.
4. The project never advertises production readiness or "drop-in PostgreSQL
   compatibility" beyond what this matrix demonstrates.

## 9. Migration support

- **In-engine migrations:** the CLI (`koreku migrate`, M12) and native/SQL APIs
  apply ordered, tracked, transactional schema migrations per database.
- **PostgreSQL migration:** planned pathway via PostgreSQL wire connectivity
  (logical export/`COPY`-style bulk transfer) or file-based dumps translated
  into KorekuDB DDL/data loads; type mapping follows `data-types.md`; sequences,
  identity columns, indexes, views, and constraints are translated with
  explicit diagnostics for unsupported constructs (never silent corruption).
- Migration verification compares schema and data checks using documented
  type/encoding conversion rules. Detailed tooling is scheduled with M12/M14;
  no migration tooling exists in M1.

## 10. Implementation milestones and open questions

M5: type system/catalog foundations. M7: own SQL parser/binder/planner/
optimizer/executor and baseline dialect. M8: native protocol and PostgreSQL
wire protocol compatibility. M14: expanded compatibility (procedures/triggers,
window functions, partitioning, extensions, further PG surface).

**Open question OQ-13:** exact SQL dialect baseline, depth of `pg_catalog` /
`information_schema` emulation, PG wire protocol subset/version/auth choices,
and the client driver test matrix. None of these are decided; this matrix
records only the current state (no SQL support).
