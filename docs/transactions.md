# KorekuDB Transactions and Concurrency Specification

**Status:** M0 design (ADR-0011); **not implemented in M1** (planned for M4,
with WAL prerequisites in M2 and buffer pool in M3)
**Related:** PRD-11, ADR-0011, [`replication.md`](replication.md),
[`backup-recovery.md`](backup-recovery.md), OQ-06, OQ-10, OQ-12

This document specifies the architecture for local ACID transactions,
multi-version concurrency control (MVCC), isolation levels, locking, deadlock
detection, and garbage collection. Mechanisms marked "proposed" are engineering
recommendations finalized in the M4 specification before coding. Confirmations
come from the project brief: local ACID, `BEGIN`/`COMMIT`/`ROLLBACK`, the four
isolation levels, MVCC as the primary mechanism, explicit row/table locks, lock
management, deadlock detection, transaction version tracking, and garbage
collection of obsolete versions. Distributed transactions are out of scope.

## 1. Scope and guarantees

- **In scope:** full local ACID transactions inside a single KorekuDB database.
- **Out of scope (deferred):** distributed transactions across nodes
  (investigated only in M14), atomic cross-database writes (prohibited,
  ADR-0014), global serializability across replicas.
- **Durability distinction:** a locally committed transaction is durable only
  after its WAL is flushed to stable storage according to the configured local
  durability level. Replication acknowledgment is a separate event
  (`replication.md`). A synchronously replicated commit can still be lost on
  certain failovers if not configured with the required quorum; the engine
  reports local durability and replication acknowledgment distinctly.

### ACID in KorekuDB

| Property | Mechanism |
|---|---|
| **Atomicity** | WAL-logged changes, transaction commit records, undo/redo recovery; all-or-nothing visibility via MVCC. |
| **Consistency** | Declarative constraints (NOT NULL, CHECK, UNIQUE, PRIMARY KEY, FOREIGN KEY, domains) checked inside statements; transactional DDL once catalogs exist. |
| **Isolation** | MVCC snapshots for reads; explicit row/table locks and write-conflict detection; serializable snapshot isolation for SERIALIZABLE. |
| **Durability** | WAL force at commit (local flush policy); checkpoints persist pages; `sync` semantics from ADR-0008 extended by WAL. |

## 2. Transaction lifecycle

- `BEGIN` (and `BEGIN TRANSACTION`/`START TRANSACTION` syntax as defined in
  M7) starts an explicit transaction. Statements outside explicit transactions
  run in an implicit single-statement transaction (autocommit, proposed).
- `COMMIT` makes all changes of the transaction visible atomically and waits
  for the configured local WAL flush before reporting success.
- `ROLLBACK` discards all changes. Rolling back a transaction that has not
  modified anything is cheap.
- After an error inside an explicit transaction, the transaction enters an
  aborted state; subsequent statements fail until `ROLLBACK` (or `ROLLBACK TO
  SAVEPOINT` if savepoints are later supported). Savepoints are not required
  and not advertised initially.
- DDL (`CREATE`, `ALTER`, `DROP`, `GRANT`, etc.) is transactional once the
  catalog exists (M5/M7); catalog changes obey the same MVCC/WAL rules.
- Sequences are a deliberate exception: sequence increments are non-transactional
  (gaps after rollback are normal, as in PostgreSQL) and are WAL-logged so that
  committed/allocated values do not repeat after crash recovery. Identity
  columns use sequences and integer types (see `data-types.md`).

## 3. MVCC design

### 3.1 Row versions

- Every logical row is represented by one or more physical versions in heap
  storage. A version records the inserting transaction ID (`xmin`), the
  deleting/updating transaction ID (`xmax`), and—proposed—the command ID and
  lock state needed for statement-level visibility and explicit locks.
- `INSERT` creates a version with `xmin = current transaction`, no `xmax`.
  `DELETE` marks `xmax = current transaction`. `UPDATE` is implemented as
  delete + insert (new version), with index entries maintained accordingly.
- Internal tuple layout, transaction ID width (proposed 64-bit), command IDs,
  and page-level storage are specified in the M4/M5 format documents (OQ-12).

### 3.2 Transaction identifiers and status

- Every transaction that writes (and every transaction needing an ID for
  visibility/locking) receives a monotonically increasing 64-bit transaction
  ID from a durable allocator.
- Commit/abort status is authoritative in the WAL (commit/abort records) with a
  fast status lookup structure rebuilt/backed by WAL recovery. A version is
  visible only if its creating transaction committed and its deleting
  transaction has not committed as of the reader's snapshot.
- Transaction ID allocation must survive recovery and avoid reuse. 64-bit
  wraparound protection uses a documented strategy (epoch-based freezing/vacuum
  or equivalent) defined in M4 (OQ-12).

### 3.3 Snapshots and visibility (proposed)

A snapshot records: snapshot `xmin` (oldest active transaction), snapshot
`xmax` (next transaction ID at snapshot time), and the set of in-progress
transaction IDs between them. Visibility rule for a version and a snapshot:

