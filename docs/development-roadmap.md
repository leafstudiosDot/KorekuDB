# KorekuDB Development Roadmap

**Status:** Official milestone tracker
**Rules:** Status values are exactly `NOT STARTED`, `IN PROGRESS`, `BLOCKED`,
`COMPLETED`. A milestone is marked `COMPLETED` only when its acceptance tests
have actually passed and required documentation is present. Milestones may be
subdivided, but an incomplete milestone is never marked complete. M0 must be
completed before M1 begins.

| Milestone | Title | Status |
|---|---|---|
| M0 | Architecture and specifications | **COMPLETED** |
| M1 | Core storage foundation | **COMPLETED** (see M1 section and verification log) |
| M2 | WAL and crash recovery | NOT STARTED |
| M3 | Buffer pool and storage management | NOT STARTED |
| M4 | Transactions and concurrency | NOT STARTED |
| M5 | Catalog, types and record storage | NOT STARTED |
| M6 | Indexing | NOT STARTED |
| M7 | SQL and query engine | NOT STARTED |
| M8 | Database server | NOT STARTED |
| M9 | Security | NOT STARTED |
| M10 | Backup and recovery | NOT STARTED |
| M11 | Replication and clustering | NOT STARTED |
| M12 | Administration ecosystem | NOT STARTED |
| M13 | Language SDKs and deployment | NOT STARTED |
| M14 | Advanced functionality | NOT STARTED |

---

## M0 — Architecture and specifications

- **Status:** COMPLETED
- **Objectives:** Establish official architecture, requirements, format,
  security, replication, compatibility, deployment documentation, ADR process,
  and milestone acceptance criteria before storage implementation.
- **Implemented components (documentation):**
  - `docs/architecture.md` — hierarchy, deployment modes, component and
    physical storage architecture, boundaries, evolution.
  - `docs/requirements.md` — confirmed requirements register separated from
    recommendations and open questions.
  - `docs/storage-format.md` — finalized version 1.0 storage file format.
  - `docs/data-types.md` — type ID strategy, built-in types, canonical
    serialization, NULL and validation rules.
  - `docs/transactions.md` — local ACID, MVCC, isolation levels, locking,
    deadlock detection, vacuum, WAL dependency.
  - `docs/replication.md` — topology, scope, sync/acks, multi-primary
    conflicts, discovery, enrollment, existing-data handling, failover,
    initial synchronization.
  - `docs/security.md` — authentication, authorization, audit, encryption at
    rest/key management, extension isolation.
  - `docs/backup-recovery.md` — full/incremental backups, PITR, manifests,
    verification, retention.
  - `docs/sql-compatibility.md` — progressive PostgreSQL compatibility
    strategy and matrix (no SQL supported yet).
  - `docs/deployment.md` — embedded/standalone/clustered modes, configuration,
    CLI/REST/dashboard/SDK architecture.
  - `docs/decisions/README.md` +
    `docs/decisions/architecture-decision-records.md` — ADR-0001..ADR-0025 and
    open questions OQ-01..OQ-21.
  - `docs/development-roadmap.md` — this tracker.
  - `AGENTS.md`, `README.md` — persistent development rules and project
    overview/status.
  - `docs/milestones.md` — redirect stub to this canonical tracker.
- **Tests:** Documentation review against brief section 15 checklist; no
  executable tests at M0.
- **Acceptance criteria (met):** all required M0 documents exist with current
  content; confirmed requirements, engineering recommendations and unresolved
  questions are separated; every important decision has an ADR with context,
  alternatives, consequences, milestone and status; all milestones list
  objectives, acceptance criteria, dependencies and outstanding issues; M1 scope
  and non-goals are explicit and consistent across documents.
- **Dependencies:** Project brief (requirements); repository inspection.
- **Outstanding issues:** Open design questions OQ-01..OQ-21 are tracked in the
  ADR register and block their dependent milestones, not M1. CI configuration
  is not present yet (not required by M0). The project license
  (`AGPL-3.0-only`) was added by owner decision after M0 — see the licensing
  update at the end of this document.

---

## M1 — Core storage foundation

- **Status:** COMPLETED (verified — see verification log)
- **Objectives:** Implement a working, tested, single-file storage foundation:
  versioned database header, fixed-size page abstraction, synchronous file
  operations with safe validation and error handling; no WAL/transactions/SQL.
