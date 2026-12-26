# KorekuDB System Architecture

**Status:** M0 baseline; M1 storage foundation implemented (see
`development-roadmap.md`)
**Audience:** Engine developers, administrators, SDK authors, security reviewers
**Related documents:** [`requirements.md`](requirements.md),
[`storage-format.md`](storage-format.md), [`transactions.md`](transactions.md),
[`data-types.md`](data-types.md), [`replication.md`](replication.md),
[`security.md`](security.md), [`backup-recovery.md`](backup-recovery.md),
[`sql-compatibility.md`](sql-compatibility.md), [`deployment.md`](deployment.md),
[`development-roadmap.md`](development-roadmap.md),
[`decisions/architecture-decision-records.md`](decisions/architecture-decision-records.md).

## 1. Purpose and scope

KorekuDB is an independent relational database management system written in
Rust. It owns its storage format, transaction system, query engine, network
protocol, replication system and administration ecosystem (ADR-0001).

This document describes the official product architecture: the logical
hierarchy, component decomposition, physical organization, subsystem
boundaries, and how future subsystems connect to the M1 storage foundation. It
is a target architecture; only M1 capabilities are implemented today. Sections
mark which milestone delivers each subsystem.

## 2. Architectural principles

1. **Data integrity, correctness, security, recoverability, maintainability,
   compatibility, performance, feature breadth** — in that priority order.
   Correctness is never traded for a premature optimization.
2. **One engine, all deployment modes.** Embedded, standalone and clustered
   deployments execute the same `korekudb-core` engine (ADR-0003).
3. **The core is runtime-agnostic.** Storage, transactions, catalog, types and
   SQL logic use synchronous APIs with no dependency on async runtimes,
   networking, HTTP, TLS, CLI parsing or OS service management.
4. **Formats are contracts.** Every on-disk and on-wire format is versioned,
   documented and validated. Unknown versions and feature flags are rejected
   safely; corrupt files are never silently repaired or truncated.
5. **Honest guarantees.** Durability, atomicity and consistency guarantees are
   documented per milestone and never overstated (for example, M1 page writes
   are not transactional; local ACID is not distributed consistency).
6. **Security by default.** Deny by default, TLS for remote connections, no
   secrets in metadata or logs, no custom cryptography, least privilege for
   extensions.
7. **Small dependency surface, no unsafe in the core.** Supporting crates
   require justification; `#![forbid(unsafe_code)]` applies to the core.
8. **Documentation-first for major subsystems.** WAL, MVCC, replication,
   security and backup formats are specified and reviewed before coding.

## 3. Logical hierarchy

```text
KorekuDB Instance
│   identity, cluster/security metadata, configuration, logs, temp space
│
├── Database "statolumn"          ← independently addressable unit
│   ├── Schema "public"
│   │   ├── Table "accounts"
│   │   ├── Table "ledger_entries"
│   │   └── Index, sequence, view, type, procedure, ...
│   └── Schema "reporting"
│
├── Database "paychain"
│   ├── Schema "public"
│   └── Schema ...
│
├── Database "hanny"
└── Database "admin"
```

- **Instance** — one running engine hosting N databases. It carries the
  instance identity, security/keystore references, cluster configuration and
  operational logs.
- **Database** — the unit of names, permissions, metadata, backup policy,
  replication policy and encryption key (ADR-0002). It has an immutable 16-byte
  identifier stored in metadata and storage headers.
- **Schema** — namespace for objects within a database; the unit at which
  schema-level permissions and replication policies can be configured.
- **Objects** — tables, indexes, sequences, views, materialized views, types
  (ENUM/DOMAIN/COMPOSITE), functions, procedures, triggers, extensions.

Cross-database reads are allowed when authorized; cross-database writes and
cross-database distributed transactions are prohibited initially (ADR-0014).

## 4. Deployment modes

| Mode | Process model | How the engine is used | Milestone |
|---|---|---|---|
| **Embedded** | Application process | Application links `korekudb-core` and calls its API directly; one core instance operates a data directory. | M13 (API stable), core from M1 |
| **Standalone** | Application(s) + `korekud` server | Clients connect over the native protocol or PostgreSQL wire protocol; server wraps the same core. | M8 |
| **Clustered** | Multiple `korekud` nodes | Nodes replicate via primary/replica or opt-in multi-primary policies; enrollment, discovery, failover. | M11 |

Details of process topology, configuration, CLI syntax, admin REST/dashboard and
SDK strategy are in [`deployment.md`](deployment.md). The engine core does not
know which mode is hosting it.

