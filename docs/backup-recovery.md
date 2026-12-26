# KorekuDB Backup and Recovery Architecture

**Status:** M0 design (ADR-0021); **not implemented in M1** (planned for M10,
depending on WAL in M2 and key management in M9)
**Related:** PRD-23, ADR-0021, [`storage-format.md`](storage-format.md),
[`transactions.md`](transactions.md), [`replication.md`](replication.md),
[`security.md`](security.md), OQ-05, OQ-17, OQ-19

This document specifies the long-term backup, point-in-time recovery (PITR),
verification and retention architecture. Confirmed requirements are listed in
PRD-23; manifest, incremental and storage details marked "proposed" are
engineering recommendations finalized in the M10 specification before coding.
No backup functionality exists in M1.

## 1. Goals and guarantees

KorekuDB eventually supports:

- **Full backups** of an instance or selected databases;
- **Incremental backups** relative to a prior backup;
- **Point-in-time recovery (PITR)** to a target time or log position;
- **Scheduled backups** and **remote backup destinations**;
- **Backup encryption** and **integrity checks**;
- **Restoration verification** (proving the backup can actually be restored);
- **Retention policies** with safe deletion;
- **WAL and backup designed together** so that recovery is complete and precise.

A backup is reported successful only when its data has been written and its
manifest/digests verified. A backup is considered **verified** only after a
restore test succeeds. Copying files without these checks is never reported as
a successful backup.

## 2. Backup architecture overview

```text
                 ┌─────────────────────── instance / selected databases ───────────────────┐
                 │  storage files (catalog, data, indexes, metadata) + WAL segments        │
                 └───────────────┬───────────────────────────────────────┬──────────────────┘
     consistent snapshot boundary (WAL position P)                 continuous WAL archive
                                 │                                       │
                                 ▼                                       ▼
                        Base backup (full)  ──► manifest + chunks ──► Backup destination
                                 │                                       (local / remote, encrypted)
                        Incremental backup ──► parent + changed data ──►
                                 │
                         Continuous WAL segments (P, P+1, ...) ─────────►
                                 │
                      Restore: base (+) incrementals + WAL replay to target (time/LSN)
```

- **Physical backups** (storage files + WAL) are the primary mechanism for
  disaster recovery and PITR. They preserve KorekuDB's binary formats exactly.
- **Logical dumps** (SQL/structured exports) may be offered later for
  migration/portability and partial-object restore, but are not a substitute
  for PITR and are not part of the core M10 guarantee.
- WAL segments and storage files are designed together (M2/M10): every backup
  records the WAL positions that bound it, and WAL retention honors active
  backups.

## 3. Consistency and snapshot boundaries

- A backup snapshot must be **consistent**: all included files/chunks
  correspond to a single defined WAL position (and timeline once failover
  exists). The engine establishes this boundary using checkpointing and WAL
  coordination (e.g., record a backup start position, force/allow a checkpoint,
  capture files, record the end position; mechanism specified with M2/M10).
- **Instance backups** contain instance metadata and consistent snapshots of
  the selected databases; each database's position is recorded in the manifest.
  Because cross-database transactions do not exist (ADR-0014), a single global
  cross-database transaction point is not required, but the manifest records
  each database's boundary explicitly.
- **Per-database backups** capture that database's metadata, catalog, data,
  index files and WAL needed for recovery, without unrelated databases.
- Active write traffic continues during backup where possible; buffer pool and
  WAL (M2/M3) provide the snapshot boundary. M1 storage semantics (direct,
  non-transactional writes) cannot support consistent online backups, which is
  why backup depends on WAL/buffer pool.

## 4. Backup manifest

Every backup is described by a versioned **manifest** (proposed format; final
encoding in M10, OQ-19). The manifest is written and verified as part of the
backup and is the authoritative description for restore and retention:

| Field group | Contents |
|---|---|
| Identity | Manifest format version, backup ID, kind (full / incremental), tool version, created timestamp (UTC), source instance ID, included database IDs/names (and scope). |
| Consistency | Backup start/end WAL positions, timeline, database snapshot boundary positions, checkpoint/redo information needed to start recovery. |
| Lineage | Parent backup ID and base backup ID for incremental backups; chain ordering. |
| Contents | File/chunk list with logical paths, sizes, offsets (for ranged/chunked files), and cryptographic digests (e.g., SHA-256/BLAKE3; algorithm specified). Total object counts/sizes. |
| WAL | Required WAL start position/range and references to archived WAL segments/digests needed to make the backup recoverable to a consistent state. |
| Encryption | Cipher suite, key identifier/generation, wrapping metadata — never key material. |
| Integrity | Manifest signature/MAC or authenticated digest so manifest tampering is detectable. |

The manifest format is versioned and must remain readable/migratable across
releases. Digests are verified after writing and again before/during restore.

## 5. Full and incremental backups

- **Full backup:** captures a complete consistent copy of the selected data
  files and required WAL range at the backup boundary, plus the manifest.
- **Incremental backup (proposed options, OQ-19):** captures data changed since
  a parent backup, either via changed-page/block tracking or file-level deltas
  referencing the parent manifest. A restore reconstructs the chain base →
  latest incremental → WAL replay to target. Alternatives: WAL-based deltas
  only (replay WAL on a base) vs tracked changed blocks for reduced restore
  time and size.
- Chain correctness is validated: each incremental's parent/base must exist,
  digests verified, and missing segments reported before restore begins.
- Restoring from an incremental chain never silently substitutes a different
  base; mismatches fail with a clear error. Chain compaction (new full backup
  from a restored state) is supported by taking a new full backup.

## 6. WAL archiving and point-in-time recovery