- **Implemented components:**
  - `src/error.rs` — centralized `Error` (`Header`, `InvalidFileLength`,
    `InvalidPageId`, `InvalidPageSize`, `InvalidConfiguration`,
    `ArithmeticOverflow`, `FileAlreadyExists`, `PermissionDenied`, `Io`),
    `Result<T>`, `Display`/`Error::source`, and `io::Error` mapping.
  - `src/storage/header.rs` — `DatabaseHeader`, `HeaderError`, format
    constants, deterministic encoding, CRC-32/ISO-HDLC, checksum-first decode,
    removed production `expect` calls, added `header_size()` accessor, and
    expanded unit tests.
  - `src/storage/page.rs` — `Page` fixed 4096-byte abstraction with `zeroed`,
    checked `from_bytes`, shared/mutable byte access, `Default`/`Clone`/
    `PartialEq`/`Eq`/`Debug`, and unit tests.
  - `src/storage/file.rs` — `StorageFile` create-new/open/validate/allocate/
    read/write/sync; accessors; strict page-ID bounds; checked offset helper
    with overflow/seek-range unit tests; no implicit sync.
  - `src/storage/mod.rs`, `src/lib.rs` — module wiring and intentional public
    re-exports (`Error`, `Result`, `DatabaseHeader`, `HeaderError`,
    `StorageFile`, `Page`, `HEADER_SIZE`, `PAGE_SIZE`, `DATABASE_MAGIC`,
    `FORMAT_VERSION_MAJOR`, `FORMAT_VERSION_MINOR`,
    `SUPPORTED_FEATURE_FLAGS`, `VERSION`).
  - `tests/storage_tests.rs` — 13 integration tests using RAII-cleaned isolated
    temp directories (zero external test dependencies).
  - No external crates added (`Cargo.toml` `[dependencies]` remains empty).
- **Tests actually run (2026-12-26, rustc/cargo 1.100.1, Windows):**
  - Unit tests (`src/lib.rs`): **32 passed, 0 failed** (error 5, file 6,
    header 16, page 5).
  - Integration tests (`tests/storage_tests.rs`): **13 passed, 0 failed**.
  - Total: **45 passed, 0 failed, 0 ignored**.
  - Required coverage mapping (M1-05 item numbers): header creation/encoding/
    decoding (1–3), invalid magic (4), unsupported version (5), page size (6),
    header size (7), feature flags (8), zero ID (9), reserved bytes (10),
    checksum corruption (11), creation (12), reopening (13), allocation (14),
    read (15), write (16), invalid page ID (17), persistence after reopen (18),
    invalid file length (19), existing-file protection (20); plus overflow,
    seek-range, missing-path I/O, `PermissionDenied` and `Io` mapping, error
    display/source tests.
- **Verification commands and results:** recorded in the verification log
  below; all four required commands exited 0.
- **Acceptance criteria:**
  1. Header specification implemented: magic, version, header size, page size,
     feature flags, 16-byte ID, CRC-32 checksum, zero reserved bytes,
     deterministic encode/decode and validation (M1-01).
  2. `Page` fixed-size, zero-initializable, safe byte access, checked
     construction, no record/index/network/async dependencies (M1-02).
  3. `StorageFile`: create-new (no overwrite), open/validate, allocate zeroed
     page, read/write allocated pages, sync with error reporting, invalid
     length detection, invalid page ID rejection, checked arithmetic, no silent
     truncation or auto-repair; non-transactional semantics documented (M1-03).
  4. Centralized error taxonomy distinguishes invalid database files, invalid
     identifiers, unsupported versions, invalid page sizes/IDs, corrupt
     headers, checksum mismatch, permission errors, I/O failures, arithmetic
     overflow, invalid configuration; no panics/unwrap/expect in production
     code (M1-04).
  5. Unit and integration tests cover the 20 required cases (header 1–11, file
     12–20) with safe temporary-file cleanup (M1-05).
  6. M1 non-goals are absent: no SQL, query execution, transactions, MVCC,
     buffer pool, WAL, crash recovery, indexes, table management, server,
     networking, replication, authentication, encryption, REST, dashboard, SDK
     (M1-06).
  7. `cargo fmt --all -- --check`, `cargo check --all-targets`,
     `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`
     all pass and are truthfully reported (M1-07).
  8. Documentation and code are consistent (`storage-format.md`,
     `architecture.md`, `README.md`, roadmap, ADRs).
