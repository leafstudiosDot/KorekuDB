# KorekuDB Architecture Decision Register

**Status:** Living document (current through M1 and ADR-0026)
**Process and conventions:** [`README.md`](README.md)

Each entry records the decision identifier, title, context, decision,
alternatives considered, consequences, implementation milestone, and current
status. Confirmed user requirements and engineering recommendations are labelled
separately. Open questions are collected in section 4.

## 1. Index

| ID | Title | Origin | Status | Milestone |
|---|---|---|---|---|
| [ADR-0001](#adr-0001--independent-rust-database-engine) | Independent Rust database engine | Confirmed requirement | Accepted | All |
| [ADR-0002](#adr-0002--instancedatabaseschema-hierarchy) | Instance–database–schema hierarchy | Confirmed requirement | Accepted | M0, M5 |
| [ADR-0003](#adr-0003--single-core-engine-for-all-deployment-modes) | Single core engine for all deployment modes | Confirmed requirement | Accepted | M0, M8, M13 |
| [ADR-0004](#adr-0004--hybrid-multi-file-database-directory-layout) | Hybrid multi-file database directory layout | Confirmed target, engineering layout | Accepted | M0, M5 |
| [ADR-0005](#adr-0005--storage-file-format-version-10) | Storage file format version 1.0 | Confirmed starting decisions, engineering details | Accepted, implemented in M1 | M1 |
| [ADR-0006](#adr-0006--database-identity-and-header-confidentiality) | Database identity and header confidentiality | Engineering recommendation | Accepted, implemented in M1 | M1, M5 |
| [ADR-0007](#adr-0007--page-addressing-allocation-and-derived-page-count) | Page addressing, allocation and derived page count | Engineering recommendation | Accepted, implemented in M1 | M1 |
| [ADR-0008](#adr-0008--synchronous-io-and-durability-without-wal) | Synchronous I/O and durability without WAL | Confirmed (sync I/O), engineering (handle semantics) | Accepted, implemented in M1 | M1 |
| [ADR-0009](#adr-0009--centralized-error-model) | Centralized error model | Confirmed categories, engineering shape | Accepted, implemented in M1 | M1 |
| [ADR-0010](#adr-0010--data-type-identifiers-and-canonical-serialization) | Data type identifiers and canonical serialization | Confirmed rules, proposed registry | Proposed (IDs frozen at M5) | M5 |
| [ADR-0011](#adr-0011--mvcc-and-local-acid-transactions) | MVCC and local ACID transactions | Confirmed requirements, proposed mechanisms | Accepted (requirements), Proposed details | M4 |
| [ADR-0012](#adr-0012--independent-index-subsystems) | Independent index subsystems | Confirmed requirement | Accepted | M6 |
| [ADR-0013](#adr-0013--own-sql-engine-with-progressive-postgresql-compatibility) | Own SQL engine with progressive PostgreSQL compatibility | Confirmed requirement | Accepted | M7, M8, M14 |
| [ADR-0014](#adr-0014--cross-database-query-policy) | Cross-database query policy | Confirmed requirement | Accepted | M7, M8 |
| [ADR-0015](#adr-0015--replication-topology-scope-and-acknowledgment) | Replication topology, scope and acknowledgment | Confirmed requirements, proposed protocol | Accepted (requirements), Proposed protocol | M11 |
| [ADR-0016](#adr-0016--multi-primary-conflict-handling) | Multi-primary conflict handling | Confirmed requirements, proposed defaults | Accepted (requirements), Proposed details | M11 |
| [ADR-0017](#adr-0017--failover-quorum-and-fencing) | Failover, quorum and fencing | Confirmed requirements, proposed mechanisms | Accepted (requirements), Proposed mechanisms | M11 |
| [ADR-0018](#adr-0018--cluster-enrollment-node-identity-and-key-hierarchy) | Cluster enrollment, node identity and key hierarchy | Confirmed requirements, proposed mechanisms | Accepted (requirements), Proposed crypto design | M9, M11 |
| [ADR-0019](#adr-0019--encryption-at-rest-and-key-management) | Encryption at rest and key management | Confirmed requirements, proposed design | Accepted (requirements), Proposed design | M9 |
| [ADR-0020](#adr-0020--authentication-and-authorization-model) | Authentication and authorization model | Confirmed requirements, proposed design | Accepted (requirements), Proposed design | M9 |
| [ADR-0021](#adr-0021--backup-pitr-and-restore-verification) | Backup, PITR and restore verification | Confirmed requirements, proposed design | Accepted (requirements), Proposed design | M10 |
| [ADR-0022](#adr-0022--extension-isolation-and-permission-model) | Extension isolation and permission model | Confirmed constraint, proposed design | Proposed | M14 |
| [ADR-0023](#adr-0023--administration-ecosystem-and-sdk-strategy) | Administration ecosystem and SDK strategy | Confirmed scope, proposed syntax | Accepted (scope), Proposed details | M12, M13 |
| [ADR-0024](#adr-0024--dependency-unsafe-code-and-milestone-governance) | Dependency, unsafe-code and milestone governance | Confirmed rules, engineering enforcement | Accepted | All |
| [ADR-0025](#adr-0025--storage-format-evolution-and-future-hooks) | Storage format evolution and future hooks | Confirmed constraint, engineering plan | Accepted | All |
| [ADR-0026](#adr-0026--project-license-gnu-agpl-30-only) | Project license: GNU AGPL-3.0-only | Confirmed project-owner decision (2026-12-26) | Accepted | All |

## 2. Architecture decisions

### ADR-0001 — Independent Rust database engine

- **Origin:** Confirmed requirement (PRD-01).
- **Status:** Accepted.
- **Implementation milestone:** All milestones.
- **Related requirements:** PRD-01, PRD-28.

**Context:** KorekuDB must be a relational database platform owned end to end:
storage format, transaction system, execution engine, protocol, replication and
administration. Reusing an existing engine would compromise independence,
format ownership, and long-term compatibility control.

**Decision:** KorekuDB is implemented from scratch in Rust. Supporting crates
may be used for cryptography, serialization, networking, compression and other
low-level primitives after dependency evaluation (ADR-0024). No third-party
database engine, embedded database library, or storage engine (for example
SQLite, RocksDB, redb, LMDB, sled) may back storage, indexing, transactions, or
query execution. Storage reads, formats and writes and queries originate in
KorekuDB code.

**Alternatives considered:** Wrapping PostgreSQL (rejected: not independent,
protocol/catalog coupling); using an embedded KV store (rejected: gives away
the storage and transaction core, locks in foreign formats); using an existing
SQL parser/planner crate (rejected: compatibility and control concerns; may be
reconsidered only for low-level primitives).

**Consequences:** More work per milestone, but full control over format,
security, and compatibility. Every dependency must be justified against this
rule. Compatibility claims must be validated by our own tests.

---

### ADR-0002 — Instance–database–schema–object hierarchy

- **Origin:** Confirmed requirement (PRD-02).
- **Status:** Accepted.
- **Implementation milestone:** M0 (documented), M5 (implemented).
- **Related requirements:** PRD-02, PRD-07.

**Context:** One KorekuDB instance serves multiple applications/services. Each
needs isolated metadata, permissions and policies without running a separate
server per service.

**Decision:** The logical hierarchy is fixed:

```text
KorekuDB Instance
└── Database (independent permissions, metadata, encryption, backup and replication policy)
    └── Schema
        └── Tables and other objects (views, sequences, indexes, types, procedures, ...)
```

Databases are addressed by name within an instance and carry an immutable
16-byte database identifier in metadata and storage headers. Object references
are qualified as `database.schema.object` where cross-database access is
allowed. Cross-database writes are prohibited initially (ADR-0014).

**Alternatives considered:** One database per server process (rejected: loses
multi-tenant efficiency and the stated product requirement); flat namespace of
schemas without databases (rejected: weak isolation boundary for permissions,
encryption, backup and replication policies).

**Consequences:** Every subsystem that touches stored objects must carry a
database context. System catalogs, WAL, and replication policy resolution are
database-aware. Cross-database references need explicit authorization.

---

### ADR-0003 — Single core engine for all deployment modes

- **Origin:** Confirmed requirement (PRD-03).
- **Status:** Accepted.
- **Implementation milestone:** M0 (documented), M8 (server), M13 (SDK/deployment).
- **Related requirements:** PRD-03, PRD-25.

**Context:** Embedded, standalone and clustered deployments must behave
identically and share one engine. The core must not depend on an async runtime
or network stack.

**Decision:** All engine logic lives in the Rust core library (`korekudb-core`
initially). The core performs synchronous, blocking I/O and has no dependency
on networking, async runtimes, TLS, CLI or HTTP crates. Embedded mode calls the
core API directly in-process. Standalone and clustered modes run server
binaries that wrap the same core with protocol listeners and connection
management. Future crates (server, CLI, replication transport, admin API,
language bindings) depend on the core, never the reverse.

**Alternatives considered:** Separate embedded/server engines (rejected:
semantic drift, double implementation); embedding async runtime in core
(rejected: couples engine to runtime, bloats embedded footprint); implementing
SQL only in the server (rejected: breaks embedded mode parity).

**Consequences:** Concurrency inside the core must be runtime-agnostic (locks,
threads later, or explicit synchronous APIs wrapped by executors). Networked
features (PG wire, REST, replication transport) are adapters over core APIs.
Module boundary violations are review blockers.

---

### ADR-0004 — Hybrid multi-file database directory layout

- **Origin:** Confirmed target (PRD-04); specific directory layout and file
  naming are engineering recommendations.
- **Status:** Accepted.
- **Implementation milestone:** M0 (documented); directory manager not
  implemented in M1 (deferred to M3/M5); storage file primitive in M1.
- **Related requirements:** PRD-04, PRD-26.

**Context:** A single monolithic database file concentrates corruption and lock
contention, complicates per-database encryption/backup, and prevents placing
large indexes or tablespaces on separate volumes. KorekuDB needs a documented
target layout without implementing the full directory manager in M1.

**Decision:** The official target layout (relative to a data directory chosen
by the operator) is:

```text
korekudb-data/
├── instance/
│   ├── instance.meta          # instance identity, format version, config references
│   └── security/              # keystore references, certificates, audit spool (no plaintext secrets in meta)
├── databases/
│   └── <database-uuid>/
│       ├── database.meta      # database identity, settings, encryption/key references
│       ├── catalog/           # catalog storage files
│       ├── data/              # table/heap data files
│       ├── indexes/           # index storage files
│       ├── wal/               # write-ahead log segments for this database
│       └── tablespaces/       # tablespace descriptors (actual tablespace paths may be external)
├── logs/                      # server/engine diagnostic logs (never secrets)
└── temporary/                 # scratch space (sort runs, staging, restore verification)
```

Design rules:

- Metadata is split into small files (`instance.meta`, `database.meta`,
  catalog) rather than one global header file.
- Per-database directories are named by the database's stable identifier, not
  by its mutable name; display names live in the instance catalog/metadata.
- Page-oriented database files use the versioned storage file format
  (ADR-0005). Every such file carries the owning database's 16-byte identifier
  in its header. In M1 the format is single-file and has no file-role field;
  file roles are expressed by directory/location and per-role format evolution
  (OQ-03).
- WAL segments (M2) have their own segment format and header, designed to
  reference the owning database and timeline; they are not page files.
- Tablespaces may store data outside the main database directory; the
  `tablespaces/` descriptor area records their locations and policies.
- Logs and temporary files are never part of durability guarantees and must
  not contain secrets.
- Nothing outside the operator-selected KorekuDB data directory may be deleted
  by these subsystems.

**Alternatives considered:** Single monster file (rejected by requirement and
for encryption/backup granularity); one file per table from day one (deferred:
simpler heap file layout first, tablespaces later); directory-per-schema
(rejected: schema is a catalog concept; moving objects between schemas would
move files).

**Consequences:** M1 implements only the reusable `StorageFile` page-file
primitive and its header; it does not create the directory tree. The instance
and database directory managers need locking (one writer per data directory
initially), migration/versioning of metadata files, and path validation. The
exact per-file layout inside subdirectories remains open (OQ-03).

---

### ADR-0005 — Storage file format version 1.0

- **Origin:** Confirmed starting decisions (PRD-27, M1-01); field offsets,
  validation order and compatibility rules are engineering decisions.
- **Status:** Accepted; implemented by M1.
- **Implementation milestone:** M1.
- **Related requirements:** PRD-27, M1-01, M1-03; ADR-0025.

**Context:** M1 requires a concrete, deterministic, versioned binary format
that can be validated safely and evolved for WAL, encryption, backup, and
multiple file roles. An initial draft format already existed in
`docs/storage-format.md` and `src/storage/header.rs`; it was reviewed before
finalization.

**Decision:** Format version 1.0 (full specification in
[`storage-format.md`](../storage-format.md)):

- Header size 4096 bytes at file offset 0; data pages 4096 bytes. Both are
  independent fields and properties. Page data starts immediately after the
  header (page 0 at offset 4096).
- All multi-byte integers are little-endian.
- Header fields: 8-byte ASCII magic `KOREKUDB` at offset 0; major version
  `u16` (1) at 8; minor version `u16` (0) at 10; header size `u32` (4096) at
  12; page size `u32` (4096) at 16; feature flags `u32` at 20; 16-byte
  database identifier at 24; CRC-32/ISO-HDLC checksum `u32` at 40; reserved
  bytes 44..4095 must be zero.
- Checksum is CRC-32/ISO-HDLC (reflected polynomial `0xEDB88320`, init
  `0xFFFFFFFF`, final XOR `0xFFFFFFFF`) over the entire 4096-byte header with
  the checksum field bytes zeroed, stored little-endian at offset 40.
- Decode validation order: slice length, magic, checksum, major version,
  minor version, header size, page size, feature flags, database identifier,
  reserved bytes. A header whose checksum does not match is reported as
  corruption rather than as a semantic error.
- Version rules: a different major version is rejected; a newer minor version
  is rejected; reserved bytes and unknown feature flag bits are rejected in
  1.0. No optional feature bits are defined in 1.0 (`FEATURE_FLAGS = 0`).
- Reserved bytes 44..4095 are the only forward-extension space inside the
  header. Assigning them (or adding feature flags) requires a version change
  and an updated specification; adding meaning to reserved bytes in a
  backward-compatible way requires a minor version bump accepted by readers
  that understand it.
- File length must be exactly `header_size + page_count * page_size`
  (`page_count >= 0`); page count is derived from file length in 1.0.
  A header-only file (0 pages) is valid.

**Alternatives considered:** Storing page count in the header (deferred:
creates a second source of truth that can diverge after a crash without WAL;
derived length is self-validating); big-endian fields (rejected: starting
decision is little-endian); 8 KiB pages (deferred: M1 default is 4096 which
also bounds header size to one page); using an external serialization format
like JSON/MessagePack for the header (rejected: non-deterministic encoding,
unnecessary dependency, weaker corruption detection); checksum only over
non-zero fields (rejected: reserved-byte corruption would go undetected);
semantic validation before checksum (rejected: bit rot in a version field
would be misreported as an unsupported version).

**Consequences:** Deterministic golden encoding is testable. Any future field
requires versioning and documentation. Page checksums, encryption metadata,
file roles and page-count caching are not in 1.0 and must arrive through
versioned evolution (ADR-0025). Header checksum detects accidental corruption
only, not malicious tampering or authenticity.

---

### ADR-0006 — Database identity and header confidentiality

- **Origin:** Engineering recommendation implementing PRD-27 / M1-01;
  cryptographic generation of identifiers is required by PRD-17 for later
  milestones.
- **Status:** Accepted; M1 implements storage and validation.
- **Implementation milestone:** M1 (header field), M5+ (identity generation in
  creation layer).
- **Related requirements:** PRD-17, PRD-22, PRD-27; OQ-01, OQ-02.

**Context:** Files need a stable identity that survives renames, copies and
moves, and that tooling can use to associate files with a database. The header
is plaintext and checksummed but not authenticated or encrypted.

**Decision:** Each storage file header carries a caller-supplied 16-byte
database identifier. It must not be all zeroes. The header serializer validates
and preserves it; it does not generate it. Identifier generation belongs to the
database creation layer and must use a cryptographically secure random source
(recommended format: UUIDv4 / RFC 9562 random 128-bit value) so identifiers are
unique and unguessable-by-accident; the specific dependency (`getrandom` or
equivalent OS CSPRNG wrapper) is decided before M5 (OQ-01). The identifier is
not a secret. No passwords, keys, enrollment tokens, or encryption material may
ever be stored in the header. Future encryption metadata (key identifiers,
cipher suites) may be added only through versioned format evolution and must
never contain key material (ADR-0025).

**Alternatives considered:** Generating IDs inside the header module with a
custom PRNG (rejected: no custom crypto; header layer should stay pure and
deterministic for tests); sequential 64-bit IDs (rejected: collision risk when
files are moved/merged across instances and backups; 16 bytes chosen);
UUIDv7/time-ordered IDs (possible alternative, OQ-01; no strong need for
ordering because database identity is not a sort key).

**Consequences:** Callers (tests now, catalog/administrators later) own ID
uniqueness. Duplicate-ID detection across a data directory belongs to the
directory/catalog manager (later milestone). Encrypted databases will need
format evolution because M1 headers are always readable plaintext.

---

### ADR-0007 — Page addressing, allocation and derived page count

- **Origin:** Engineering recommendation implementing PRD-27, M1-02, M1-03.
- **Status:** Accepted; implemented by M1.
- **Implementation milestone:** M1.
- **Related requirements:** M1-02, M1-03; OQ-03, OQ-05, OQ-06.

**Context:** M1 needs a concrete page model, allocation policy, and bounds
checking that are safe, simple, and do not preclude future free-space
management, page checksums, or multi-file layouts.

**Decision:**

- Data pages are fixed 4096-byte blocks. Page identifiers are `u64` starting at
  0 for the first page after the header. Offset of page `p` is
  `HEADER_SIZE + p * PAGE_SIZE` computed with checked arithmetic in `u64`.
- `Page` is an owned, fixed-size, zero-initializable byte block with safe
  immutable/mutable byte access and checked construction from a byte slice. It
  has no record or index semantics and no trailing metadata.
- The allocated page count is derived from the validated file length
  (`(len - HEADER_SIZE) / PAGE_SIZE`). Allocated page IDs are contiguous from
  `0` to `page_count - 1`; there is no free list or sparse allocation in 1.0.
- Allocation appends exactly one zero-initialized page at the current end of
  file and returns its new page ID. It does not force a sync; durability
  requires an explicit `sync`.
- Reads and writes require `page_id < page_count`; otherwise
  `Error::InvalidPageId` is returned and no I/O is attempted. Writes accept only
  a `Page` (already exactly one page long).
- Page checksums, page type tags, free-space maps, and checksummed allocation
  metadata are deferred to later milestones (ADR-0025) and must not be
  implemented speculatively in M1.

**Alternatives considered:** Storing page count in the header (rejected in
ADR-0005); sparse page IDs with an allocation map (deferred: WAL and recovery
must make allocation atomic first); dynamically sized pages (rejected: fixed
size simplifies addressing, buffer pool and I/O alignment); supporting
variable page sizes now (rejected: 1.0 supports 4096 only; field is preserved
for future versions).

**Consequences:** File growth is sequential; all pages are reachable. A failed
append I/O may leave the file in a state that fails length validation on
reopen; the error is reported, no automatic repair is attempted. Free-space
reuse will require format/WAL work in M2/M3/M5.

---

### ADR-0008 — Synchronous I/O and durability without WAL

- **Origin:** Confirmed (synchronous I/O, M1-03 reporting rules); engineering
  recommendation for handle semantics.
- **Status:** Accepted; implemented by M1.
- **Implementation milestone:** M1 (M2 adds WAL and recovery).
- **Related requirements:** M1-03, PRD-26.

**Context:** M1 is the storage foundation before WAL. The API must be honest
about durability and crash behaviour and avoid implying transactional
guarantees that do not exist yet.

**Decision:** `StorageFile` wraps a single synchronous read/write `std::fs::File`
handle. Operations use explicit offsets with checked arithmetic and `&mut self`
for reads/writes. `open` requires read and write permission. `create` refuses
to overwrite an existing path (atomic create-new) and writes and syncs the
header before returning. `sync` calls `sync_all` and propagates failures.
Direct page writes are **not** transactional, **not** atomic across pages, and
**not** crash-recoverable: a crash or partial write can leave pages or file
lengths inconsistent, and `open` rejects invalid files instead of repairing
them. No implicit sync is performed on writes or allocation. I/O errors are
never ignored. A failure during `create` after file creation may leave the
partially created file on disk; callers can inspect and remove it. Exclusive
ownership of a storage file by one `StorageFile` instance is assumed during
M1; the OS-level data-directory locking policy arrives with the directory
manager.

**Alternatives considered:** mmap-based I/O (rejected for M1: platform-specific
unsafe, crash semantics harder to reason about); async I/O (rejected: core must
be runtime-independent; synchronous is the confirmed starting point);
`sync_data` instead of `sync_all` (rejected: metadata such as file length must
be durable after allocation); auto-sync on every write (rejected: hides
durability cost and still does not provide atomicity); buffered writer caching
(deferred to buffer pool M3).

**Consequences:** Callers wanting persistence must call `sync` before treating
writes as durable. Multi-page atomicity and crash recovery arrive in M2/M4.
Later buffer pool APIs may change `&mut self` usage but not the on-disk format.

---

### ADR-0009 — Centralized error model

- **Origin:** Confirmed error categories (M1-04); engineering recommendation
  for enum shape and I/O mapping.
- **Status:** Accepted; implemented by M1.
- **Implementation milestone:** M1.
- **Related requirements:** M1-04.

**Context:** Callers must distinguish malformed files, unsupported versions,
invalid arguments, permission problems, I/O failures, and arithmetic overflow
without string matching, and without panicking in production paths.

**Decision:** A single `korekudb_core::error::Error` enum (re-exported) is the
crate's error type with `pub type Result<T> = std::result::Result<T, Error>`.
Header validation errors keep their own `HeaderError` enum wrapped as
`Error::Header(HeaderError)`; distinct header failures (magic, versions, header
size, page size, feature flags, database ID, reserved bytes, checksum) remain
individually matchable. Other variants: `InvalidFileLength`, `InvalidPageId`,
`InvalidPageSize`, `InvalidConfiguration`, `ArithmeticOverflow`,
`FileAlreadyExists`, `PermissionDenied`, and `Io`; the last two carry the
operation, path and underlying `io::Error`. `io::ErrorKind::PermissionDenied`
is mapped to `PermissionDenied`, `AlreadyExists` during create-new to
`FileAlreadyExists`, all other OS errors to `Io`. `Display` and
`std::error::Error::source` are implemented; tests match error variants with
`matches!` rather than relying on string comparison (with dedicated tests for
`Display` formatting). No `unwrap`/`expect` in library production code; panics are
not used for recoverable conditions; no `thiserror`/`anyhow` dependency is
needed for M1.

**Alternatives considered:** Separate error types per module without a crate
error (rejected: callers need one result type); `Box<dyn Error>` (rejected:
loses matchable structure); `anyhow`/`thiserror` crates (rejected for M1 to
keep dependencies at zero; manual impl is small and stable).

**Consequences:** Adding error variants is a public API change; keep them
meaningful and documented. `Error` is not `Clone`/`PartialEq` because it may
wrap `io::Error`; tests match variants/fields.

---

### ADR-0010 — Data type identifiers and canonical serialization

- **Origin:** Confirmed rules (PRD-08, PRD-09); numeric ID registry,
  serialization layout and limits are proposed engineering design.
- **Status:** Proposed (to be frozen with the catalog in M5).
- **Implementation milestone:** M5 (not implemented in M1).
- **Related requirements:** PRD-08, PRD-09; OQ-07, OQ-08, OQ-09, OQ-16.
- **Full specification:** [`data-types.md`](../data-types.md).

**Context:** Types must be independent of host architecture and Rust layout,
stable across versions, usable by SQL, native APIs, replication, backups and
SDKs, and extensible for ENUM/DOMAIN/COMPOSITE and future types.

**Decision:** Every type has a 32-bit stable numeric identifier allocated from
a versioned registry with non-overlapping ranges (0 = invalid/reserved; built-in
scalars in `0x0000_0001..=0x0000_0FFF`; reserved built-in space; catalog-assigned
user/extension types from `0x0001_0000..=0x7FFF_FFFF`; upper range reserved).
IDs are never reused; built-in IDs are frozen when the M5 catalog format is
finalized. Parameterized types (VARCHAR(n), DECIMAL(p,s), ARRAY, VECTOR,
ENUM, DOMAIN, COMPOSITE) carry parameters in the catalog/type descriptor, and
their serialized values are length-delimited. Canonical value serialization is
architecture-independent, packed (no padding), little-endian for fixed-width
integers/floats, IEEE 754 for FLOAT32/FLOAT64, RFC 9562 byte order for UUID,
explicit defined layouts for temporal types, DECIMAL, JSON/JSONB, network
types and VECTOR. NULL is represented by a record-level null bitmap, never as a
type ID or sentinel value. SQL aliases (`INT`, `INTEGER` → INT32; `BLOB` →
BYTEA; `TEXT` → STRING representation, among others) are documented in the
data-types specification; `BIGSERIAL`/identity/sequences are catalog features,
not storage types.

**Alternatives considered:** Hash-based or string type names in persisted data
(rejected: unstable across renames/locales/versions); Rust enum discriminants
without explicit numbers (rejected: compiler-controlled, not a format
contract); host `repr(C)` memory dumps (rejected: padding, endianness, UB
risk); PostgreSQL OIDs as KorekuDB type IDs (rejected: PG OIDs are not ours to
allocate, collide with extension OIDs; a separate PG compatibility mapping
table will be used on the wire).

**Consequences:** Type registry updates require documentation and a format
version decision where encodings change. SDKs and replication can rely on the
canonical encodings. Details remain open until M5 (OQ-07 through OQ-09).

---

### ADR-0011 — MVCC and local ACID transactions

- **Origin:** Confirmed requirements (PRD-11); isolation implementation
  variants and internal representations are proposed.
- **Status:** Accepted requirements; implementation details Proposed.
- **Implementation milestone:** M4 (M2/M3 provide WAL and buffer pool
  prerequisites).
- **Related requirements:** PRD-11, PRD-07, PRD-14.
- **Full specification:** [`transactions.md`](../transactions.md).

**Context:** KorekuDB needs local ACID transactions with four named isolation
levels, MVCC plus explicit locking, deadlock detection, and garbage
collection. Distributed transactions are explicitly out of scope for local
ACID and cross-database writes are prohibited initially.

**Decision:** Local transactions use MVCC as the primary concurrency mechanism:
row versions carry transaction metadata (inserting/deleting transaction IDs),
each statement/transaction reads using a snapshot, and a commit-status store
plus WAL decide visibility. `BEGIN`, `COMMIT`, `ROLLBACK` are supported in SQL
and native APIs. Isolation levels: READ COMMITTED uses a statement snapshot;
REPEATABLE READ uses a transaction snapshot (snapshot isolation, prevents
non-repeatable reads and phantoms, allows write skew); SERIALIZABLE uses
serializable snapshot isolation with dangerous-structure detection and abort
(proposed; final algorithm decided in M4); READ UNCOMMITTED is accepted by the
parser but, because MVCC never exposes uncommitted versions, behaves with the
same visibility as READ COMMITTED and is documented as such (recommended, OQ-10).
Explicit row locks (`FOR UPDATE`/`FOR SHARE` families) and table locks are
managed by a lock manager with wait queues and deadlock detection; lock
timeouts and escalation are configured/documented in M4. Transaction IDs are
64-bit; wraparound and vacuum strategy are specified in M4. Obsolete row
versions are reclaimed by garbage collection once no snapshot, replication
position, or backup horizon needs them. Transaction identifiers, tuple
metadata, snapshot representation, and on-disk placement are internal formats
specified before M4 implementation. Distributed transactions across nodes are
not part of local ACID and are not advertised (M14 investigation only).

**Alternatives considered:** Lock-based only with no MVCC (rejected by
requirement); SERIALIZABLE via strict two-phase locking (possible but conflicts
with MVCC-first direction; SSI proposed); exposing uncommitted data for READ
UNCOMMITTED (rejected: inconsistent with MVCC and PG-like semantics; OQ-10);
PostgreSQL/InnoDB binary tuple layouts (rejected: intentional independence).

**Consequences:** Storage and index pages must eventually carry MVCC metadata
(M4/M5/M6). Vacuum interacts with long-running transactions and replication
(M11). Durability of commits depends on WAL (M2); M1 page writes give none of
these guarantees.

---

### ADR-0012 — Independent index subsystems

- **Origin:** Confirmed requirement (PRD-12).
- **Status:** Accepted (scope); formats deferred to M6.
- **Implementation milestone:** M6.
- **Related requirements:** PRD-12, PRD-24.

**Context:** Different index types have different page layouts, concurrency
rules and maintenance needs. KorekuDB must eventually support B+ tree, hash,
composite, unique, partial, expression, full-text, spatial and vector indexes.

**Decision:** Each index family is an independent subsystem behind a common
access-method contract, with its own on-disk format specification and tests.
The default ordered index is a KorekuDB B+ tree; hash, full-text, spatial and
vector indexes are separate implementations. Composite/unique/partial/expression
indexes are catalog/executor features built on access methods. Index pages are
stored in index files under the database's `indexes/` area (or a tablespace) and
use the storage file format once index page formats are specified. No index
format is implemented in M1.

**Alternatives considered:** A single generalized index framework (rejected:
premature abstraction); adapting an external index crate as the default B+ tree
(rejected in M1 planning: index formats and WAL integration are core; revisit
only for non-core algorithms with explicit evaluation).

**Consequences:** Each index type needs its own format spec, WAL integration,
and consistency checks. M1's page/file abstractions are deliberately
index-agnostic.

---

### ADR-0013 — Own SQL engine with progressive PostgreSQL compatibility

- **Origin:** Confirmed requirement (PRD-05, PRD-06).
- **Status:** Accepted; implementation roadmap M7/M8/M14.
- **Implementation milestone:** M7 (SQL engine), M8 (protocols), M14 (extended
  compatibility).
- **Related requirements:** PRD-05, PRD-06, PRD-24; OQ-13.
- **Full specification:** [`sql-compatibility.md`](../sql-compatibility.md).

**Context:** Users expect PostgreSQL-like SQL and tooling, but KorekuDB must
own its engine and must not overstate compatibility.

**Decision:** KorekuDB implements its own SQL parser, binder, planner,
optimizer, executor, catalog and function/operator system, using a
PostgreSQL-inspired dialect. PostgreSQL compatibility is progressive and
evidence-based: each feature in the compatibility matrix is marked
Supported/Partial/Planned/Unsupported based on implemented and tested
behaviour. Long-term targets include common PG syntax, type aliases, common
functions/operators, PG wire protocol v3 with SCRAM-SHA-256 and TLS (M8),
commonly used `pg_catalog` views, and migration tooling. PostgreSQL OIDs are
used only in the PG compatibility surface via a mapping table, not as internal
type IDs. KorekuDB never reads/writes PostgreSQL data files and does not promise
binary ABI compatibility for PostgreSQL C extensions (unsupported). No claim of
"PostgreSQL compatible" is made beyond what the matrix and tests prove.

**Alternatives considered:** SQLite syntax compatibility (rejected: weaker
procedural/type ecosystem; PG target chosen by requirement); forking or
embedding PostgreSQL (rejected by ADR-0001); cloning every PG extension ABI
(deferred/unsupported: unsafe and out of scope).

**Consequences:** M7 must specify grammar subsets, type resolution, catalog
views and error codes before implementation. M8 wire compatibility will be
tested against real client drivers. Compatibility documentation is updated in
the same change as behaviour.

---

### ADR-0014 — Cross-database query policy

- **Origin:** Confirmed requirement (PRD-07).
- **Status:** Accepted.
- **Implementation milestone:** M7 (binder/executor rules), M8 (protocol).
- **Related requirements:** PRD-02, PRD-07, PRD-11.

**Context:** A single instance hosts multiple databases for different services.
Occasional read-only reporting across databases is useful, while writes across
databases would require distributed atomicity that local ACID does not offer.

**Decision:** Initially, cross-database `SELECT` reads are allowed only when
the caller is authorized on both databases (and on the referenced schema and
objects). Cross-database writes (INSERT/UPDATE/DELETE/DDL/sequence use/etc.)
are rejected at bind/analysis time with a clear error. Cross-database
distributed transactions are deferred. Any future expansion (e.g., atomic
cross-database writes) requires a new ADR and explicit capability signaling.
Within a single database, schemas are joined normally by the local engine.

**Alternatives considered:** Fully isolated databases with no cross reads
(rejected: requirement allows authorized reads); federated distributed
transactions now (rejected: explicitly deferred); allowing single-statement
write forwarding (rejected: breaks atomicity expectations and is still a
cross-database write).

**Consequences:** The SQL binder must track database scopes and permissions per
referenced object; the wire protocol must reject cross-database write attempts
consistently; replication (M11) replicates per database and never assumes
cross-database transactions.

---

### ADR-0015 — Replication topology, scope and acknowledgment

- **Origin:** Confirmed requirements (PRD-13, PRD-14, PRD-20); protocol,
  metadata and scoped-stream mechanics are proposed engineering design.
- **Status:** Accepted requirements; protocol Proposed.
- **Implementation milestone:** M11 (M2/M10 provide WAL and snapshots).
- **Related requirements:** PRD-13, PRD-14, PRD-19, PRD-20; OQ-14.
- **Full specification:** [`replication.md`](../replication.md).

**Context:** Clustered deployment requires configurable replication scope and
synchronization while never misrepresenting consistency or durability
guarantees.

**Decision:** Default topology is primary/replica; multi-primary requires an
explicit administrator-enabled setting (ADR-0016). Replication policies select
targets and scope at instance level (all databases), database level, or schema
level (inside a database); each policy names what is replicated and where.
Policies are configurable per database and identify targets, synchronization
mode, acknowledgment requirements, and conflict policy references. Both
synchronous and asynchronous replication are supported: local commit durability
means the local WAL is flushed durably; replication acknowledgment is a
separate step (e.g., `synchronous_commit`-style levels: local, remote flush,
quorum) and is reported distinctly. Synchronous replication waits for the
configured remote acknowledgment before reporting commit success; asynchronous
replication may lose recent commits on failover. Global consistency across
disconnected nodes is never claimed; a node only accepts writes under its
configured availability policy. Initial synchronization uses a
WAL-consistent snapshot pinned at a log position followed by incremental
streaming, with resumable transfer, integrity validation, authentication,
encryption in transit, progress tracking, and position tracking; a replica is
"Synchronized" only after snapshot verification and catch-up. Full protocol
(logical change stream vs physical WAL, change capture, origin/LSN metadata,
DDL and scoped filtering) is specified and reviewed before M11 coding.

**Alternatives considered:** Physical WAL shipping only (simplest for full
instances, but cannot express schema-scoped policies; a logical stream is
needed for scoped replication); logical only (harder to keep physical
consistency for full-instance replicas); synchronous-only (rejected: latency
and availability trade-offs require async option).

**Consequences:** Replication metadata, WAL retention and slot-like horizons
must integrate with vacuum (M4) and backups (M10). Encrypted databases need a
documented key/re-encryption story across replicas (OQ-17). Cross-database
transactions remain unsupported.

---

### ADR-0016 — Multi-primary conflict handling

- **Origin:** Confirmed requirements (PRD-15); policy defaults and metadata are
  proposed engineering design.
- **Status:** Accepted requirements; details Proposed.
- **Implementation milestone:** M11.
- **Related requirements:** PRD-15; OQ-14.
- **Full specification:** [`replication.md`](../replication.md).

**Context:** Multi-primary nodes may accept writes while partitioned, producing
divergent histories. Different data has different integrity requirements;
silently discarding concurrent financial changes is unacceptable.

**Decision:** Multi-primary mode is off by default and enabled explicitly by an
administrator. Nodes accept local writes according to the configured
availability policy. Replication tracks causal/version metadata and conflict
records. Conflict resolution strategies: (1) last-write-wins, (2) version-based
conflict detection (causal/version vectors; reject or flag concurrent versions),
(3) manual resolution (conflicting versions preserved in a resolution queue),
(4) application-defined resolver invoked for a table/column policy. Policy is
configurable at database, table, or column level where technically safe;
constraints that cannot be enforced safely across partitions (uniqueness,
foreign keys, sequences) are explicitly documented per policy. LWW is never a
universal default and must not silently discard concurrent changes to
financial or other integrity-sensitive data; the proposed default for such
tables is version-based detection plus manual/application resolution.
CRDT-based structures may be evaluated for specific data structures, not as a
general row replacement. Local SERIALIZABLE isolation is not global
serializability.

**Alternatives considered:** LWW everywhere (rejected explicitly); always
reject all multi-primary writes during any partition (maximally safe but
defeats the availability requirement); general CRDT rows (rejected as a
universal model: constraints and semantics are unsuitable).

**Consequences:** Tables need optional conflict metadata (version columns or
hidden causal metadata) — a future format/catalog change. Conflict resolution
must be observable/auditable. Uniqueness and sequence semantics in
multi-primary need per-policy specifications before implementation.

---

### ADR-0017 — Failover, quorum and fencing

- **Origin:** Confirmed requirements (PRD-19); consensus/fencing mechanisms are
  proposed engineering design.
- **Status:** Accepted requirements; mechanisms Proposed.
- **Implementation milestone:** M11.
- **Related requirements:** PRD-19; OQ-15.
- **Full specification:** [`replication.md`](../replication.md).

**Context:** Automatic failover must prevent split-brain, stale primaries,
duplicate promotion, and stale log application while preserving availability
where configured.

**Decision:** Automatic promotion requires a quorum of voting members or a
trusted witness; manual promotion is always supported by an authorized
administrator. A node never becomes an authorized primary merely due to a
timeout or inability to reach peers. Primary authority is tied to a
monotonically increasing term/epoch; only a quorum/witness-issued lease or
election certificate for the current term authorizes writes. Stale primaries
are fenced through epochs recorded in WAL/streams, and through storage-level
fencing where available (e.g., witness/coordinator leases); replicas reject
writes carrying stale terms and refuse to apply streams from stale primaries.
Revoked or compromised nodes lose cluster credentials and cannot vote or hold
leases. Leader election, quorum membership, witness protocol, and fencing-token
design are specified before M11 implementation (OQ-15). Split-brain safety is
never traded for availability by default.

**Alternatives considered:** Timeout-based self-promotion (rejected
explicitly); manual-only failover (supported but insufficient for automatic
requirement); single always-on coordinator (single point of failure; witness is
one allowed option only as trusted arbiter, not as data replica).

**Consequences:** Requires cluster membership metadata, durable term/vote
storage, and clock assumptions documented. Split-brain prevention tests are
mandatory acceptance criteria in M11.

---

### ADR-0018 — Cluster enrollment, node identity and key hierarchy

- **Origin:** Confirmed requirements (PRD-17, PRD-18); cryptographic mechanisms
  and key hierarchy are proposed engineering design.
- **Status:** Accepted requirements; crypto design Proposed.
- **Implementation milestone:** M9 (key management, PKI), M11 (enrollment).
- **Related requirements:** PRD-17, PRD-18, PRD-21, PRD-22; OQ-17.
- **Full specification:** [`replication.md`](../replication.md), [`security.md`](../security.md).

**Context:** A new cluster needs a root of trust, distinct node identities,
short-lived enrollment credentials, and separate per-database encryption keys
without storing secrets in database metadata or logs.

**Decision:** Cluster initialization generates: (a) a cluster identity and
cluster authority key pair (proposed: Ed25519 signing key held by the authority
and/or threshold-protected), (b) the initial administrator credential via a
protected out-of-band mechanism, and (c) an enrollment bundle/file containing
the cluster identity, authority public key/certificate, bootstrap endpoints and
a single-use, time-limited enrollment token, signed by the cluster authority
and protected for transport. An administrator transfers the enrollment file
over a secure out-of-band channel. Enrollment exchanges the short-lived token
over TLS for a permanent node identity (proposed: node key pair + X.509/mTLS
certificate signed by the cluster authority; rotation/revocation supported);
temporary enrollment credentials are distinct from permanent node credentials
and are invalidated after use/expiry. Each database receives a distinct data
encryption key (DEK); keys are wrapped by a key-encryption key (KEK) managed in
an instance keystore (`instance/security` holds references/certificates, not
plaintext secrets in metadata). Private keys are stored encrypted or in an OS
keystore/external KMS. Secrets are never written to database metadata, headers,
or logs. Only vetted cryptographic libraries are used (proposed: rustls, ring
or aws-lc-rs, Ed25519, Argon2id, AEAD crates; exact selection recorded when
added). Enrollment when local conflicting data exists follows the three
explicit choices in PRD-18 and never deletes data outside the chosen data
directory.

**Alternatives considered:** Shared cluster password/static shared key
(rejected: no per-node revocation); self-signed node certificates trusted on
first use without fingerprint verification (rejected: MITM risk); storing node
private keys in `instance.meta` (rejected explicitly); plaintext enrollment
tokens without expiry (rejected).

**Consequences:** Enrollment UX must balance security (out-of-band
verification/fingerprint confirmation) with operability. Authority key
recovery/rotation needs documentation. Implementation waits for M9 security
infrastructure.

---

### ADR-0019 — Encryption at rest and key management

- **Origin:** Confirmed requirements (PRD-22); envelope design is proposed.
- **Status:** Accepted requirements; design Proposed (not in M1).
- **Implementation milestone:** M9.
- **Related requirements:** PRD-22, PRD-17, PRD-23, PRD-26; OQ-02, OQ-17.
- **Full specification:** [`security.md`](../security.md).

**Context:** Databases need independent encryption at rest at database and
tablespace level, with rotation, recovery and optional external key management,
without custom cryptography or key leakage.

**Decision:** Use envelope encryption. Each database has its own data
encryption key (DEK, proposed AES-256-GCM or ChaCha20-Poly1305); the DEK is
wrapped by an instance/cluster KEK that lives outside database metadata in a
keystore, OS key store, or external KMS. Tablespaces may have their own DEKs
wrapped by the database key. Pages/file chunks are encrypted with AEAD using
nonces derived from unique file identity, key generation, and location (e.g.,
page ID) so nonces never repeat under one key; associated data binds database
and file identity, role, version and location. Rotation: re-wrap DEKs when
rotating a KEK; re-encrypt data lazily/background when rotating a DEK, tracked
by key generation. Recovery: documented recovery-key/escrow procedure before
M9 ships. Only vetted crates; no custom algorithms. Key material never appears
in logs, error messages, admin APIs, storage headers, or metadata. M1 adds no
speculative encryption fields to the header; encrypted file format details
remain OQ-02. Backups have their own encryption keys/wrapping (ADR-0021).

**Alternatives considered:** Encrypting whole database files with a single
instance key (rejected: no per-database isolation/rotation); application-level
encryption only (does not satisfy database/tablespace encryption requirement);
custom cipher/KDF (rejected explicitly).

**Consequences:** Buffer pool, WAL, backups, replication and backup restore
must all be encryption-aware (WAL records may contain row data and require
protection; replicas need re-wrapped DEKs). Key loss means unrecoverable data;
recovery procedures are mandatory documentation.

---

### ADR-0020 — Authentication and authorization model

- **Origin:** Confirmed requirements (PRD-21); mechanisms and catalog model are
  proposed.
- **Status:** Accepted requirements; design Proposed.
- **Implementation milestone:** M9 (SQL GRANT/REVOKE basics may land with M7
  catalog hooks as stubs only if specified).
- **Related requirements:** PRD-17, PRD-21, PRD-22; OQ-11, OQ-13.
- **Full specification:** [`security.md`](../security.md).

**Context:** Multiple databases and schemas demand granular, revocable
permissions and strong authentication across native protocol, PG wire,
REST/dashboard and cluster administration.

**Decision:** Principals are roles (users are login-enabled roles) with
optional membership inheritance and `SET ROLE`. Authentication methods:
password via SCRAM-SHA-256 on PG wire (verifiers stored with Argon2id or
SCRAM-compatible salted verifier; never plaintext), TLS 1.3, client certificate
(mTLS), node mTLS certificates, hashed/revocable scoped API keys. Remote
connections require TLS by default; local admin bootstrap uses protected local
credentials. Authorization is deny-by-default and layered: cluster
administration privileges, database privileges (CONNECT, CREATE, TEMP,
privileges for backup/replication policy admin), schema (USAGE, CREATE),
tables/views/sequences (SELECT/INSERT/UPDATE/DELETE/TRUNCATE/REFERENCES/
TRIGGER/USAGE), column-level SELECT/INSERT/UPDATE, sequence USAGE/SELECT/UPDATE.
Privileges are grantable with `WITH GRANT OPTION`/`WITH ADMIN OPTION`, inherited
through role membership, and revocable with defined dependency (cascade vs
restrict) behaviour. Owners and superuser-like bootstrap roles are explicit.
Every protocol and the dashboard/REST API call the same authorization engine;
no interface bypasses it. Audit log records authentication outcomes, DDL/DCL,
administrative actions, backup/replication/key operations without secrets.
System object visibility follows privileges. Row-level security is not a
current requirement (future evaluation).

**Alternatives considered:** File-level/OS-only security (insufficient);
permission checks only in the server layer (rejected: embedded and alternative
protocols would drift); md5 passwords (rejected: obsolete).

**Consequences:** Catalogs need privilege tables and role membership
(majorization/cycle prevention). Permission checks add binder/executor hooks.
Authorization tests are required for every protocol surface.

---

### ADR-0021 — Backup, PITR and restore verification

- **Origin:** Confirmed requirements (PRD-23); manifest/incremental design is
  proposed.
- **Status:** Accepted requirements; design Proposed.
- **Implementation milestone:** M10 (depends on M2 WAL, M9 encryption).
- **Related requirements:** PRD-23, PRD-26; OQ-19.
- **Full specification:** [`backup-recovery.md`](../backup-recovery.md).

**Context:** Backups are only useful if they are consistent, restorable, and
verifiably intact. WAL, encryption, and storage format must be designed
together with backup.

**Decision:** WAL archiving and base backups provide full and incremental
backups and point-in-time recovery. A backup produces a **manifest** (format
version, database/instance identity, start/end WAL positions, file list with
sizes and cryptographic digests, encryption metadata without keys, tool
version, optional signature). Full backups copy a consistent snapshot of all
files plus required WAL; incremental backups capture changed blocks/pages or
file deltas referenced to a previous backup (mechanism chosen in M10, OQ-19).
Remote destinations and scheduling are provided by the server/admin layer
(core exposes backup/restore engine APIs). Backups may be encrypted with
backup-specific keys; key handling follows ADR-0019. A backup is reported
successful only after the written backup's manifest and digests are verified;
restore verification (restore into isolated location, validate, recover to a
target LSN/time, integrity check) is a required capability with periodic
scheduled verification. Retention policies are explicit and never delete the
last verified backup silently. Backups of encrypted databases require access
to keys (or wrapped DEKs) to restore.

**Alternatives considered:** Copying files without WAL/manifest (rejected
explicitly); filesystem snapshots only (useful externally, not a substitute);
reporting success on copy exit code (rejected).

**Consequences:** Storage format/checkpointing must expose consistent snapshot
boundaries; vacuum and WAL recycling must respect backup and replication
horizons. M1 provides no backup functionality.

---

### ADR-0022 — Extension isolation and permission model

- **Origin:** Confirmed constraint (PRD-24); sandbox technology is proposed.
- **Status:** Proposed; Deferred to M14.
- **Implementation milestone:** M14.
- **Related requirements:** PRD-24; OQ-18.
- **Full specification:** [`security.md`](../security.md), [`architecture.md`](../architecture.md).

**Context:** Extensions add functionality, but unrestricted native code from
untrusted sources would defeat database security and stability guarantees.

**Decision:** Extensions are installed only by authorized administrators and
must declare the permissions/capabilities they need (e.g., access to specific
types/functions, network, filesystem paths). Untrusted extensions never receive
unrestricted native execution; proposed isolation options are a WebAssembly
sandbox with no ambient capabilities or an isolated worker process with OS
sandboxing and resource limits (CPU, memory, time, I/O) — final choice is OQ-18.
Trusted built-in modules are compiled into the engine and reviewed as core
code. SQL-level extensions (functions, types, operators) run inside the engine
with defined privilege and resource limits. Extension catalogs record version,
signature/source, granted capabilities, and enable/disable state.

**Alternatives considered:** PostgreSQL-style shared-library extensions loaded
in-process (rejected: unrestricted native execution/ABI instability); no
extensions at all (rejected by roadmap requirement).

**Consequences:** Extension API belongs to a later milestone; M1 core makes no
concessions to dynamic loading.

---

### ADR-0023 — Administration ecosystem and SDK strategy

- **Origin:** Confirmed scope (PRD-25); launch names, syntax and API shapes are
  proposed.
- **Status:** Accepted scope; details Proposed.
- **Implementation milestone:** M12 (CLI, REST, dashboard), M13 (SDKs).
- **Related requirements:** PRD-25; OQ-21.
- **Full specification:** [`deployment.md`](../deployment.md).

**Context:** Operators and applications need coherent tooling without creating
alternate authorization paths or per-language engines.

**Decision:** Proposed product names: server binary `korekud`, administration
CLI `koreku`. CLI command groups (syntax confirmed at M12, documented examples
in `deployment.md`):

```text
koreku database create|drop|inspect|list ...
koreku user|role create|alter|drop|grant|revoke ...
koreku cluster init|enroll|status|rotate-credentials ...
koreku peer list|add|remove ...
koreku backup create|list|verify|restore ...
koreku replication status ...
koreku health ...
koreku migrate ... 
koreku server start|status|stop ...   (service management; may wrap korekud)
```

The REST administration API is authenticated, operates on a separate listener
from the database protocol, exposes only authorized management operations
(not an unrestricted SQL/query replacement), and calls the same authorization
and audit layers. The web dashboard is a separate application using
authenticated admin APIs; it never bypasses database authorization. SDKs exist
for Rust (native + embedded), Python, JavaScript/TypeScript, Go, Java and C#
over the documented common wire protocol (native protocol initially, PG wire
where suitable); embedded mode uses suitable native bindings to the same core.
No SDK embeds a separate engine.

**Alternatives considered:** Using the database protocol for all administration
(simple but couples admin ops to SQL/PG surface; REST requested); dashboard
talking to storage directly (rejected: bypasses authorization); per-language
reimplementations (rejected).

**Consequences:** CLI/REST/dashboard depend on stable admin service APIs in
core (M9/M11). Every admin action is authorized and audited. CLI syntax must
be finalized before M12.

---

### ADR-0024 — Dependency, unsafe-code and milestone governance

- **Origin:** Confirmed rules (brief sections 14, 15, 17–19); enforcement
  details are engineering decisions.
- **Status:** Accepted.
- **Implementation milestone:** All milestones (M0 established process).
- **Related requirements:** PRD-01, PRD-28, M1-04, M1-07, brief sections 14–21.

**Context:** The project must remain independently implemented, auditable,
memory-safe, and honest about milestone completion.

**Decision:** (a) Dependencies: no external crates are used in M1. Every new
dependency requires a written justification (purpose, why `std` is
insufficient, security/maintenance assessment, alternatives, license
compatibility) recorded in the PR/commit description and, when architecturally
significant, an ADR; database engine crates are prohibited; large frameworks
and `unsafe`-heavy dependencies are avoided. (b) Unsafe code: core crates use
`#![forbid(unsafe_code)]`; any exception requires explicit justification,
soundness argument, tests, and approval; no unsafe is expected in the initial
core. (c) Production error handling must not panic; `unwrap`/`expect` are
avoided outside tests and provably infallible compile-time constructs (M1 code
uses none in production paths). (d) Milestones follow
[`development-roadmap.md`](../development-roadmap.md): only `NOT STARTED`,
`IN PROGRESS`, `BLOCKED`, `COMPLETED`; a milestone is `COMPLETED` only when
acceptance tests actually pass and required docs exist; incomplete milestones
are never marked complete; M0 precedes M1; implementation stays in milestone
scope. (e) Verification commands must actually be executed and reported
truthfully. (f) Git safety: no Git write commands by agents (see
`AGENTS.md`).

**Alternatives considered:** Allowing "temporary" panics/unwraps (rejected:
normal error handling must be explicit); accepting dependencies without
analysis (rejected); marking milestones complete based on partial progress
(rejected explicitly).

**Consequences:** Slower adoption of conveniences, in exchange for a small
auditable dependency graph. Dependency justification is part of review.

---

### ADR-0025 — Storage format evolution and future hooks

- **Origin:** Confirmed constraint (PRD-26, section 13 of the brief);
  engineering plan.
- **Status:** Accepted.
- **Implementation milestone:** M1 establishes constraints; future milestones
  extend formats with versioning.
- **Related requirements:** PRD-26, PRD-27, M1-06; OQ-02, OQ-03, OQ-05, OQ-06.

**Context:** M1 must not make WAL-based replication, backup/PITR, per-database
encryption, multi-file storage, catalog changes, migration, or crash recovery
unnecessarily difficult, while avoiding speculative fields without a defined
format and implementation plan.

**Decision:** Evolution follows format versioning: backward-incompatible
changes bump the major version; backward-compatible additions (new fields in
reserved space, new feature flags) bump the minor version and are accepted by
the specification before implementation. Format 1.0 reserves header bytes
44..4095 and all feature flag bits as the extension points. How each future
need hooks in:

| Future need | Intended hook (not implemented in M1) | Milestone |
|---|---|---|
| Page checksums / page types | Versioned page header or per-page checksum scheme specified before use | M2–M3 |
| WAL and crash recovery | Separate WAL segment format referencing database identity; page allocations become WAL-logged; free-space map becomes possible | M2 |
| Buffer pool | In-memory only; no format change required initially | M3 |
| Catalog and tables | Catalog files under `catalog/`; page types defined by access methods | M5 |
| Encryption at rest | Versioned encrypted-file metadata (key id, cipher, generation) with AEAD; no key material in header; OQ-02 | M9 |
| Backup/PITR | Uses WAL positions + consistent file snapshots; manifest format separate from data files | M10 |
| Replication | Streams WAL/logical changes at database/schema scope; identifiers in headers support file matching | M11 |
| Multi-file roles and tablespaces | Role/location determined by directory layout and/or versioned role metadata; OQ-03 | M5+ |
| Migration | Version-aware open paths and documented migration procedures | Later |

M1 adds **no** encryption metadata, replication metadata, or speculative
fields to format 1.0 beyond the documented header and zero reserved bytes.

**Alternatives considered:** Adding placeholder fields for every future
feature now (rejected explicitly: speculative unvalidated formats become
accidental compatibility contracts); unversioned in-place format changes
(rejected: breaks data integrity).

**Consequences:** Some future features require format version bumps and
migration planning, which is accepted. Reserved bytes are validated as zero
until a version defines them.

---

### ADR-0026 — Project license: GNU AGPL-3.0-only

- **Origin:** Confirmed project-owner decision (2026-12-26: owner supplied
  `LICENSE` and `Cargo.toml` `license = "AGPL-3.0-only"`); documentation and
  compliance details are engineering work.
- **Status:** Accepted, implemented (license files/headers in place; CI license
  checks not yet configured).
- **Implementation milestone:** All milestones (applies to the whole repository
  from M1 onward).
- **Related requirements:** PRD-29; supplements ADR-0024 dependency governance.

**Context:** KorekuDB is an open-source database engine that will include a
standalone and clustered server (M8, M11) capable of running as a network
service. The project owner selected the GNU Affero General Public License,
version 3 only, as the OSS license so that modified network deployments remain
open. The initial `LICENSE` file had project-specific text in the appendix
template; the license itself forbids modification, so the notice had to be
integrated consistently with crate metadata, source headers, documentation,
and the dependency policy instead.

**Decision:** KorekuDB is licensed under the **GNU Affero General Public
License, version 3 only** (SPDX: `AGPL-3.0-only`).

- `LICENSE` at the repository root contains the verbatim, unmodified official
  AGPLv3 text (normalized SHA-256
  `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0`) and is
  never edited to carry project notices.
- `Cargo.toml` declares `license = "AGPL-3.0-only"` (no "or later" grant).
- Every Rust source file begins with the project description line,
  `Copyright (C) 2027 leafstudiosDot`, the
  `SPDX-License-Identifier: AGPL-3.0-only` tag, and the standard AGPL notice
  adapted to version 3 only.
- `README.md` documents the license, copyright notice, and the section 13
  network-use source-offer obligation. Repository documentation is provided
  under AGPL-3.0-only unless explicitly stated otherwise.
- Every external dependency (direct or transitive) must be license-compatible
  with AGPL-3.0-only; SPDX identifiers are recorded in dependency evaluation
  (`AGENTS.md` §8, §13). Proprietary, unknown, or AGPL-3.0-incompatible
  dependencies and third-party content are rejected.
- M1 has zero external dependencies, so there were no existing dependency
  license conflicts to resolve.

**Alternatives considered:** MIT/Apache-2.0 (rejected: permissive licenses
allow proprietary or source-unavailable network services); GPL-3.0-only
(rejected: lacks the section 13 network-use source obligation relevant to the
planned server/cluster); `AGPL-3.0-or-later` (not chosen: owner selected
version 3 only in `Cargo.toml`); dual licensing or an open-core model (not
adopted; would require a separate documented policy).

**Consequences:** Modified versions that are distributed or offered as a
network service must provide Corresponding Source under AGPL-3.0 (section 13).
Combining KorekuDB code with code under incompatible licenses is not permitted.
Permissive dependencies (for example MIT, Apache-2.0, BSD, ISC) remain usable
when compatible and recorded. Automated license/SPDX checks in CI
(`cargo-deny`, REUSE-style validation, dependency license audit) are not yet
configured and are recommended. This document is engineering documentation,
not legal advice.

---

## 3. Confirmed requirements versus recommendations

- **Confirmed by the project brief:** ADR-0001 through ADR-0004 (targets),
  ADR-0005's starting decisions (page size, u64 page IDs, little-endian,
  versioned header, magic, checksum, 16-byte database ID, sync I/O, minimal
  dependencies), ADR-0009's error categories, ADR-0011's ACID/MVCC/locking and
  isolation-level list, ADR-0012's index list, ADR-0013's SQL ownership and
  progressive PG compatibility, ADR-0014's cross-database policy, ADR-0015
  through ADR-0023's stated product requirements, and the governance rules in
  ADR-0024.
- **Confirmed by the project owner (2026-12-26, post-M0):** ADR-0026 — the
  project license is `AGPL-3.0-only`.
- **Engineering recommendations:** Field offsets and validation order
  (ADR-0005), identifier format/generation split (ADR-0006), append-only
  allocation and derived page count (ADR-0007), handle/durability API details
  (ADR-0008), error enum shape (ADR-0009), numeric type ID registry and
  encodings (ADR-0010), READ UNCOMMITTED mapping and SSI variant (ADR-0011),
  all replication/enrollment/failover/key-management/extension mechanisms
  marked "Proposed", CLI naming and syntax, REST shape, and directory-level
  details.
- **Not yet decided:** Open questions below.

## 4. Open questions

An open question is not a decision. "Recommended direction" is a proposal only.
Each question must be resolved in an ADR (or explicitly confirmed) before the
milestone that depends on it implements the affected format or behaviour.

| ID | Question | Milestone | Recommended direction (not yet decided) |
|---|---|---|---|
| OQ-01 | How are 16-byte database identifiers generated (UUIDv4 vs UUIDv7 or other 128-bit random), and which OS-CSPRNG crate is approved? | M5 | UUIDv4 from OS CSPRNG via a small vetted crate (e.g., `getrandom`); no custom RNG. |
| OQ-02 | For encrypted databases, what remains readable in file headers, and where do cipher/key-generation metadata live? | M9 | Plaintext identifying prefix with versioned encrypted-metadata header; never key material; AEAD binds header fields. |
| OQ-03 | Exact files inside `catalog/`, `data/`, `indexes/`, `catalog` roles, file naming, segment sizing, and whether a file-role field is added to the storage header. | M5 | Directory/location conveys role first; add role metadata only when a concrete need is specified. |
| OQ-04 | Will future format versions allow page sizes other than 4096 (e.g., 8K/16K) and/or header size different from page size? | M5+ | Keep fields independent; support a small documented set of power-of-two page sizes only when buffer pool/I/O alignment needs justify it. |
| OQ-05 | Page checksum algorithm, coverage, and page header/type layout. | M2–M3 | Versioned page prefix (type, flags, checksum) specified alongside WAL; CRC-32C or xxHash-class checksum evaluated then. |
| OQ-06 | Free-space map / allocation strategy and file truncation after vacuum. | M3, M5 | Allocation map pages logged via WAL; no online truncation until safe. |
| OQ-07 | DECIMAL binary encoding, maximum precision/scale, rounding and overflow rules. | M5 | Base-10^9 sign-magnitude variable-length encoding; precision limit (e.g., 1000) fixed in specification. |
| OQ-08 | Temporal precision/range, TIME WITH TIME ZONE, INTERVAL semantics. | M5 | Microsecond precision, epoch 2000-01-01 UTC, PG-like ranges; INTERVAL as months/days/microseconds. |
| OQ-09 | JSONB canonical binary form; VECTOR element types/dimension limits; ENUM/DOMAIN/COMPOSITE catalog representation. | M5 | Versioned JSONB tree; FLOAT32 vectors with documented max dimension. |
| OQ-10 | Exact behaviour of READ UNCOMMITTED (proposed: identical visibility to READ COMMITTED because MVCC never exposes uncommitted data). | M4 | Document as PG does: level accepted, no dirty reads. |
| OQ-11 | Catalog storage: bootstrap system tables vs binary catalog files vs hybrid; privilege/role table schema. | M5, M9 | Bootstrap system catalog with transactional DDL. |
| OQ-12 | MVCC internals: tuple header layout, transaction ID width, commit-status store, wraparound protection, vacuum strategy, SSI algorithm. | M4 | 64-bit transaction IDs, snapshot isolation with SSI; full spec before coding. |
| OQ-13 | SQL dialect baseline, `pg_catalog` emulation depth, PG wire protocol version/auth methods, client driver test matrix. | M7, M8 | PG wire v3 subset (simple + extended query, SCRAM-SHA-256, TLS), test with common drivers. |
| OQ-14 | Replication stream format (logical vs physical), scoped replication filtering, conflict metadata, uniqueness/FK/sequence semantics under multi-primary, CRDT evaluation. | M11 | WAL-derived logical change stream for scoped replication; physical WAL shipping for whole-instance replicas; no CRDT as general model. |
| OQ-15 | Leader election/quorum/witness protocol, fencing-token mechanism, membership changes, clock assumptions. | M11 | Consensus group for cluster authority and failover leases; terms/epochs in WAL; witness as non-voting trusted arbiter only where configured. |
| OQ-16 | Governance of the type registry and allocation of extension-provided type IDs. | M5, M14 | Central documented registry; catalog-assigned IDs; extensions cannot claim built-in ranges. |
| OQ-17 | Key-management backends, envelope/wrapping format, recovery-key escrow, external KMS integration, rotation orchestration. | M9 | Local keystore with restrictive permissions initially; external KMS via pluggable trait; documented recovery procedure. |
| OQ-18 | Extension sandbox technology (WASM vs isolated process), capability model, resource limits. | M14 | Evaluate both; no unrestricted native loading. |
| OQ-19 | Backup manifest format, incremental mechanism (WAL-based vs block-level changed-page tracking), verification depth, remote destination protocol. | M10 | Manifest with digests + WAL positions; changed-page tracking or file deltas evaluated in M10. |
| OQ-20 | Data-directory locking model, embedded multi-process access, crash-safe lock files. | M3, M5 | Single writer per data directory with OS advisory lock; document embedded concurrency model. |
| OQ-21 | Final CLI syntax, REST API resource model, dashboard technology and hosting. | M12 | Finalize with user before M12 implementation; keep `korekud`/`koreku` naming unless rejected. |
