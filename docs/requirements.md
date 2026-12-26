# KorekuDB Requirements Register

**Status:** M0 baseline; PRD-29 (license) added by owner decision 2026-12-26
**Source:** Project brief "KorekuDB — Master Architecture and Initial Development
Instructions" (2026-12-26), owner licensing decision (2026-12-26), plus
engineering decisions recorded in
[`decisions/architecture-decision-records.md`](decisions/architecture-decision-records.md).

This document is the authoritative register of **confirmed requirements**. It
summarizes *what* must be true and points to the document that specifies *how*.
Detailed format, protocol, and algorithm specifications live in the domain
documents so that requirements are not duplicated.

- **Confirmed requirement** — stated in the project brief / confirmed by the
  owner. Identified as `PRD-nn` or `M1-nn` below.
- **Engineering recommendation** — how the team proposes to satisfy a
  requirement; recorded as an ADR. Not a user requirement unless marked so.
- **Unresolved question** — recorded as `OQ-nn` in section 4 of the ADR
  register. Not an assumption.

## 1. Product requirements (confirmed)

| ID | Requirement | Canonical specification |
|---|---|---|
| PRD-01 | KorekuDB is an independent relational DBMS implemented in Rust. It is not a wrapper around PostgreSQL, SQLite, MySQL, RocksDB, redb, or any other database engine. Third-party libraries may be used only for supporting functionality (crypto, serialization, networking, compression, low-level primitives); no third-party database engine may be the storage or query engine. | ADR-0001, `architecture.md` |
| PRD-02 | A running KorekuDB instance hosts multiple independent databases. Each database contains multiple schemas; each schema contains tables and other objects. Example databases: Statolumn, PayChain, Hanny, internal administration. Databases have independent permissions, metadata, encryption configuration, backup policy, and replication policy where supported. | ADR-0002, `architecture.md` |
| PRD-03 | Three deployment modes: embedded (application links KorekuDB Core directly), standalone (independent server), clustered (multiple servers replicating). All modes share the same database engine; the Rust core is independent of the networking runtime. | ADR-0003, `deployment.md` |
| PRD-04 | Physical storage uses a hybrid multi-file database directory architecture (instance metadata, per-database directories with catalog/data/indexes/WAL/tablespaces, logs, temporary). Do not store every table, index and log in one giant file. Support future tablespaces and separate physical locations. The exact final layout is an engineering decision that must be documented and justified. | ADR-0004, `architecture.md`, `storage-format.md` |
| PRD-05 | KorekuDB provides its own SQL parser, binder, planner, optimizer, executor, catalog, functions/operators, and stored procedure system. | ADR-0013, `sql-compatibility.md`, `architecture.md` |
| PRD-06 | Progressive PostgreSQL compatibility: PostgreSQL-inspired dialect initially; long-term target includes common PostgreSQL syntax, data types/aliases, functions, operators, wire protocol, client driver compatibility where feasible, commonly used system catalogs, and migration support. Never claim full PostgreSQL compatibility without comprehensive testing. A compatibility matrix tracks supported / partially supported / planned / unsupported functionality. | ADR-0013, `sql-compatibility.md` |
| PRD-07 | Multiple-database queries: initially cross-database reads are allowed when authorized; cross-database writes are prohibited; cross-database distributed transactions are deferred. Future architecture may expand this. | ADR-0014, `sql-compatibility.md` |
| PRD-08 | Independent, extensible data type system. Initial types: STRING, TEXT, CHAR, VARCHAR; INT8, INT16, INT32, INT64, UINT8, UINT16, UINT32, UINT64, INT, INTEGER (INT and INTEGER initially alias signed 32-bit); FLOAT32, FLOAT64, DECIMAL (exact, explicit precision and scale); BOOL, UUID; DATE, TIME, TIMESTAMP, TIMESTAMPTZ, INTERVAL; BYTEA, BLOB; JSON, JSONB, ARRAY, ENUM, DOMAIN, COMPOSITE; INET, CIDR; VECTOR. | ADR-0010, `data-types.md` |
| PRD-09 | Type rules: NULL is a value state, not a type. Identity columns and sequences are database features, not storage types. Type identifiers are stable and versioned. Serialization is independent of host architecture with explicit endianness. Numeric overflow is handled safely; string lengths are validated. Types behave consistently across SQL, native APIs, replication, backups, and SDKs. The full type system is not implemented in M1. | ADR-0010, `data-types.md` |
| PRD-10 | KorekuDB owns its storage engine: page-based storage, file manager, page allocation, buffer pool, WAL, crash recovery, record storage, catalog storage, index storage, tablespaces, storage checksums, backup integration. Row-oriented storage is the initial default; column-oriented storage is a future capability. | `architecture.md`, `storage-format.md`, roadmap M2–M6, M14 |
| PRD-11 | Full local ACID transactions with `BEGIN`, `COMMIT`, `ROLLBACK`. Isolation levels: READ UNCOMMITTED, READ COMMITTED, REPEATABLE READ, SERIALIZABLE. MVCC is the primary concurrency mechanism, combined with explicit row locks, table locks, lock management, deadlock detection, transaction version tracking, and garbage collection of obsolete versions. Distributed transactions across nodes are a future capability and must not be advertised now. | ADR-0011, `transactions.md` |
| PRD-12 | Index types eventually supported: B+ tree, hash, composite, unique, partial, expression, full-text, spatial, vector. Each implemented as an independent subsystem where practical. | ADR-0012, roadmap M6 |
| PRD-13 | Replication is a major architectural feature and is documented before implementation. Default topology primary/replica; multi-primary only explicitly enabled by an administrator. Scope configurable at instance, database, or schema level, with policies identifying what is replicated and where. | ADR-0015, `replication.md` |
| PRD-14 | Synchronization policies: synchronous, asynchronous, configurable acknowledgment requirements, incremental replication, snapshot-based initialization, resumable transfers. Document the difference between local transaction durability and distributed replication acknowledgment. Never claim disconnected nodes provide globally consistent transactions. | ADR-0015, `replication.md` |
| PRD-15 | Multi-primary: authorized nodes accept local writes per configured availability policy; divergent changes possible while disconnected; replication history, versions, causal metadata and conflict information tracked as required. Conflict strategies: last-write-wins, version-based detection, manual resolution, application-defined resolution. Policy configurable at database/table/column level where technically safe. LWW is not a universal solution; financial/integrity-sensitive concurrent changes must not be silently discarded. Document consequences for uniqueness, foreign keys, sequences, serializable isolation and other constraints during partitions. CRDT approaches may be evaluated where appropriate. | ADR-0016, `replication.md` |
| PRD-16 | Peer discovery eventually combines static bootstrap IPs/ports, automatic LAN discovery, and optional internet-based discovery. Evaluate NAT traversal, endpoint configuration, firewalls, relays. Do not expose database ports publicly by default. Do not perform arbitrary internet scanning. | `replication.md` |
| PRD-17 | Cluster enrollment: at first-time initialization generate cluster identity, cluster authority credentials, protected initial enrollment mechanism, distinct node identities, and separate database encryption keys. Admin can securely transfer an enrollment file to another machine. Each node has its own permanent identity and revocable credentials. Temporary enrollment credentials are distinct from permanent node credentials. Per-database encryption keys supported. No unencrypted private keys or permanent cluster secrets in database metadata. Never log passwords, enrollment secrets, private keys, or encryption keys. Support revocation and rotation. | ADR-0018, `replication.md`, `security.md` |
| PRD-18 | Existing data during enrollment: if the incoming node has local database files conflicting with the joining cluster, do not overwrite automatically. Offer exactly three choices: stop enrollment; create and verify a backup copy then replace; or explicitly erase and replace. Destructive operations require explicit user confirmation. Never delete data outside the explicitly selected KorekuDB data directory. Initial enrollment does not merge unrelated existing databases. | `replication.md` |
| PRD-19 | Automatic failover based on quorum or a trusted witness; manual promotion also supported. A node must not become authorized primary solely because it cannot reach another node for some time. Protect against split-brain, stale primaries, duplicate promotion, stale replication logs, failover data loss, network partitions, revoked/compromised nodes. Document fencing and leader election. | ADR-0017, `replication.md` |
| PRD-20 | Initial synchronization: new peers receive a consistent database snapshot followed by incremental replication logs. Transfers support resume after interruption, integrity validation, authentication, encryption, progress tracking, snapshot consistency, replication position tracking. A peer is not synchronized until it has verified the snapshot and applied required changes. | `replication.md` |
| PRD-21 | Security: password authentication, user accounts, roles and grants, API keys, TLS, client certificates, node authentication, permissions at database, schema, table, column, and sequence level, cluster administration privileges, audit logs. Granular permission inheritance and revocation. | ADR-0020, `security.md` |
| PRD-22 | Encryption at rest configurable at database and tablespace level, separate keys per database. Evaluate envelope encryption, key rotation, recovery procedures, external key-management integration. Do not implement custom cryptographic algorithms. Key material must never leak through diagnostic logs or administrative interfaces. | ADR-0019, `security.md` |
| PRD-23 | Backup and recovery: full backups, incremental backups, point-in-time recovery, scheduled backups, remote destinations, backup encryption, integrity checks, restoration verification, retention policies. WAL and backup designed together. A backup is not reported successful merely because files were copied; verification that it can be restored is required. | ADR-0021, `backup-recovery.md` |
| PRD-24 | Advanced features: optimizer, execution statistics, connection pooling, stored procedures, functions, triggers, views, materialized views, foreign keys, check/unique constraints, sequences, identity columns, partitioned tables, tablespaces, notifications/events, logical replication, extensions, automatic maintenance, monitoring. Extensions have a defined permission and isolation model; no unrestricted native execution for untrusted extensions. | roadmap M6–M14, `architecture.md` |
| PRD-25 | Ecosystem: native CLI (database create/delete/inspect, user management, cluster init/enroll, peer management, backup/restore, replication status, health checks, migrations, server management) with deliberately chosen documented syntax; authenticated REST admin API (not an unrestricted DB protocol replacement); separate web dashboard that never bypasses database authorization; first-party SDKs eventually for Rust, Python, JavaScript/TypeScript, Go, Java, C# over a common documented protocol or embedded bindings. | ADR-0023, `deployment.md` |
| PRD-26 | M1 architecture must not prevent: WAL-based replication, backup and PITR, independent database encryption, database-level replication policies, multiple storage files, schema/catalog changes, database migration, recovery after unexpected shutdown. No speculative cryptographic metadata or replication behavior without a defined format and plan. | ADR-0025, `architecture.md` |
| PRD-27 | Default page size 4096 bytes; page identifiers `u64`; byte order initially little-endian; versioned database header; KorekuDB magic; header checksum CRC-32/ISO-HDLC or justified equivalent; 16-byte database identity; synchronous I/O; minimize external dependencies. Header size and data page size are separate format properties. | ADR-0005, `storage-format.md` |
| PRD-28 | Long-term priority order: data integrity, correctness, security, recoverability, maintainability, compatibility, performance, feature breadth. Correctness is not traded for premature optimization; advanced subsystems are designed and documented before implementation. | `AGENTS.md` |
| PRD-29 | **Project license (confirmed by project owner, 2026-12-26, post-M0):** KorekuDB is free software under the GNU Affero General Public License, version 3 only (`AGPL-3.0-only`). `LICENSE` at the repository root contains the verbatim, unmodified official AGPLv3 text and is never edited to carry project notices. `Cargo.toml` declares `license = "AGPL-3.0-only"`. Every Rust source file carries the copyright line, `SPDX-License-Identifier: AGPL-3.0-only`, and the standard AGPL notice (version 3 only). `README.md` documents the license and the section 13 network-use source-offer obligation. Repository documentation is under the same license unless explicitly stated otherwise. Every external dependency (direct or transitive) must be license-compatible with AGPL-3.0-only, and incompatible third-party content must not be added. | ADR-0026, `LICENSE`, `README.md`, `AGENTS.md` §13 |

