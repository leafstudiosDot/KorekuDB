# AGENTS.md — Persistent Rules for KorekuDB Development

These rules apply to every developer and AI agent working in this repository.
Read them before changing anything. User instructions take precedence over this
file; when this file and an accepted specification disagree, stop and resolve
the discrepancy in documentation rather than guessing.

## 1. Project identity and independence

- KorekuDB is an independent relational database engine written in Rust. The
  storage engine, transaction system, catalog, type system, query engine,
  protocol, replication and administration tooling are implemented in this
  project.
- **Never** use SQLite, PostgreSQL, MySQL, RocksDB, redb, LMDB, sled, DuckDB,
  or any other database/storage engine as a backend, dependency, code
  generator, or shortcut. Supporting crates are allowed only for low-level
  primitives (crypto, serialization, networking, compression, CLI/HTTP for
  non-core adapters) after dependency evaluation.
- Never claim capabilities that are not implemented and tested. Distinguish
  implemented, planned, proposed, and unsupported in code comments, README and
  docs.

## 2. Git and repository safety (mandatory)

**Git write commands are prohibited.** Do not run:

- `git add`, `git commit`, `git push`, `git pull`
- `git reset`, `git checkout`, `git switch`, `git stash`, `git restore`,
  `git clean`
- `git merge`, `git rebase`, `git cherry-pick`, `git revert`
- `git branch` creation/deletion/rename, `git tag` creation/deletion
- `git config` modifications, hooks installation, or anything else that
  modifies repository state, history, branches, tags, remotes, or the staging
  area.

Read-only Git commands are allowed when needed: `git status`, `git diff`,
`git log`, `git show`, `git ls-files` (and equivalent read-only inspection).
The user handles all Git operations manually.

File safety:

- Do not delete unrelated project files, user-authored docs, or source files
  without a clear technical reason stated in your report.
- Inspect files before overwriting; preserve useful existing work and document
  significant replacements.
- Do not remove existing database data directories or run destructive database
  operations.
- Do not generate real cluster keys, certificates, or credentials, and do not
  connect to production database servers, during ordinary development tasks.
- Never put private or secret information in documentation, test fixtures,
  logs, or commits.

## 3. Start-of-task requirements

Before coding:

1. Read `docs/requirements.md`, `docs/development-roadmap.md`, the relevant
   subsystem specifications, and the ADR register.
2. Check the current milestone status. Do not implement a later milestone's
   scope unless the task explicitly says so; complete M(n) prerequisites first.
3. Inspect the actual filesystem/code; do not assume the repository matches
   documentation.
4. For a major subsystem, confirm its specification/decisions are documented
   before implementation. If you must make a significant decision, add an ADR
   first or alongside the change.

## 4. Rust coding conventions

- Edition 2024, `korekudb-core` library crate. Core crates use
  `#![forbid(unsafe_code)]`; do not add `unsafe` without explicit user
  approval, a soundness argument, and tests. Prefer no unsafe anywhere.
- Format with `cargo fmt` (verification uses `cargo fmt --all -- --check`).
  All code must pass `cargo clippy --all-targets -- -D warnings`.
- Prefer explicit, readable types over clever generics/abstractions. Keep
  public APIs small, intentional, and documented (rustdoc on all public items).
- Use checked arithmetic (`checked_add`, `checked_mul`, `checked_sub`, checked
  conversions) for all offsets, lengths, counts, and file-size calculations.
  Never use wrapping/truncating arithmetic for storage math.
- Avoid panics for normal error handling. No `unwrap`, `expect`, `panic!`,
  `unreachable!`, or out-of-bounds indexing on fallible production paths;
  return typed errors instead. `unwrap`/`expect` are acceptable in tests where
  failure clearly indicates a test bug, and for compile-time-constant slice
  conversions only if impossible to fail by construction—prefer infallible
  slice patterns/helpers anyway.
- Document why non-obvious decisions were made (comments where the reason is
  not obvious from code).
- Keep modules independently testable with unit tests close to the code.
- Do not create empty placeholder modules for future subsystems. Add modules
  when their milestone starts.

### Module organization and architectural boundaries

- One module per subsystem under `src/`; keep the public re-exports in
  `src/lib.rs` intentional.
- `korekudb-core` is runtime-agnostic and synchronous: **no dependency on
  networking, async runtimes, HTTP, TLS, CLI, or web crates** in core.
  Server/CLI/admin adapters live outside the core and depend on it, never the
  reverse.
- Planned layers: storage → WAL → buffer pool → transactions → catalog/types/
  records → indexes → SQL. Upper layers may use lower layers; lower layers
  never depend on upper layers.
- Cross-subsystem formats (storage files, WAL, catalog, wire protocols) must be
  specified in `docs/` before or with implementation.

## 5. Error handling

- Use the centralized `crate::error::Error` and `Result<T>` (see ADR-0009).
  Add specific variants when a new failure category is needed; keep errors
  matchable, with operation/path context for I/O.
