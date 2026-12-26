# KorekuDB

KorekuDB is an **independent relational database engine written in Rust**. Its
storage engine, transaction system, catalog, type system, query engine, wire
protocol, replication, backup and administration tooling are implemented in
this project — it does not embed or wrap SQLite, PostgreSQL, MySQL, RocksDB, or
any other database or storage engine.

> **Project status: pre-alpha / storage foundation only.**
> Documentation (M0) and the single-file storage foundation (M1) are complete.
> KorekuDB is **not** production-ready, has **no SQL engine**, **no server**,
> and offers **no ACID transactions, crash recovery, encryption, replication,
> or backup guarantees** yet. Only what is documented as implemented below
> exists today.

## Current status (M1 — core storage foundation)

**Implemented and tested:**

- **Versioned storage file header (format 1.0)** — fixed 4096-byte header with
  magic `KOREKUDB`, major/minor version, header size, page size, feature
  flags, 16-byte database identifier, CRC-32/ISO-HDLC checksum, and zero
  reserved bytes; deterministic encode/decode with checksum verified before
  semantic fields.
- **`Page`** — fixed 4096-byte data page with zero-initialized construction,
  checked construction from bytes, and safe shared/mutable byte access.
- **`StorageFile`** — synchronous single-file operations: create-new (never
  overwrites an existing file), open with strict validation, allocate zeroed
  pages, read/write allocated pages, and explicit `sync`. Checked arithmetic
  for offsets/sizes; rejects invalid lengths and page identifiers without
  modifying files; never auto-repairs or truncates.
- **Centralized error model** — typed `Error` with `Header`, `InvalidFileLength`,
  `InvalidPageId`, `InvalidPageSize`, `InvalidConfiguration`,
  `ArithmeticOverflow`, `FileAlreadyExists`, `PermissionDenied`, and `Io`
  variants; `Display` and `Error::source` implemented; no `unsafe`, `unwrap`,
  `expect`, or panics on production paths (`#![forbid(unsafe_code)]`).
- **Zero external dependencies** (`Cargo.toml` has an empty `[dependencies]`).
- **45 automated tests** (32 unit + 13 integration), all passing.

**Durability limits of M1:** direct page writes are not transactional, not
atomic across pages, and not crash-recoverable. There is no WAL, no page
checksum, and no directory locking. Call `sync` explicitly if you need writes
flushed. See [`docs/storage-format.md`](docs/storage-format.md) §8.

**Explicitly not implemented in M1:** SQL parser, query execution,
transactions, MVCC, buffer pool, WAL, crash recovery, B+ tree indexes, table
management, database server, networking, peer discovery, replication,
authentication, encryption at rest, REST API, dashboard, and SDKs. These are
scheduled in the milestone roadmap; nothing in this list should be assumed to
work.

### Minimal usage example

```rust
use korekudb_core::{Page, StorageFile};

fn main() -> Result<(), korekudb_core::Error> {
    let path = std::env::temp_dir().join("korekudb-readme-example.db");
    // create() refuses to overwrite an existing file.
    let mut db = StorageFile::create(&path, [7u8; 16])?;
    let page_id = db.allocate_page()?;
    let mut page = Page::zeroed();
    page.as_bytes_mut()[0] = 42;
    db.write_page(page_id, &page)?;
    db.sync()?;
    assert_eq!(db.read_page(page_id)?, page);
    Ok(())
}
```

## Architecture overview

KorekuDB is designed around a single shared core crate (`korekudb-core`) that
is synchronous and runtime-agnostic — no networking, async runtime, HTTP, TLS,
or CLI dependencies in core. Server, CLI, REST, dashboard, and SDKs will be
adapters layered on top.

Planned storage stack (from the bottom up): single-file storage foundation
(M1, **implemented**) → write-ahead log and crash recovery (M2) → buffer pool
and storage management (M3) → transactions and MVCC (M4) → catalog, types and
records (M5) → indexes (M6) → SQL/query engine (M7) → server (M8) → security
(M9) → backup and recovery (M10) → replication and clustering (M11) →
administration ecosystem (M12) → SDKs and deployment (M13) → advanced
features (M14).

See [`docs/architecture.md`](docs/architecture.md) for the full architecture
and [`docs/development-roadmap.md`](docs/development-roadmap.md) for the
official milestone tracker.

## Requirements and build