1. A version whose `xmin` belongs to a transaction that had not committed
   before the snapshot (or aborted) is not visible.
2. An in-progress transaction at snapshot time is not visible even if it
   commits later.
3. A version deleted by a transaction that is in-progress at snapshot time, or
   aborted, or started after the snapshot, remains visible.
4. A version deleted by a transaction committed before the snapshot is not
   visible.

The exact rules (including own-transaction changes and command-ID effects
within a statement) are formalized and property-tested in M4.

### 3.4 Index interaction

- Index entries reference row versions (via tuple identifiers). Index scans
  must check MVCC visibility; an index entry may point to a version invisible to
  the current snapshot or to a dead version.
- Concurrent inserts/updates of index keys obey the same snapshot/locking rules
  as heap writes; unique checks are enforced in a way that remains correct under
  concurrency (specified with M6 indexes and M4 locking).

## 4. Isolation levels

KorekuDB accepts all four SQL isolation levels. Default isolation is proposed
to be READ COMMITTED.

| Level | Snapshot scope | Dirty read | Non-repeatable read | Phantom read | Write skew |
|---|---|---|---|---|---|
| READ UNCOMMITTED | Same visibility as READ COMMITTED (see note) | Not possible | Possible | Possible | Possible |
| READ COMMITTED | Per statement | Not possible | Possible | Possible | Possible |
| REPEATABLE READ | Per transaction (snapshot isolation) | Not possible | Not possible | Not possible | Possible |
| SERIALIZABLE | Serializable snapshot isolation (SSI) | Not possible | Not possible | Not possible | Not possible (aborts instead) |

- **READ UNCOMMITTED note (recommended, OQ-10):** MVCC never exposes
  uncommitted versions, so READ UNCOMMITTED is accepted and behaves with READ
  COMMITTED visibility. This matches PostgreSQL and is documented rather than
  simulated with dirty reads.
- **READ COMMITTED:** each statement obtains a fresh snapshot. A later
  statement in the same transaction sees changes committed by other
  transactions in between. `UPDATE`/`DELETE` re-evaluate target rows against
  the latest committed version, waiting if a concurrent writer holds the row
  lock.
- **REPEATABLE READ:** one snapshot per transaction. Concurrent modifications
  to rows read/written by the transaction cause a serialization failure
  (`could not serialize access due to concurrent update`) rather than silently
  overwriting. It does not prevent write skew.
- **SERIALIZABLE (proposed: SSI):** serializable snapshot isolation tracks
  read/write dependencies (rw-antidependencies) and aborts transactions when a
  dangerous structure (cycle) is detected. Aborted transactions receive a
  serialization failure error and must be retried by the application. The
  engine does not automatically retry user transactions.
- These guarantees apply only within one database in one node. They do not
  make multi-primary replication or disconnected nodes globally serializable.

## 5. Locking

MVCC removes read/write blocking for ordinary reads, but explicit locks and
write conflicts still require a lock manager.

### 5.1 Row-level locks (planned syntax, PG-style)

| Lock mode | Acquired by (examples) | Conflicts with |
|---|---|---|
| `FOR UPDATE` | `SELECT ... FOR UPDATE`, `UPDATE`/`DELETE` of the row | all row lock modes |
| `FOR NO KEY UPDATE` | `UPDATE` that does not change key columns | `FOR UPDATE`, `FOR NO KEY UPDATE` (not share modes) |
| `FOR SHARE` | `SELECT ... FOR SHARE` | update modes, `FOR SHARE` writers |
| `FOR KEY SHARE` | foreign-key checks, `SELECT ... FOR KEY SHARE` | `FOR UPDATE` and key-changing updates |

Row lock state is associated with the row version through the tuple header
lock fields/transaction ID and/or a lock manager entry (exact representation in
M4). Row locks are held until transaction end. Multi-transaction lock groups
(PG multixact-style) may be used if needed; the M4 spec fixes the mechanism.

### 5.2 Table-level locks (planned)

PostgreSQL-style table lock modes: `ACCESS SHARE`, `ROW SHARE`, `ROW EXCLUSIVE`,
`SHARE UPDATE EXCLUSIVE`, `SHARE`, `SHARE ROW EXCLUSIVE`, `EXCLUSIVE`,
`ACCESS EXCLUSIVE`, with a documented compatibility matrix (defined in M4).
Ordinary `SELECT` takes `ACCESS SHARE`; DML takes `ROW EXCLUSIVE`; DDL takes
stronger locks (e.g., `ACCESS EXCLUSIVE` for many `ALTER`/`DROP` operations).
Table locks are held until transaction end. `LOCK TABLE` syntax is planned.

### 5.3 Lock manager

- Central per-instance (or per-database—decided in M4) lock manager tracks
  granted and waiting locks, wait queues, and owning transactions.
- When a lock cannot be granted immediately, the requester waits in a queue
  with fairness rules; waiters wake on release/abort.