- Map `std::io::Error` errors explicitly (permission vs already-exists vs
  other I/O); never swallow or ignore I/O results (`let _ = ...` on I/O is a
  bug unless explicitly justified and documented).
- I/O failures, sync failures, and corruption must be reported, never hidden.
- Never silently repair, truncate, or extend corrupt/invalid files. Reject with
  a precise error.
- Do not use `Box<dyn Error>` in core public APIs. Implement `Display` and
  `std::error::Error::source` for error types.
- Each new error path needs a test (unit or integration) that triggers it.

## 6. Testing requirements

- Every behavioral change needs automated tests: unit tests for modules and
  integration tests for end-to-end behavior. Bug fixes need regression tests.
- Test both success and failure paths (invalid arguments, corrupt inputs,
  permission/I/O failures where portable, boundary conditions, overflow).
- Use isolated temporary directories/files for filesystem tests (under the OS
  temp directory with unique names) and clean them up automatically (RAII
  guard); never write test data into the repository or real data directories.
- Tests must be deterministic and parallel-safe. Avoid timing sleeps and
  network dependencies in unit tests.
- Before declaring work done, actually run and report:
  - `cargo fmt --all -- --check`
  - `cargo check --all-targets`
  - `cargo test --all-targets`
  - `cargo clippy --all-targets -- -D warnings`
- Never report tests as passing unless they were executed successfully. If
  something fails or is skipped, say so and document why.
- For storage-format changes, add golden-byte tests pinning layout, checksum
  values, and error variants.

## 7. Documentation requirements

- Documentation is part of the definition of done. Update affected docs
  (`architecture.md`, `storage-format.md`, `data-types.md`, `transactions.md`,
  `replication.md`, `security.md`, `backup-recovery.md`,
  `sql-compatibility.md`, `deployment.md`, `development-roadmap.md`, ADRs,
  `README.md`) in the same change as code.
- Single source of truth per topic; link instead of duplicating. If two docs
  conflict, fix the conflict, don't add a third version.
- Record every architecturally significant decision in
  `docs/decisions/architecture-decision-records.md` using the template in
  `docs/decisions/README.md`: ID, title, context, decision, alternatives,
  consequences, milestone, status, origin. Add new ADRs; never rewrite history
  in place (supersede instead).
- Clearly separate **confirmed user requirements** from **engineering
  recommendations** and **open questions (`OQ-nn`)**. Never promote an
  assumption to a confirmed requirement without explicit user confirmation.
- Update the milestone tracker in `docs/development-roadmap.md` with status,
  implemented components, tests actually run, acceptance criteria,
  dependencies, and outstanding issues. Statuses: `NOT STARTED`, `IN PROGRESS`,
  `BLOCKED`, `COMPLETED`. Only mark `COMPLETED` when acceptance tests pass and
  required documentation exists.
- Never claim production readiness, SQL/PostgreSQL compatibility, encryption,
  replication, backup guarantees, or ACID behavior beyond what is implemented
  and tested.

## 8. Dependency evaluation

For every new external crate:

1. State its purpose and which module uses it.
2. Explain why the Rust standard library is insufficient or why the dependency
   is justified.
3. Evaluate security (maintenance activity, advisories, unsafe usage, transitive
   dependencies, and license compatibility with AGPL-3.0-only — see §13) and
   alternatives.
4. Check it does not duplicate existing project functionality.
5. Avoid database engines/storage engines (prohibited), large frameworks, and
   unnecessary dependencies. Prefer zero dependencies where reasonable.
6. Record the decision in the change description and, when architecturally
   significant, an ADR. Add only to the crate that needs it (core stays lean;
   adapter-only deps never enter core).

M1 currently uses **zero external crates**; keep it that way unless justified.

## 9. Security requirements

- Never implement custom cryptographic algorithms, PRNGs, password hashing, or
  key derivation. Use vetted crates under the dependency policy.
- Never log, print, format in `Debug`, return in errors/admin APIs, or store in
  database metadata/storage headers: passwords, API keys, enrollment secrets,
  private keys, encryption keys, or plaintext secret material. Tests must
  verify secret-free error/log paths where applicable.
- Storage headers never contain secrets. M1 format 1.0 has no encryption
  fields; do not add speculative cryptographic metadata without a documented
  format and plan.
- Encryption, TLS, authentication and authorization are M9+ features; follow
  `security.md` and `replication.md` (enrollment, existing-data choices,
  failover fencing, three explicit choices, no auto-overwrite, no deletion
  outside the chosen data directory).
- Untrusted extensions must never get unrestricted native execution
  (ADR-0022).
- Remote access defaults to loopback-only, TLS-required; do not expose database
  ports publicly by default or scan the internet for peers.

## 10. File-format compatibility rules