- **Dependencies:** M0.
- **Outstanding issues / limitations:** Direct page writes are not atomic across
  pages, not crash-recoverable, have no page checksums/encryption, and no
  directory manager or OS-level file locking. Error enum includes an
  `InvalidConfiguration` variant reserved for future configurable components.
  Known limitations are documented in `storage-format.md` section 8.
- **Recommended next milestone:** M2 — WAL and crash recovery.

---

## M2 — WAL and crash recovery

- **Status:** NOT STARTED
- **Objectives:** Write-ahead logging, commit records, checkpoints, crash
  recovery, and the WAL foundation for replication/backup.
- **Implemented components:** None. Planned: WAL record/segment format spec;
  LSN allocation; append/flush; commit/abort records; checkpoint records;
  redo/undo recovery; torn-page protection (page checksums or full-page
  images); WAL retention/recycling hooks; crash simulation tests.
- **Tests:** Planned: WAL encode/decode golden tests; durability after flush;
  recovery from every truncation/torn-write point; committed transactions
  preserved and uncommitted removed; checkpoint/replay; corrupt WAL detection;
  recycling safety.
- **Acceptance criteria:** documented WAL record and segment formats; log
  records written before data pages; commit flush semantics honored; recovery
  produces a consistent state after simulated crashes; checkpoints limit redo
  work; failures reported, never silently ignored; tests cover power-loss-like
  partial writes; no claims beyond tested guarantees.
- **Dependencies:** M1.
- **Outstanding issues:** WAL segment format, record layouts, page checksum
  choice (OQ-05), full-page-write policy, checkpoint scheduling, interaction
  with future encryption and replication positions.

## M3 — Buffer pool and storage management

- **Status:** NOT STARTED
- **Objectives:** Page cache, eviction, dirty pages, allocation and storage
  lifecycle on top of WAL and M1 storage files.
- **Implemented components:** None. Planned: buffer pool with pinning/latching;
  replacement policy; dirty-page tracking; checkpoint writes; fixed/steady
  buffer manager; free-space/allocation map (OQ-06); data-directory file
  lifecycle (create files/roles per OQ-03); data-directory locking (OQ-20).
- **Tests:** Planned: cache hit/miss, eviction with pinned pages, dirty write
  ordering relative to WAL, checkpoint, concurrent access/latching tests,
  crash during eviction/checkpoint, allocation/free-space tests, directory lock
  tests.
- **Acceptance criteria:** WAL-before-data rule enforced; no dirty page lost on
  eviction/checkpoint; recovery-consistent behavior under simulated crashes;
  bounded memory with many pages; allocation reusable and logged; directory
  lock prevents concurrent writers.
- **Dependencies:** M2.
- **Outstanding issues:** Replacement algorithm, buffer pool sizing, free-space
  map format (OQ-06), directory manager/metadata formats (OQ-03, OQ-20).

## M4 — Transactions and concurrency

- **Status:** NOT STARTED
- **Objectives:** Local ACID transactions, MVCC, isolation levels, locking,
  deadlock detection, garbage collection.
- **Implemented components:** None. Planned: transaction manager; 64-bit
  transaction IDs and status tracking; snapshots/visibility; READ COMMITTED,
  REPEATABLE READ, SERIALIZABLE (SSI), READ UNCOMMITTED alias behavior (OQ-10);
  row/table lock manager; deadlock detector with victim selection; vacuum/GC
  with horizons; transactional commit/abort integrated with WAL.
- **Tests:** Planned: anomaly tests per isolation level (dirty/non-repeatable/
  phantom/write skew/lost update), concurrency stress tests, deadlock
  detection/victim tests, lock timeout tests, abort/rollback behavior, vacuum
  safety with active snapshots/replication/backup horizons, crash recovery of
  in-flight/committed/aborted transactions, transaction ID wraparound tests.