- **Deadlock detection:** the lock manager maintains a wait-for graph and runs
  cycle detection (on wait edges or after a deadlock timeout). A victim is
  chosen by documented cost rules (e.g., youngest transaction), aborted with a
  deadlock error, releasing its locks.
- Lock wait timeouts and statement timeouts are supported and configurable;
  timeouts produce timeout errors, not deadlock errors.
- Lock escalation is not performed by default (proposed). Limits on lock memory
  and maximum waiters are specified in M4.
- Lock manager state is memory-resident and rebuilt during recovery (locks do
  not survive crash; uncommitted transactions are rolled back/ignored).

## 6. Deadlocks and serialization failures

- **Deadlock error** (`deadlock_detected` SQLSTATE class planned): cycle in
  lock waits; one transaction aborted.
- **Serialization failure** (`serialization_failure`): SSI dangerous structure
  or REPEATABLE READ concurrent-update conflict.
- Applications must be prepared to retry transactions on either error. The
  engine never retries an explicit user transaction automatically. Errors are
  reported to the client with enough context to distinguish them.

## 7. Garbage collection (vacuum)

- Old row versions that are not visible to any current or future snapshot may
  be reclaimed. A version/index entry is removable when its deleting
  transaction committed and no active snapshot can see it.
- **Horizons:** reclamation respects the oldest active transaction snapshot,
  active replication positions/slots (M11), backup/PITR retention horizons
  (M10), and long-running statements. Horizons prevent premature removal of
  versions still needed for consistent snapshots or replicas.
- Vacuum runs as a background/maintenance activity (manual command initially;
  automatic maintenance is M14). It is WAL-logged and crash-safe, updates
  free-space information (OQ-06), and prevents transaction ID wraparound
  problems (OQ-12).
- Vacuum must never remove data needed by a retained snapshot, backup, or
  replication stream. Tests must cover concurrent readers, aborted
  transactions, replication slots, and crash during vacuum.

## 8. WAL, commit, and recovery dependency

- M1 `StorageFile` writes provide none of the guarantees in this document
  (ADR-0008). M2 introduces WAL records, LSNs, commit/abort records,
  checkpoints, and redo/undo recovery; M4 builds transactions, MVCC metadata,
  and the lock manager on top.
- Commit protocol (proposed): append WAL records through commit record, flush
  WAL up to the commit LSN (local durability), mark transaction committed,
  release locks, return success. Abort writes an abort record (or relies on
  absence of commit during recovery), invalidates the transaction's versions,
  and releases locks.
- Checkpoints flush dirty pages to storage files using the buffer pool (M3)
  and record the redo position. Crash recovery replays WAL from the last
  checkpoint, reconstructs commit status, and cleans up uncommitted effects.
- Torn/partial page writes require page checksums or full-page images in WAL,
  specified in M2/M3/M4 before crash-recovery guarantees are claimed.
- Group commit is a performance optimization that may be added without changing
  semantics; it is not required in the first M4 implementation.
- Replication acknowledgment is layered after local WAL flush and is governed
  by `replication.md`; it never substitutes for WAL durability.

## 9. Interaction with other subsystems

| Subsystem | Interaction |
|---|---|
| Catalog (M5) | DDL transactional; catalog reads use snapshots; schema locks. |
| Types/records (M5) | Row versions wrap typed column payloads; null bitmaps per row. |
| Indexes (M6) | Index entries are MVCC-aware and vacuumed consistently. |
| Backup/PITR (M10) | Backups pin WAL and snapshots; restore replays to target point. |
| Replication (M11) | Logical/physical streams follow commit order; slots pin vacuum horizons; local isolation is not global. |
| Security (M9) | Privilege checks happen at bind/execute within the transaction; audit events are not rolled back. |

## 10. Dependencies, acceptance criteria, and open questions

**Dependencies:** M2 (WAL, commit records, crash recovery), M3 (buffer pool,
page management), M5 (row formats/catalog) for full integration. M4 delivers the
transaction manager, MVCC visibility, isolation levels, locks, deadlock
detection, and vacuum interface; row-page MVCC metadata is finalized with M5.

**Acceptance criteria (M4):** documented WAL/MVCC/lock format specifications;
`BEGIN`/`COMMIT`/`ROLLBACK` work through the native API (and SQL once M7
exists); each isolation level passes anomaly tests (including write skew under
REPEATABLE READ and prevention under SERIALIZABLE); deadlock detection aborts a
victim and releases locks; concurrent readers/writers/vacuum tests; crash
recovery preserves committed transactions and removes uncommitted effects;
transaction ID/wraparound handling tested; no distributed transaction claims.

**Open questions:** OQ-10 (READ UNCOMMITTED semantics), OQ-12 (tuple header,
transaction IDs, commit status, wraparound, SSI, vacuum details), OQ-06
(free-space map).

**Implementation status:** NOT STARTED in M1. M1 contains only the storage
foundation; no transaction code exists.