- On-disk formats are versioned contracts: document byte layout, endianness,
  field sizes/offsets, checksums, validation order, and version compatibility
  rules before/with implementation.
- Format 1.0 (header 4096 bytes, pages 4096 bytes, little-endian, magic
  `KOREKUDB`, CRC-32/ISO-HDLC at offset 40, zero reserved bytes 44..4095,
  derived page count) is implemented and **frozen** as described in
  `docs/storage-format.md`. Do not silently change fields, offsets, checksum
  coverage, or validation order. Any change requires a documented format
  version decision/ADR.
- Unknown major/minor versions, unknown feature flags, non-zero reserved bytes,
  invalid page sizes/IDs and invalid lengths are rejected, never guessed.
- Reserved bytes/flag bits may only be assigned by a format specification
  revision. Do not add speculative fields for future features; list the intended
  evolution hook instead (ADR-0025).
- Serialization must be architecture-independent: no `repr(C)` dumps, no host
  endianness, no persisted `usize`, no uninitialized padding.
- Preserve backward compatibility or provide explicit, tested migrations.

## 11. Milestone discipline

- The official milestones are M0–M14 in `docs/development-roadmap.md`. Do not
  skip ahead or implement non-goals of the current milestone.
- M1 non-goals (must not be added in M1): SQL parser, query execution,
  transactions, MVCC, buffer pool, WAL, crash recovery, B+ tree, table
  management, database server, networking, peer discovery, replication,
  authentication, encryption at rest, REST API, dashboard, SDKs.
- If a task's scope is unclear, prefer the smaller scope consistent with the
  current milestone and record remaining work in the roadmap.
- Acceptance criteria must be concrete and testable. Do not reword criteria to
  make them pass; fix the implementation or record the milestone as not
  complete.
- After finishing a milestone, record the exact verification commands and
  results, test counts, and known limitations in the roadmap and final report,
  then recommend the next milestone.

## 12. Definition of done checklist

- [ ] Scope matches the current milestone and requirements.
- [ ] Format/API/security decisions documented (ADR if significant; specs
      updated).
- [ ] Code formatted, clippy-clean, documented public API, no unsafe/panics.
- [ ] Unit + integration tests added/updated for success and failure paths.
- [ ] All four verification commands executed successfully; results recorded
      truthfully.
- [ ] Docs, README, roadmap, and ADR status/index updated consistently.
- [ ] No secrets, no unrelated deletions, no Git write commands executed.
- [ ] New files carry the required copyright/SPDX notice; LICENSE remains
      unmodified; README/ADR/requirements stay consistent with the license.

## 13. License and copyright compliance

- **Project license:** KorekuDB is licensed under the GNU Affero General Public
  License, version 3 only (`AGPL-3.0-only`), recorded in ADR-0026 and
  PRD-29. `LICENSE` at the repository root is the authoritative text.
- **Keep `LICENSE` verbatim:** it contains the unmodified official GNU AGPLv3
  text. Never add project names, copyright holders, or edits to `LICENSE`;
  the license itself forbids changing its text. Put project notices in
  `README.md` and source headers instead.
- **Crate metadata:** `Cargo.toml` must declare `license = "AGPL-3.0-only"`.
  Do not use the deprecated `AGPL-3.0` identifier or claim "or later" unless
  the project owner explicitly changes the licensing decision in a new ADR.
- **Source headers:** every Rust source file (including tests) must begin with:
  the project description line, `Copyright (C) 2027 leafstudiosDot`,
  `SPDX-License-Identifier: AGPL-3.0-only`, and the standard AGPL notice
  adapted to version 3 only (copy the header from an existing file). New
  source files must include it.
- **Documentation:** repository documentation is under AGPL-3.0-only unless a
  document explicitly states otherwise. Keep the license section in
  `README.md`, ADR-0026, PRD-29, and this file mutually consistent.
- **Third-party content:** do not copy code, documentation, or test fixtures
  with licenses incompatible with AGPL-3.0-only into the repository.
  Compatible third-party material requires attribution and its license notice.
- **Dependencies:** every external dependency (direct and transitive) must be
  license-compatible with AGPL-3.0-only. Record the SPDX identifier(s) and
  license conclusion in the dependency evaluation (§8). Proprietary, unknown,
  or AGPL-3.0-incompatible dependencies are rejected.
- **Network-use obligation:** AGPL-3.0 section 13 requires that users
  interacting with a modified version over a network are offered its
  Corresponding Source. Server/admin features (M8, M11, M12) and deployment
  documentation must preserve the ability to meet this obligation; never add
  terms that restrict license rights.
- **Verification:** before declaring work done, confirm the SPDX header in
  every `.rs` file, `cargo metadata --no-deps --format-version 1` reports
  `"license":"AGPL-3.0-only"`, and `LICENSE` matches the official FSF text
  (normalized SHA-256
  `0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0`).
- This section is engineering policy, not legal advice.