## 5. Logical component architecture

```text
                         ┌──────────────────────────────────────────────┐
   Clients / SDKs / CLI /│  Adapters (outside the core)                  │
   dashboard / REST      │  native protocol · PG wire · REST · CLI · WS  │
                         └───────────────────────┬──────────────────────┘
                                                 │ engine API (synchronous)
┌────────────────────────────────────────────────▼─────────────────────────┐
│ korekudb-core (no networking, no async runtime)                           │
│                                                                            │
│  ┌──────────────────────────────────────────────────────────────────────┐ │
│  │ Query layer (M7)                                                     │ │
│  │ SQL parser → binder/analyzer → planner → optimizer → executor        │ │
│  │ functions/operators · stored procedures · triggers · views (later)   │ │
│  └───────────────────────────────┬──────────────────────────────────────┘ │
│                                  │ row/tuple requests, catalog lookups    │
│  ┌───────────────────────────────▼──────────────────────────────────────┐ │
│  │ Transaction & concurrency layer (M4)                                 │ │
│  │ transaction manager · MVCC snapshots/visibility · lock manager        │ │
│  │ deadlock detection · vacuum/GC · (integrates with WAL in M2)         │ │
│  └───────┬──────────────────────┬───────────────────────┬───────────────┘ │
│          │                      │                       │                 │
│  ┌───────▼────────┐   ┌─────────▼──────────┐   ┌────────▼──────────────┐  │
│  │ Catalog & types│   │ Record/heap storage│   │ Index access methods  │  │
│  │ (M5)           │   │ (M5)               │   │ (M6) B+tree, hash,    │  │
│  │ databases,     │   │ row versions,      │   │ full-text, spatial,   │  │
│  │ schemas, DDL,  │   │ TOAST/large values │   │ vector, ...           │  │
│  │ type registry  │   │ (later)            │   │                       │  │
│  └───────┬────────┘   └─────────┬──────────┘   └────────┬──────────────┘  │
│          └──────────────────────┴───────────────────────┘                 │
│                                  │ page reads/writes                      │
│  ┌───────────────────────────────▼──────────────────────────────────────┐ │
│  │ Buffer pool & storage manager (M3)                                   │ │
│  │ page cache · eviction · dirty pages · page allocation · free space   │ │
│  └───────────────────────────────┬──────────────────────────────────────┘ │
│                                  │                                        │
│  ┌───────────────────────────────▼──────────────────────────────────────┐ │
│  │ WAL & recovery (M2)                                                  │ │
│  │ WAL records · LSNs · checkpoints · redo/undo · commit status         │ │
│  └───────────────────────────────┬──────────────────────────────────────┘ │
│                                  │                                        │
│  ┌───────────────────────────────▼──────────────────────────────────────┐ │
│  │ Storage foundation (M1, implemented)                                 │ │
│  │ StorageFile · DatabaseHeader · Page · page addressing/validation     │ │
│  └───────────────────────────────┬──────────────────────────────────────┘ │
│                                  │                                        │
│  ┌───────────────────────────────▼──────────────────────────────────────┐ │
│  │ Supporting services: data types · backup engine (M10) ·              │ │
│  │ replication state machine (M11) · security/authorization (M9)        │ │
│  └──────────────────────────────────────────────────────────────────────┘ │
└────────────────────────────────────────────────────────────────────────────┘
```

### 5.1 Query layer (M7)

Own SQL parser, binder, planner, optimizer and executor (ADR-0013). The binder
resolves names against the catalog with database/schema scoping, type-checks
with the type system, checks privileges (M9) and enforces cross-database rules
(ADR-0014). The planner builds logical and physical plans; the optimizer applies
rule- and cost-based transformations and uses execution statistics. The
executor drives iterators/operators over storage and transaction APIs. The
function/operator registry and stored procedure subsystem are engine-owned.
Compatibility details are in [`sql-compatibility.md`](sql-compatibility.md).

### 5.2 Transaction and concurrency layer (M4)

Transaction manager, snapshot/visibility logic, lock manager, deadlock
detection and vacuum (ADR-0011, [`transactions.md`](transactions.md)). It is
the only layer that decides tuple visibility. Storage and index layers expose
version-aware operations to it. Commit durability is delegated to WAL (M2).

### 5.3 Catalog and type system (M5)

The catalog stores instance → database → schema → object metadata, roles and
privileges (M9), type definitions, and statistics. The type system provides
stable type IDs, canonical serialization and SQL/native conversions
(ADR-0010, [`data-types.md`](data-types.md)). DDL is transactional once M4
exists.