## 2. Engineering decisions and open questions

Engineering choices that satisfy the requirements above (for example the exact
header field offsets, error taxonomy, MVCC variant, enrollment cryptography)
are recorded as ADRs in
[`decisions/architecture-decision-records.md`](decisions/architecture-decision-records.md).
Unresolved design questions are tracked once in section 4 of that register as
`OQ-nn`. Neither is a confirmed user requirement unless labelled as such.

## 3. Process and quality requirements (confirmed)

### 3.1 Documentation (M0)

The following documents must exist with current content:
`architecture.md`, `requirements.md`, `storage-format.md`, `data-types.md`,
`transactions.md`, `replication.md`, `security.md`, `backup-recovery.md`,
`sql-compatibility.md`, `deployment.md`, `development-roadmap.md`,
`decisions/README.md`, `decisions/architecture-decision-records.md`, plus root
`README.md` and `AGENTS.md`. Each milestone has objectives, acceptance criteria,
dependencies, and a status of `NOT STARTED`, `IN PROGRESS`, `BLOCKED`, or
`COMPLETED` in `development-roadmap.md`. A milestone is `COMPLETED` only when
acceptance tests pass and required documentation exists. M0 is completed before
M1 starts.

### 3.2 Milestones (confirmed)

Official milestones M0–M14 as defined in the brief are reproduced with
acceptance criteria in [`development-roadmap.md`](development-roadmap.md).

