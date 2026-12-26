# KorekuDB Deployment and Administration Ecosystem

**Status:** M0 design (ADR-0003, ADR-0023); **no server, CLI, REST API,
dashboard or SDK exists in M1.** Product names and command syntax below are
proposed and finalized before their implementation milestones (OQ-21).
**Related:** PRD-03, PRD-25, [`architecture.md`](architecture.md),
[`replication.md`](replication.md), [`security.md`](security.md),
[`backup-recovery.md`](backup-recovery.md), OQ-20, OQ-21

## 1. Deployment modes

All three modes execute the same `korekudb-core` engine (ADR-0003).

### 1.1 Embedded

- The application links `korekudb-core` and calls the synchronous engine API
  in-process; no server process, sockets, or async runtime are required.
- The application owns one or more data directories selected by the operator /
  application configuration. The core operates on those files directly.
- Multiple databases inside one embedded instance follow the same instance →
  database → schema hierarchy and the same authentication/authorization model
  once M9 exists; the embedding application establishes the principal for a
  session.
- **Single-writer rule (proposed, OQ-20):** one engine instance may own a data
  directory for writing at a time. The directory manager will acquire an
  OS-level lock to prevent accidental concurrent writers (for example two
  processes or a server plus an embedded application). Read-only multi-process
  access and shared concurrency are not part of the initial model.
- Typical uses: desktop/edge applications, tests, embedded services, and
  language bindings that safely wrap the same core (section 7).

### 1.2 Standalone

- The `korekud` server binary wraps the core engine, owns a data directory,
  manages sessions/connections, and exposes protocol listeners:
  - native KorekuDB protocol (planned M8);
  - PostgreSQL-compatible wire protocol (planned M8);
  - administration REST API on a separate listener (M12);
  - cluster replication/control endpoint when clustering is enabled (M11).
- Applications connect over the network as clients. One standalone instance can
  host Statolumn, PayChain, Hanny, internal administration and other databases
  independently (PRD-02).
- The server is an adapter over the core: SQL execution, storage, transactions
  and security authorization all happen inside core modules.

### 1.3 Clustered

- Multiple `korekud` nodes, each with its own data directory and node identity,
  replicate data according to policies (`replication.md`).
- Default topology is primary/replica; multi-primary is explicitly enabled by
  an administrator. Cluster initialization, enrollment, discovery, failover,
  and conflict handling follow ADR-0015 through ADR-0018.
- Cluster membership/configuration and credentials are managed with the CLI
  (`koreku cluster`, `koreku peer`) and the admin REST API; replication uses a
  dedicated authenticated, encrypted endpoint separate from client ports.
- Clients connect to an authorized primary or replica according to policy;
  KorekuDB does not claim transparent multi-node serializability.

## 2. Process, data directory, and configuration model

- **Data directory:** operator-selected path containing the layout in
  `architecture.md` (`instance/`, `databases/`, `logs/`, `temporary/`). The
  server/embedded host never reads/writes database files outside the selected
  data directory except explicitly configured tablespace locations or
  backup/restore destinations.
- **Exclusive ownership:** `korekud` or an embedded process acquires the data
  directory lock at startup; if the lock is held, startup fails with a clear
  error. Lock implementation and stale-lock handling are OQ-20.
- **Configuration sources (proposed):** a server configuration file, environment
  variables, and command-line flags, with documented precedence (flags >
  environment > file > defaults). Configuration is validated at startup;
  invalid configuration fails with typed errors (never silently defaulted).
- **Secrets in configuration:** configuration files reference secrets
  (keystore entries, certificate/key file paths, KMS references, environment
  variables) rather than embedding plaintext passwords or private keys where
  avoidable; secret values are never printed in logs, startup banners, or
  diagnostics. CLI flags avoid secrets by default (prompt or credential file).
- **Example (illustrative only; fields finalized in M8/M9/M11):**

```toml
[server]
data_dir = "/var/lib/korekud"
listen_addresses = ["127.0.0.1"]   # loopback by default
native_port = 5433                  # proposed; final ports in M8
pg_wire_port = 5432                 # optional, disabled unless configured

[tls]
mode = "required"                   # remote connections require TLS
certificate = "instance/security/server.crt"
private_key_ref = "keystore:server-key"
```

- **Defaults are secure:** loopback-only listeners, TLS required for remote
  clients, database/cluster ports not exposed publicly by default, no default
  passwords, no anonymous administration.

## 3. Network listeners and ports (proposed allocation)

| Listener | Purpose | Default |
|---|---|---|
| Native protocol | First-party clients/SDKs | Prepared for M8; loopback only unless configured |
| PostgreSQL wire protocol | PG-compatible clients | Optional; disabled unless enabled in configuration; TLS required remotely |
| Administration REST API | CLI (remote), dashboard, automation | Separate listener; authenticated; TLS required remotely |
| Cluster control/replication | Node-to-node enrollment, replication, heartbeats | Only when clustering is enabled; dedicated authenticated mTLS endpoint |
| Local admin socket/mechanism | Local CLI administration | OS-protected local mechanism |

Port numbers are proposals finalized in M8/M11; deployment guides will list
them. Opening a listener to non-loopback interfaces is an explicit
configuration action and requires TLS/authentication configuration.

## 4. Native administration CLI: `koreku` (proposed syntax)

The CLI is a native administration and developer tool. Product binary names
proposed: `korekud` (server) and `koreku` (CLI). Global options include
`--host`, `--port`, `--database`, `--user`, TLS/credential options, and
`--output table|json`; cluster-local commands accept `--data-dir` where
applicable. Command groups (deliberate syntax, to be confirmed at M12):