- **Acceptance criteria:** `BEGIN`/`COMMIT`/`ROLLBACK` work and are durable
  after WAL flush; isolation behavior matches the specification table;
  concurrent transactions never see uncommitted data; deadlocks are detected
  and resolved by aborting a victim; vacuum reclaims only safe versions;
  documented formats/algorithm spec exists before coding; no distributed
  transaction claims.
- **Dependencies:** M2, M3 (M5 row formats integrated as they land).
- **Outstanding issues:** OQ-10, OQ-12 (tuple format, command IDs, commit
  status store, wraparound/freeze, SSI details, lock representation).

## M5 — Catalog, types and record storage

- **Status:** NOT STARTED
- **Objectives:** Database hierarchy, durable catalog, type registry and
  encodings, heap/row storage, schema/table DDL foundations.
- **Implemented components:** None. Planned: instance/database/schema/object
  catalogs; `instance.meta`/`database.meta` formats; database ID generation
  with OS CSPRNG (OQ-01); type registry with frozen built-in IDs and encodings
  (OQ-07/08/09), parameterized types, ENUM/DOMAIN/COMPOSITE descriptors; row/
  tuple format with null bitmaps and MVCC headers; heap page format; ALTER/
  DROP dependency rules; metadata encryption hooks reserved for M9.
- **Tests:** Planned: catalog CRUD and crash durability; OID/type-ID stability
  tests; golden encodings for every built-in type and bounds/overflow/NULL
  tests; record encode/decode round-trips; heap page allocation/insert/scan/
  update/delete with MVCC visibility; DDL transactional tests; cross-version
  catalog tests.
- **Acceptance criteria:** hierarchy fully representable and durable; type IDs
  and encodings match `data-types.md`; values round-trip consistently; row
  storage supports MVCC and validation; catalog operations are transactional
  and recover after crash; type/identifier generation uses approved CSPRNG;
  no malloc-layout/host-endian persistence.
- **Dependencies:** M3, M4.
- **Outstanding issues:** OQ-01, OQ-02 (encrypted metadata layout for later),
  OQ-03, OQ-07, OQ-08, OQ-09, OQ-11 (catalog storage form).

## M6 — Indexing

- **Status:** NOT STARTED
- **Objectives:** Independent index subsystems and index DDL support.
- **Implemented components:** None. Planned: B+ tree access method (format,
  concurrency, WAL, MVCC-aware entries); hash index; unique/composite/partial/
  expression index features in catalog/executor; specs/designs for full-text,
  spatial and vector indexes; index consistency checking/rebuild.
- **Tests:** Planned: B+ tree split/merge/delete/range/unique/duplicate tests;
  crash recovery with index operations; MVCC visibility and vacuum tests;
  concurrent insert/scan tests; page-format checksum/golden tests; index
  rebuild/verification tests; feature tests for composite/partial/expression/
  unique indexes; benchmarks recorded.
- **Acceptance criteria:** B+ tree and hash indexes functional with documented
  formats; indexes remain consistent across crash recovery and vacuum; unique
  enforcement correct under concurrency; advanced index types have approved
  architecture specs before implementation; each access method is an
  independent module behind a common contract.
- **Dependencies:** M5 (and M4 concurrency/WAL).
- **Outstanding issues:** Access-method API contract, index page format/version,
  full-text/spatial/vector design details, bloom/filter evaluation not required.

## M7 — SQL and query engine

- **Status:** NOT STARTED
- **Objectives:** Own SQL parser, binder, planner, optimizer, executor,
  functions/operators, baseline catalog SQL surface.
- **Implemented components:** None. Planned: lexer/parser; binder/analyzer with
  catalog/type/privilege hooks (privilege checks enforced once M9 lands or via
  shared hooks); logical/physical planner; rule/cost optimizer with statistics;
  executor operators; expression evaluation with checked arithmetic; DDL/DML;
  transactions SQL; baseline functions/operators; views; stored procedure
  runtime foundation; cross-database read analysis and write rejection;
  compatibility matrix updates.
- **Tests:** Planned: parser golden/error tests; binder resolution/ambiguity/
  type checks; planner/optimizer plan-shape/cost tests; executor correctness
  for joins, aggregates, subqueries, set ops, CTEs, ordering/limits, NULL
  semantics; transaction integration; DDL/DML round-trips; cross-database
  read authorization + write rejection; fuzz/property tests for parser/expr;
  compatibility matrix coverage tests.