### 5.4 Record storage and access methods (M5, M6)

Heap/row storage organizes tuples into pages with MVCC version metadata. Index
access methods are independent subsystems behind a common contract (ADR-0012).
Large values, TOAST-like overflow, partitioning and columnar storage are later
extensions (M14).

### 5.5 Buffer pool and storage manager (M3)

Caches pages, manages dirty/clean state, eviction, pinning and page allocation
on top of the WAL. The page/file abstraction from M1 is intentionally
unbuffered so this layer can be added without changing format or public file
semantics.

### 5.6 WAL and recovery (M2)

Write-ahead logging, commit records, checkpoints, crash recovery, and the
change stream foundation for replication and PITR. M2 specifies the WAL record
and segment formats. Until M2/M4, M1 `StorageFile` writes are direct and
non-transactional (ADR-0008).

### 5.7 Storage foundation (M1 — implemented)

The implemented core of this layer consists of:

- `storage::header::DatabaseHeader` + `HeaderError` — deterministic 4096-byte
  header encoding/decoding/validation with CRC-32/ISO-HDLC.
- `storage::page::Page` — fixed 4096-byte page with safe byte access.
- `storage::file::StorageFile` — synchronous single-file container: create-new,
  open/validate, append-allocate zeroed pages, read/write allocated pages,
  `sync_all`, strict bounds/length validation.
- `error::Error`/`Result` — centralized error model (ADR-0009).

The full binary specification is [`storage-format.md`](storage-format.md).

## 6. Physical storage architecture (ADR-0004)

KorekuDB uses a **hybrid multi-file database directory** rather than one giant
file. Canonical target layout:

```text
korekudb-data/                          # operator-selected data directory
├── instance/
│   ├── instance.meta                   # instance identity, format version, config references
│   └── security/                       # keystore references, certificates, audit spool (no plaintext secrets in meta)
├── databases/
│   └── <database-uuid>/                # stable 16-byte database identifier as directory name
│       ├── database.meta               # name, settings, backup/replication policy refs, encryption/key refs
│       ├── catalog/                    # catalog storage files
│       ├── data/                       # table/heap data files
│       ├── indexes/                    # index files
│       ├── wal/                        # WAL segments for this database
│       └── tablespaces/                # tablespace descriptors (data may live at external locations)
├── logs/                               # diagnostic logs (never secrets)
└── temporary/                          # scratch/staging (never part of durability)
```

**Justification:**

- **Small blast radius and granular maintenance.** Catalog, data, indexes, and
  WAL are separate files/directories; corruption or repair of one does not
  require rewriting one enormous file.
- **Per-database policies become physical.** Encryption keys, backup
  snapshots, replication scope, and retention are per-database; per-database
  directories let backup/copy/restore/encryption operate at that boundary.
- **WAL lifecycle isolation.** WAL segments can be recycled/archived
  independently per database and aligned with backup/PITR and replication
  positions.
- **Tablespaces and physical placement.** `tablespaces/` records tablespace
  descriptors whose files may live on different volumes or media.
- **Safe staging.** `temporary/` isolates restore verification, sorts, and
  staging so partial artifacts never contaminate live database files.
- **Stable identity.** Directories are named by immutable IDs; mutable display
  names live in metadata/catalog. Each page-oriented storage file repeats the
  owning database's 16-byte identifier in its header so files can be validated
  and associated with their database after moves/copies.

**M1 status:** only the single-file `StorageFile` header/page format exists.
The directory manager, `instance.meta`/`database.meta` formats, locking
(OQ-20), and file-role assignment (OQ-03) are later milestones. Nothing in M1
creates or deletes directories. WAL segments (M2) will define their own segment
format rather than reusing the page-file header.

## 7. Data flow example (future, end to end)

A future `INSERT` flows: adapter → parser → binder (catalog, types, privileges)
→ planner/optimizer → executor → transaction layer (assign transaction ID,
lock/visibility) → record layer (heap page modification) → index maintenance →
WAL append (M2) → buffer pool marks dirty → at commit WAL is flushed durably →
checkpoint writes pages via storage manager → `StorageFile` page writes +
`sync`. A `SELECT` flows through the same upper layers to a snapshot read of
visible tuple versions, served through the buffer pool from page files.
M1 implements only the bottom `StorageFile`/`Page`/`DatabaseHeader` primitives.

## 8. Cross-cutting-subject summaries