### 3.3 M1 scope (confirmed)

M1 implements the initial storage foundation only:

| ID | Requirement |
|---|---|
| M1-01 | Database header: structure, magic, format version, header size, page size, feature flags, 16-byte database identifier, CRC-32 checksum, reserved fields, deterministic encoding/decoding, validation. Checksum calculation documented exactly. |
| M1-02 | Page abstraction: fixed-size page, page identifier, byte access, zero-initialized construction, safe mutation, no networking/async dependency, no table record or index page formats. |
| M1-03 | Storage file operations: create, open, validate header, allocate page, read page, write page, synchronize, detect invalid lengths, reject invalid page identifiers, prevent accidental overwrite. Checked arithmetic for offsets and sizes. No silent truncation. No automatic repair. Synchronization failures reported. Document that direct page writes do not provide transactional crash recovery or atomic multi-page updates without WAL. |
| M1-04 | Centralized error handling distinguishing: invalid database files, invalid file identifiers, unsupported versions, invalid page sizes, invalid page identifiers, corrupt headers, checksum mismatch, file permission errors, I/O failures, storage operation failures, arithmetic overflow, invalid configuration. No panics for normal error handling; avoid unnecessary `unwrap`/`expect`. |
| M1-05 | Automated unit and integration tests covering at minimum: (1) valid header creation, (2) header encoding, (3) header decoding, (4) invalid magic, (5) unsupported format version, (6) unsupported page size, (7) invalid header size, (8) unsupported feature flags, (9) zero database identifier, (10) reserved field validation, (11) header checksum corruption, (12) database creation, (13) reopening, (14) page allocation, (15) page reading, (16) page writing, (17) invalid page identifier, (18) persistence after close/reopen, (19) invalid file length, (20) existing-file protection. Isolated temp files; safe cleanup. |
| M1-06 | M1 non-goals (must not be implemented): SQL parser, query execution, transactions, MVCC, buffer pool, WAL, crash recovery, B+ tree, table management, database server, networking, peer discovery, replication, authentication, encryption at rest, REST API, dashboard, SDKs. |
| M1-07 | Verification: `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings` all succeed and results are reported truthfully. |

### 3.4 Coding and dependency rules (confirmed)

- Readable, idiomatic Rust; explicit types; checked arithmetic for storage
  calculations; no unnecessary `unsafe` (none in the initial core); avoid
  unnecessary abstractions; independently testable modules; documented public
  APIs; comments where decisions are non-obvious.
- Minimize dependencies. Every new external dependency requires an explanation
  of purpose, why the standard library is insufficient, security and
  maintenance evaluation, and avoidance of duplication. No database engines or
  large frameworks. Every dependency (direct and transitive) must be
  license-compatible with AGPL-3.0-only (PRD-29, ADR-0026).
- Unknown feature flags and incompatible versions are rejected safely. No
  plaintext secrets or encryption keys in storage headers.

### 3.5 Repository and Git safety (confirmed)

- No Git write commands of any kind (see `AGENTS.md` for the list and the
  read-only commands that are allowed).
- Do not delete unrelated project files, remove existing database data
  directories, perform destructive database operations, generate real cluster
  keys/credentials, connect to production servers, or expose secrets in
  documentation.