- Rust with edition 2024 support (Rust 1.85 or newer; verified with
  rustc/cargo 1.100.1).
- Windows, Linux, or macOS.
- No external crates are required.

```sh
cargo build
```

## Testing and verification

```sh
cargo fmt --all -- --check
cargo check --all-targets
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

All four commands pass for M1 (45 tests: 32 unit, 13 integration). The exact
results and environment are recorded in the verification log in
[`docs/development-roadmap.md`](docs/development-roadmap.md).

Storage tests create isolated temporary files under the OS temp directory and
remove them automatically.

## Documentation

| Document | Contents |
|---|---|
| [`docs/requirements.md`](docs/requirements.md) | Confirmed requirements register (PRD-01..PRD-28, M1 scope) separated from recommendations and open questions |
| [`docs/architecture.md`](docs/architecture.md) | Principles, hierarchy, deployment modes, components, storage layout, boundaries, evolution |
| [`docs/storage-format.md`](docs/storage-format.md) | Frozen format 1.0: header byte layout, checksum, validation order, file operations, durability limits |
| [`docs/data-types.md`](docs/data-types.md) | Type system plan, built-in type IDs, canonical encodings, NULL/validation rules |
| [`docs/transactions.md`](docs/transactions.md) | Local ACID, MVCC, isolation levels, locking, deadlock detection, vacuum |
| [`docs/replication.md`](docs/replication.md) | Topologies, sync/async acks, multi-primary conflicts, discovery, enrollment, failover |
| [`docs/security.md`](docs/security.md) | Authentication, authorization, audit, encryption at rest, key management, extension isolation |
| [`docs/backup-recovery.md`](docs/backup-recovery.md) | Full/incremental backups, PITR, manifests, verification, retention |
| [`docs/sql-compatibility.md`](docs/sql-compatibility.md) | Progressive PostgreSQL compatibility strategy and status matrix (nothing supported yet) |
| [`docs/deployment.md`](docs/deployment.md) | Embedded/standalone/clustered deployment, CLI, REST admin API, dashboard, SDK strategy |
| [`docs/development-roadmap.md`](docs/development-roadmap.md) | Official M0–M14 milestone tracker, acceptance criteria, verification log |
| [`docs/decisions/architecture-decision-records.md`](docs/decisions/architecture-decision-records.md) | ADR-0001..ADR-0025 and open questions OQ-01..OQ-21 |
| [`docs/decisions/README.md`](docs/decisions/README.md) | ADR process, status/origin conventions, template |
| [`AGENTS.md`](AGENTS.md) | Persistent development rules for contributors and AI agents |

## License

KorekuDB is free software licensed under the **GNU Affero General Public
License, version 3 only** (SPDX: `AGPL-3.0-only`). The complete, unmodified
license text is in [`LICENSE`](LICENSE); the license file must not be edited to
add project notices.

Copyright (C) 2027 leafstudiosDot

This program is distributed in the hope that it will be useful, but **WITHOUT
ANY WARRANTY**; without even the implied warranty of MERCHANTABILITY or FITNESS
FOR A PARTICULAR PURPOSE. See the GNU Affero General Public License for more
details.

What this means in practice (summary only — [`LICENSE`](LICENSE) is the
authoritative text, and this is not legal advice):

- **Copyleft:** if you distribute KorekuDB or a modified version, you must pass
  on the same license and make the Corresponding Source available.
- **Network use (section 13):** if you modify KorekuDB and let other users
  interact with it remotely over a network — for example, a hosted or managed
  service running a modified `korekud` server — you must offer those users the
  Corresponding Source of your modified version. Running an unmodified copy
  does not trigger this obligation.
- **Changes:** modified versions must carry prominent notices stating that you
  changed the files and the date of any change.
- **Dependencies:** KorekuDB currently has zero external dependencies. Any
  future dependency (direct or transitive) must be license-compatible with
  AGPL-3.0-only; see [`AGENTS.md`](AGENTS.md) §13.

Every Rust source file starts with a copyright line, the
`SPDX-License-Identifier: AGPL-3.0-only` tag, and the standard AGPL notice.
Repository documentation is provided under the same license unless explicitly
stated otherwise. The licensing decision is recorded in
[ADR-0026](docs/decisions/architecture-decision-records.md#adr-0026--project-license-gnu-agpl-30-only).