- **Acceptance criteria:** SQL dialect subset defined and tested; queries
  execute end to end on M5/M6 storage; results/types/NULL/overflow semantics
  match specification; cross-database policy enforced; no PG compatibility
  claim beyond tested matrix rows; regression suite deterministic.
- **Dependencies:** M4, M5, M6 (M9 hooks for full authorization).
- **Outstanding issues:** OQ-13 (dialect baseline, catalog emulation), OQ-11
  privilege catalog schema, optimizer statistics design, stored procedure
  language design.

## M8 — Database server

- **Status:** NOT STARTED
- **Objectives:** Standalone `korekud` server with native protocol and
  PostgreSQL-compatible wire protocol.
- **Implemented components:** None. Planned: server crate/binary; session and
  connection lifecycle; native protocol spec/implementation; PG wire v3
  compatibility subset (startup, simple + extended query, SCRAM-SHA-256, TLS
  negotiation, cancel, error/notice, COPY subset as scoped); protocol-level
  prepared statements, parameter binding, result streaming; connection/session
  settings; graceful shutdown; limits/backpressure; logging without secrets.
- **Tests:** Planned: protocol conformance tests; malformed message/fuzz tests;
  authentication/TLS tests; real driver compatibility tests (versions
  documented); concurrent client tests; cancellation/large-result tests;
  standalone deployment smoke tests; security negative tests.
- **Acceptance criteria:** native protocol fully documented and tested; PG wire
  works with the documented tested client drivers/features; remote TLS and
  authentication enforced; server owns data directory exclusively; no protocol
  bypasses engine authorization; errors map to documented codes; no secrets in
  logs.
- **Dependencies:** M7; M9 for production authentication/authorization/TLS
  infrastructure (M8 and M9 may be co-developed but both must be complete for
  security claims).
- **Outstanding issues:** OQ-13 (PG wire subset/driver matrix), protocol
  versioning/negotiation, connection pooling design (future), port assignments,
  DoS limits.

## M9 — Security

- **Status:** NOT STARTED
- **Objectives:** Authentication, authorization, audit, TLS, key management,
  encryption at rest.
- **Implemented components:** None. Planned: password/SCRAM, TLS 1.3, mTLS,
  API keys; roles/membership/privilege catalogs; GRANT/REVOKE; privilege checks
  across all interfaces; audit logging; envelope encryption per database/
  tablespace with KEK/DEK hierarchy, rotation and documented recovery; KMS/
  keystore integration; encrypted file format (OQ-02); secret redaction;
  security documentation updates.
- **Tests:** Planned: authentication success/failure/rate-limit tests; TLS/mTLS
  tests; privilege inheritance/grant option/revocation tests; authorization
  matrix across interfaces; audit completeness/no-secret tests; encryption
  round-trip, nonce uniqueness, tamper detection (AAD), rotation/recovery
  tests; log/error redaction tests; key-never-in-metadata/headers tests.
- **Acceptance criteria:** all authentication methods implemented and tested;
  deny-by-default authorization enforced everywhere with granular permissions;
  audit records complete and secret-free; encrypted databases/tablespaces use
  separate keys, support rotation, and have a documented recovery procedure;
  no custom cryptography; dependency review recorded; threat-model items
  covered by tests/reviews.
- **Dependencies:** M5 (catalogs/types/records), M8 (protocol surfaces) for
  integration; encryption format depends on M2/M3 storage lifecycle.
- **Outstanding issues:** OQ-02, OQ-17, OQ-11, OQ-13, crypto crate selection,
  recovery-key escrow design, audit tamper-evidence, encrypted WAL/temp/backup
  integration.

## M10 — Backup and recovery

- **Status:** NOT STARTED
- **Objectives:** Full/incremental backups, scheduling, remote destinations,
  encryption, integrity checks, PITR, restore verification, retention.
- **Implemented components:** None. Planned: backup/restore engine APIs;
  consistent snapshot boundary with WAL; manifest format and digests;
  incremental mechanism (OQ-19); WAL archiving/retrieval; PITR by time/LSN and
  timeline; staging restore with validation; backup encryption/key handling;
  pluggable remote destinations with resumable verified transfers; scheduler
  and retention; verification jobs and status reporting; CLI/API integration.