```text
koreku database  create <name> | drop <name> | inspect <name> | list
koreku user      create <name> | alter <name> | drop <name> | list
koreku role      create <name> | alter <name> | drop <name> | grant <role> to <role> | revoke ...
koreku cluster   init [--data-dir <dir>] [--cluster-name <name>]
                 enroll --token-file <file> [--data-dir <dir>]
                 status | rotate-credentials | revoke-node <node>
koreku peer      list | add <endpoint> | remove <node>
koreku backup    create [--database <name>] [--incremental] [--destination <name>]
                 list | verify <backup-id> | restore <backup-id> --target <dir> [--time <t>]
koreku replication status [--database <name>]
koreku health    [check]
koreku migrate   status | apply [--database <name>]
koreku server    start | status | stop          # service/local process helpers
```

Rules: every command maps to an authorized engine/administration operation
(never direct file manipulation), is auditable, returns non-zero exit codes on
failure, supports machine-readable output, and never prints secrets. Final
names/flags are confirmed with the project owner before M12 (OQ-21).

## 5. Administration REST API

- An authenticated administration API for authorized management operations. It
  is **not** an unrestricted replacement for the database protocol: it does not
  provide arbitrary SQL execution or bypass database authorization.
- Runs on a separate listener from database protocols; versioned paths
  (e.g., `/v1/...`); JSON request/response bodies; TLS required for non-local
  access; authenticated via API key or session credential with the same
  role/privilege engine as other interfaces; operations audited.
- Proposed resource groups (details in M12):

| Resource group | Operations |
|---|---|
| `/v1/databases` | list, inspect, create, drop, settings |
| `/v1/roles`, `/v1/grants` | users/roles, membership, grants/revokes |
| `/v1/cluster` | status, init/enroll coordination, nodes, credential rotation/revocation |
| `/v1/peers` | list/add/remove |
| `/v1/replication` | policies, status, positions, conflict queue/resolution |
| `/v1/backups` | create/list/inspect/verify/restore requests, schedules, destinations |
| `/v1/health`, `/v1/monitoring` | health checks, metrics/status snapshots |
| `/v1/migrations` | migration status/apply |

- Example (illustrative): `GET /v1/databases` with `Authorization: Bearer
  <api-key>` returns the databases the principal may inspect, subject to the
  same privilege checks as `koreku database list`. Error responses do not leak
  secrets or internal paths.
- The API is for administration/automation; data queries and DML/DDL continue
  to use the database protocols or CLI/SDK paths.

## 6. Web management dashboard

- A separate application (not embedded in the database engine) that uses the
  authenticated admin REST API and follows the same authorization rules; it
  never accesses storage files or bypasses database authorization.
- Planned functions: database management and settings; schema/table/object
  inspection; users, roles, grants; query monitoring (sessions/statistics from
  authorized endpoints); replication status and conflict queue; backup
  management and verification status; cluster administration (enrollment,
  peers, failover status); health/monitoring dashboards.
- Security: secure session handling, CSRF/CORS protections appropriate for a
  browser client, output encoding for catalog/query text, no secret display,
  least-privilege API credentials. Technology choice is OQ-21; implementation
  in M12.

## 7. Language SDKs

First-party SDKs eventually for **Rust, Python, JavaScript/TypeScript, Go, Java,
C#**:

- **Common protocol:** non-Rust SDKs communicate via the documented native
  KorekuDB protocol (and/or PostgreSQL wire where appropriate); they do not
  implement a database engine. Query/parameter/result/type mappings follow the
  canonical type definitions (`data-types.md`).
- **Rust:** direct `korekudb-core` embedding plus a native protocol client.
- **Embedded mode for other languages:** suitable language bindings/FFI wrappers
  around the same core engine (e.g., a stable C ABI exposing core sessions) —
  never separate engines or reimplemented storage/SQL. FFI layers follow memory
  safety rules and are introduced with their own design review.
- SDK releases are versioned against protocol/storage compatibility and tested
  against the server matrix; connection pooling, TLS, authentication (API keys,
  SCRAM), type mapping, and error handling follow the common protocol
  specification. No SDK exists in M1.

## 8. Operations, upgrades, and migrations

- **Packaging:** `korekud` and `koreku` binaries per platform (plus embedded
  library crate); service definitions are deployment artifacts, not core code.
- **Health checks:** CLI `koreku health` and REST `/v1/health` report process,
  storage, WAL/recovery, replication lag, and backup status without secrets.
- **Upgrades:** storage format version negotiation and migration procedures are
  documented per format change (ADR-0025); the engine refuses to open
  incompatible formats and never auto-migrates silently. Clustered rolling
  upgrades are a later M11+ concern with explicit version compatibility rules.
- **Migrations:** `koreku migrate` applies tracked, transactional database
  schema migrations (M12); PostgreSQL migration support is described in
  `sql-compatibility.md`.

## 9. Milestones

M8: standalone server, native protocol, PostgreSQL wire protocol. M11:
clustered deployment (enrollment, discovery, replication, failover). M12: CLI,
REST admin API, dashboard. M13: SDKs and deployment packaging/embedded
bindings. M1: none of these components exist; only the core storage foundation
is implemented.

**Open questions:** OQ-20 (data-directory locking, embedded multi-process
access), OQ-21 (final CLI syntax, REST resource model, dashboard technology).