- **WAL archiving:** committed WAL segments are archived continuously to the
  configured backup/WAL archive destination (locally or remotely) with
  integrity digests, authentication, and encryption in transit/at rest. WAL
  required by active backups, replicas, or archives is not recycled.
- **PITR procedure:** start from a base backup (plus incrementals), then replay
  archived WAL from the backup's start/redo position up to the requested
  target—either a target timestamp (mapped to a consistent WAL position) or an
  explicit LSN/transaction point. Recovery stops exactly at the target and
  reports the reached position. If WAL is missing or corrupt before the
  target, recovery fails with a precise error rather than silently stopping
  earlier.
- **Timeline/failover awareness:** once streaming replication and failover
  exist (M11), WAL history includes timeline switches; PITR follows the
  appropriate timeline and records which timeline was used.
- **Recovery target and activation:** recovery always operates in a staging
  directory (e.g., under `temporary/` or a separate target directory), never by
  overwriting live databases in place. After replay, integrity/consistency
  validation runs before the recovered database is made available. Promotion of
  a restored database is an explicit, authorized, audited action.

## 7. Encryption and key handling

- Backups may be encrypted at rest with backup-specific keys or database DEKs
  wrapped for the backup (envelope encryption, ADR-0019). Encryption covers
  data chunks and may cover manifests; key material never appears in manifests
  or logs. Remote transfers use authenticated encryption (TLS).
- Restoring an encrypted backup requires access to the appropriate key(s) or
  wrapped DEK decryption. Key loss equals backup loss; recovery-key procedures
  (see `security.md`) must cover backup keys. Key rotation re-wraps backup keys
  without rewriting all backup data where the envelope design allows.
- Backups of encrypted databases must not silently downgrade to plaintext.

## 8. Scheduling, destinations, and retention

- **Scheduling:** backup schedules (full/incremental cadence, WAL archive
  continuity, verification schedule) are configured per instance/database and
  executed by the server/admin scheduler (M10/M12). Scheduled jobs record
  outcomes; failures alert/audit. Core exposes the backup/restore engine APIs;
  scheduling/remote destinations live outside the core engine boundary.
- **Remote destinations:** pluggable destination interface (local filesystem,
  object storage such as S3-compatible APIs, remote backup targets). Uploads
  are resumable/retryable with integrity verification (digests checked on the
  destination), bandwidth/concurrency limits, and credential references (not
  inline secrets). Destination failures never mark a backup successful.
- **Retention:** explicit policies (e.g., retain last N verified backups,
  daily/weekly/monthly retention, WAL retention windows). Retention never
  deletes the last verified backup, a required base/parent of a retained
  incremental, or WAL needed by any retained backup or PITR window without an
  explicit administrative override with warning. Deletions are audited.

## 9. Restore verification

Verification is a first-class, mandatory part of the backup lifecycle:

1. **Write verification:** after writing backup chunks and manifest, recompute
   and compare all digests and check sizes/positions; failures mark the backup
   failed.
2. **Restore test (activation gate):** restore the backup into an isolated
   staging directory, verify manifest/digests, run media recovery through WAL,
   open/validate all recovered databases (storage file headers/lengths, page
   checksums once available (OQ-05), catalog consistency checks, structural
   checks available at that milestone) and recover to a defined target
   (normally the backup's consistency point). Only after success is the backup
   marked **Verified**. Until then status is **Completed – unverified** (and
   must not be presented as a verified backup).
3. **Scheduled verification:** periodic automated restore tests for retained
   backups (not only the newest), with results reported and audited. Failed
   verification marks the backup failed and raises an alert.
4. **Reporting:** backup status distinguishes in-progress, completed
   (unverified), verified, failed, and expired/removed. Metrics/reports include
   verification time and last verified timestamp. A successful file copy is
   never reported as a verified backup.

Restore into a live database is an explicit operation requiring authorization
and confirmation; restore verification always uses isolated storage and cleans
up its staging files safely.

## 10. Coordination with other subsystems

| Subsystem | Interaction |
|---|---|
| WAL (M2) | Archive/replay positions, timeline history, WAL retention; recovery is shared with crash recovery. |
| Buffer pool/storage (M3) | Consistent snapshot boundary, checkpoint coordination. |
| Vacuum (M4) | Backup horizons prevent removal of versions/WAL needed by an in-progress or retained backup. |
| Catalog (M5) / types | Catalog consistency validation during restore verification; encrypted metadata handling. |
| Replication (M11) | A replica can be initialized from a backup/snapshot plus WAL; backup positions and replica positions coexist; failover timelines affect PITR. |
| Security (M9) | Keys, encryption in transit/at rest, authorization and audit of backup/restore/verification operations. |
| Admin (M12) | Scheduling, destinations, CLI/API/dashboard status and controls. |

## 11. Dependencies, acceptance criteria, and open questions

**Dependencies:** M2 WAL and crash recovery; M3 buffer pool/checkpoints; M4
transactions/vacuum horizons; M5 catalog validation; M9 keys/authorization;
M11 timelines for PITR across failover. M1 provides no backup capability.

**Acceptance criteria (M10, broad):** full and incremental backups with
versioned manifests and digests; WAL archiving and PITR to time/LSN including
missing/corrupt WAL failure tests; restore into isolated staging with full
integrity/consistency validation; verified status only after successful restore
test with scheduled verification; encrypted backups with key handling tests;
remote destination with resumable/integrity-checked transfer; retention rules
protecting last verified backups and dependent chains/WAL; audit and status
reporting without secrets; documented recovery procedures.

**Open questions:** OQ-19 (manifest encoding, incremental mechanism, remote
protocol details), OQ-17 (backup key management/KMS), OQ-05 (page checksums
used by restore validation).