- **Tests:** Planned: full/incremental backup and restore round-trips; PITR to
  various targets; missing/corrupt WAL failure tests; crash during backup/
  restore; remote destination interruption/resume and digest mismatch tests;
  encrypted backup/restore and missing-key failure; retention protection tests;
  verification status tests (unverified vs verified vs failed); restore never
  overwrites live data implicitly.
- **Acceptance criteria:** backups are consistent and recoverable; PITR reaches
  specified target or fails precisely; no backup reported successful without
  manifest/digest verification; verified status requires successful restore
  test; encryption and retention policies work as documented; scheduling and
  remote destinations operate with audit and no secret leakage; WAL/vacuum
  horizons respect backups.
- **Dependencies:** M2, M3, M4, M5, M9 (and M11 timelines for PITR across
  failover).
- **Outstanding issues:** OQ-19, OQ-17, page checksum validation (OQ-05),
  incremental mechanism choice, remote protocol/destination plugin interface,
  scheduling in core vs server/admin layer.

## M11 — Replication and clustering

- **Status:** NOT STARTED
- **Objectives:** Node identities, peer discovery, enrollment, initial
  snapshots, incremental synchronization, conflict handling, failover.
- **Implemented components:** None. Planned: protocol specifications (stream,
  snapshot transfer, enrollment, discovery, election/fencing); cluster
  identity/authority and node mTLS credentials with revocation/rotation;
  static bootstrap discovery; opt-in LAN discovery; optional internet discovery
  evaluation; enrollment file flow and three existing-data choices; consistent
  snapshot + resumable verified transfer + position tracking; primary/replica
  async/sync/configurable acknowledgments; instance/database/schema policies;
  opt-in multi-primary with conflict metadata and four resolution strategies;
  quorum/witness election, terms/fencing, manual and automatic failover;
  conflict queue/audit/monitoring.
- **Tests:** Planned: enrollment/revocation/rotation; existing-data choice flows
  (no auto-overwrite, no out-of-scope deletion); snapshot resume/integrity/
  interrupted transfer; sync/async ack behavior and timeout reporting; scope
  policy filtering; failover split-brain/stale-primary/duplicate-promotion
  tests; partition tests with constraint/sequence/conflict scenarios; all four
  conflict strategies and policy levels; discovery disabled-by-default tests;
  secret redaction tests.
- **Acceptance criteria:** all replication protocols documented before coding;
  primary/replica and opt-in multi-primary behave as specified; node never
  promoted by timeout alone; fencing prevents stale primary writes; peers only
  marked synchronized after verification and catch-up; enrollment never
  overwrites existing data automatically; credential revocation effective;
  conflict handling never silently discards integrity-sensitive concurrent
  changes by default; no global consistency claims.
- **Dependencies:** M2, M4, M9, M10.
- **Outstanding issues:** OQ-14, OQ-15, OQ-17, consensus component
  design/dependency evaluation, clock assumptions, multi-primary constraint
  semantics.

## M12 — Administration ecosystem

- **Status:** NOT STARTED
- **Objectives:** Native CLI, authenticated REST admin API, web dashboard,
  monitoring, scheduling/migration tooling.
- **Implemented components:** None. Planned: `koreku` CLI command groups
  (database, user/role, cluster, peer, backup, replication, health, migrate,
  server); REST `/v1` admin API on separate authenticated listener; dashboard
  application using the API; health/monitoring endpoints; migration runner;
  backup/verification scheduling; audit/status views; OpenAPI/docs; packaging.
- **Tests:** Planned: CLI integration tests (exit codes, JSON output, secret
  redaction); REST authorization/audit/negative tests; dashboard end-to-end
  tests with role constraints; migration apply/rollback/status tests; health
  endpoint tests; compatibility with M8/M9/M10/M11 services.
- **Acceptance criteria:** CLI syntax documented and implemented for all listed
  command groups; REST API never exposes arbitrary SQL/unrestricted operations
  and enforces the same authorization and audit; dashboard never bypasses
  authorization; operators can perform all documented administrative workflows;
  no secrets printed or stored in CLI/API output.
- **Dependencies:** M8, M9, M10, M11 (for respective command groups).
- **Outstanding issues:** OQ-21 (CLI syntax confirmation, REST model, dashboard
  technology), port/listener defaults, packaging targets, observability
  metrics format.