Each topic has a dedicated specification; this section only states how it fits
into the architecture.

| Subject | Summary | Specification |
|---|---|---|
| Transactions | Local ACID with MVCC and explicit row/table locks, four isolation levels, deadlock detection, vacuum; distributed transactions deferred. | [`transactions.md`](transactions.md), ADR-0011 |
| Types | Stable versioned IDs, canonical little-endian serialization, NULL as value state; SQL/PG aliases separate from internal IDs. | [`data-types.md`](data-types.md), ADR-0010 |
| Replication | Primary/replica default, opt-in multi-primary, instance/database/schema scope, sync/async acks, conflict policies, enrollment, discovery, quorum/witness failover, resumable initial sync. | [`replication.md`](replication.md), ADR-0015–0018 |
| Security | Users/roles/grants down to column and sequence level, password/TLS/mTLS/API keys, audit logs, envelope encryption at database/tablespace level, sandboxed extensions. | [`security.md`](security.md), ADR-0018–0020, ADR-0022 |
| Backup/recovery | Full/incremental backups, WAL-based PITR, manifests with digests, encrypted backups, verified restores, retention. | [`backup-recovery.md`](backup-recovery.md), ADR-0021 |
| Deployment/administration | Embedded/standalone/clustered modes; `korekud` server, `koreku` CLI, authenticated REST admin API, separate dashboard, SDKs over common protocol. | [`deployment.md`](deployment.md), ADR-0023 |

## 9. Crate and module boundaries

**Current workspace (M1):** one library crate `korekudb-core` (`src/lib.rs`,
`src/error.rs`, `src/storage/{mod,header,page,file}.rs`). Zero external
dependencies.

**Planned growth (do not create empty placeholder modules ahead of schedule):**

- Inside `korekudb-core`: modules for `wal`, `buffer`, `transaction`, `catalog`,
  `types`, `record`, `index`, `sql`, `backup`, `replication`, `security`
  introduced by their milestones.
- Separate crates/binaries added when their milestone starts: server
  (`korekud`), CLI (`koreku`), replication transport/admin API adapters, SDK
  bindings. They depend on `korekudb-core`, never the reverse.

**Dependency rules:** lower layers never depend on upper layers. The core must
not depend on networking, async runtimes, HTTP, CLI or TLS crates. Encryption
crates are confined to security/storage-encryption modules and used only via
approved APIs (ADR-0024).

**Public API policy:** keep `korekudb-core`'s public surface small and
intentional. Everything public is documented and covered by tests.

## 10. Reliability and failure model

- **M1 durability:** `sync()` calls `sync_all`; only synced writes are claimed
  durable. Page writes and allocation are not atomic across pages and provide
  no crash recovery. An interrupted write can leave an invalid file length or
  partially written page; reopening rejects malformed files (no auto-repair).
- **Post-M2:** WAL becomes the source of commit durability and crash recovery;
  buffer pool writes become checkpoint-driven. Until then, applications must
  treat direct storage writes as non-transactional.
- **Errors:** all failures propagate as typed errors with context; I/O and
  permission failures are never ignored. No silent truncation.
- **Concurrency (M1):** one `StorageFile` handle per file is assumed; sync
  calls are explicit. Multi-version concurrency is an M4 concern.
- **Integrity:** header CRC detects accidental corruption; page checksums,
  authenticated encryption, backup digests, and cluster authentication are
  added in later milestones (ADR-0025).

## 11. Evolution and compatibility

- Storage formats are versioned with major/minor rules (ADR-0005, ADR-0025).
  Reserved capacity is used only after a format specification defines it.
- Wire protocols and compatibility surfaces are versioned and negotiated;
  PostgreSQL compatibility is tracked feature by feature in
  [`sql-compatibility.md`](sql-compatibility.md) and never assumed.
- Catalog/schema migrations are transactional and versioned once catalogs exist.
- Breaking changes require major version bumps and documented migration paths.

## 12. Milestone alignment

Subsystem-to-milestone mapping follows the official roadmap:
M0 architecture/specifications (complete) → M1 storage foundation (complete) →
M2 WAL/crash recovery → M3 buffer pool/storage management → M4 transactions
and concurrency → M5 catalog/types/records → M6 indexing → M7 SQL/query engine
→ M8 server/protocols → M9 security → M10 backup/recovery → M11 replication and
clustering → M12 administration ecosystem → M13 SDKs/deployment → M14 advanced
functionality. Status and acceptance criteria live in
[`development-roadmap.md`](development-roadmap.md).