## M13 — Language SDKs and deployment

- **Status:** NOT STARTED
- **Objectives:** First-party SDKs and embedded/standalone/clustered deployment
  enablement.
- **Implemented components:** None. Planned: Rust SDK (embedded core + native
  protocol client); Python, JavaScript/TypeScript, Go, Java, C# SDKs over the
  common documented protocol; safe embedded bindings for non-Rust languages
  via stable FFI (same core); connection management/auth/TLS/type mapping/error
  handling in SDKs; deployment packaging/guides for embedded, standalone and
  clustered modes.
- **Tests:** Planned: per-SDK conformance suites against a shared protocol test
  suite; type round-trip tests across languages; auth/TLS tests; embedded
  binding safety tests; packaging smoke tests for all three modes; version
  compatibility matrix tests.
- **Acceptance criteria:** all listed SDKs implement the documented common
  protocol or embed the same core via bindings (no separate engine); type and
  error semantics match `data-types.md`/protocol spec; embedded binding memory
  safety reviewed; deployment documentation verified for each mode.
- **Dependencies:** M7/M8 protocol stability, M9 security, M12 admin surface
  for management SDK features.
- **Outstanding issues:** language binding strategy (C ABI design), SDK version
  support policy, release/publishing infrastructure, performance targets.

## M14 — Advanced functionality

- **Status:** NOT STARTED
- **Objectives:** Column-oriented storage, extensions, distributed transaction
  investigation, partitioning, expanded PostgreSQL compatibility, and other
  advanced features.
- **Implemented components:** None. Planned/evaluated: columnar storage for
  analytical workloads; extension system with sandboxing/capability model
  (OQ-18); partitioned tables; advanced indexes (full-text, spatial, vector);
  expanded PG compatibility (procedures/triggers/window functions/catalog
  surfaces); auto-maintenance/autovacuum; notifications; logical replication
  extensions; distributed transaction research (not advertised until
  implemented and proven).
- **Tests:** Planned per feature with acceptance criteria defined in dedicated
  specifications before implementation.
- **Acceptance criteria:** each feature has an approved specification, tests,
  security/resource analysis, and compatibility documentation; columnar/
  extended features do not regress row-store correctness; extension sandbox
  passes capability/isolation tests; no unproven distributed guarantees claimed.
- **Dependencies:** Prior milestones (M5–M13 as relevant).
- **Outstanding issues:** OQ-18, OQ-16, columnar format design, extension API
  and sandbox selection, distributed transaction scope, partitioning design.

---

## Cross-milestone open questions

See section 4 of
[`decisions/architecture-decision-records.md`](decisions/architecture-decision-records.md)
for OQ-01..OQ-21 with recommended directions. Questions block only their
dependent milestones.

## Verification log

Recorded by the developer after actually executing commands. Do not add entries
speculatively.

### M1 verification — 2026-12-26

Environment: Windows, `rustc 1.100.1`, `cargo 1.100.1`, `clippy 0.1.100`,
`rustfmt 1.11.0`; crate `korekudb-core` 0.1.0, edition 2024, zero external
dependencies.

| # | Command | Result |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | Passed, exit code 0 |
| 2 | `cargo check --all-targets` | Passed, exit code 0, no warnings |
| 3 | `cargo test --all-targets` | Passed, exit code 0 — 32 unit + 13 integration = **45 passed, 0 failed, 0 ignored** |
| 4 | `cargo clippy --all-targets -- -D warnings` | Passed, exit code 0, no warnings |

Notes:

- During development clippy initially reported two test-only lints
  (`needless_borrows_for_generic_args` and `type_complexity`) in
  `tests/storage_tests.rs`; both were fixed and the full command set was
  re-run successfully. The results above are from the final run.
- Unit test breakdown: `error::tests` 5, `storage::file::tests` 6,
  `storage::header::tests` 16, `storage::page::tests` 5.
- Integration test list: `creates_database_file_with_valid_header`,
  `create_rejects_zero_database_id_without_creating_a_file`,
  `create_refuses_to_overwrite_existing_files`,
  `reopens_created_database_and_preserves_header`,
  `open_rejects_short_and_non_koreku_files_without_modifying_them`,
  `open_rejects_unsupported_or_invalid_header_fields`,
  `allocates_zeroed_pages_sequentially`, `reads_and_writes_allocated_pages`,
  `rejects_invalid_page_identifiers`, `persists_pages_after_sync_and_reopen`,
  `rejects_invalid_file_lengths_without_modifying_files`,
  `open_of_missing_file_reports_io_error_with_context`,
  `create_in_missing_parent_reports_io_error`.
- `cargo test --all-targets` does not execute doc tests; the crate has no
  runnable doc-test examples at M1, so none were run or skipped silently.
- Static check: no `unwrap`, `expect`, `panic!`, `unreachable!`, or `unsafe`
  tokens exist outside `#[cfg(test)]` blocks in `src/`; `src/lib.rs` retains
  `#![forbid(unsafe_code)]`.
- Known limitations (documented in `storage-format.md` §8): no WAL, no crash
  recovery, no atomic multi-page updates, no page checksums, no directory
  locking, and direct writes are not transactional. `InvalidConfiguration` is
  defined for the error taxonomy but not yet produced by M1 code paths (no
  configurable storage component exists yet).
- Git operations: none executed during M0/M1 (no staging, commits, branches,
  or history changes).

---

### Licensing update — 2026-12-26 (owner-directed, post-M0/M1)

The project owner selected the GNU Affero General Public License, version 3
only (`AGPL-3.0-only`), as the OSS project license (ADR-0026, PRD-29).

Completed in this update (documentation/metadata only; no program behavior
changed):

- `Cargo.toml`: owner added `license = "AGPL-3.0-only"`; `cargo metadata
  --no-deps` reports the identifier.
- `LICENSE`: restored to the verbatim, unmodified official AGPLv3 text
  (661 lines, 34,523 bytes, LF; normalized SHA-256
  `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0`). The
  owner's preliminary `LICENSE` had customized two appendix template lines;
  because the license forbids modifying its text, the customization was
  removed and the owner's copyright notice (`Copyright (C) 2027
  leafstudiosDot`) was placed in `README.md` and the source headers instead.
- All 7 Rust source files (`src/lib.rs`, `src/error.rs`, `src/storage/mod.rs`,
  `src/storage/header.rs`, `src/storage/page.rs`, `src/storage/file.rs`,
  `tests/storage_tests.rs`): added copyright line,
  `SPDX-License-Identifier: AGPL-3.0-only`, and the standard AGPL notice
  adapted to version 3 only.
- `README.md`: replaced the "no license" placeholder with the AGPL-3.0-only
  license section, copyright notice, practical obligations including section
  13 network use, and dependency compatibility statement.
- `AGENTS.md`: added §13 "License and copyright compliance" and updated the
  dependency evaluation rule (§8).
- `docs/requirements.md`: added confirmed requirement PRD-29 and dependency
  license compatibility rule.
- `docs/decisions/architecture-decision-records.md`: added ADR-0026 and index
  row; updated section 3 confirmed-requirements list.
- No external dependencies and no third-party content exist, so there are no
  dependency license conflicts.

Verification re-run after the change:

| # | Command / check | Result |
|---|---|---|
| 1 | `cargo fmt --all -- --check` | Passed, exit code 0 |
| 2 | `cargo check --all-targets` | Passed, exit code 0, no warnings |
| 3 | `cargo test --all-targets` | Passed, exit code 0 — 32 unit + 13 integration = **45 passed, 0 failed, 0 ignored** |
| 4 | `cargo clippy --all-targets -- -D warnings` | Passed, exit code 0, no warnings |
| 5 | `cargo metadata --no-deps --format-version 1` | Reports `license = "AGPL-3.0-only"` |
| 6 | SPDX header scan (`src/`, `tests/`) | 7/7 Rust files carry `SPDX-License-Identifier: AGPL-3.0-only` |
| 7 | `LICENSE` integrity | Normalized SHA-256 matches official FSF `agpl-3.0.txt` (`0d96a4ff…b079abcb0`) |

Outstanding (recommended later, not required for license validity): CI license
checks (for example `cargo-deny` license policy, REUSE/SPDX validation, a
license-header check), and a `CONTRIBUTING.md` stating contribution licensing.
No Git write commands were executed.
