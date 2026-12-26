# KorekuDB Security Architecture

**Status:** M0 design (ADR-0018, ADR-0019, ADR-0020, ADR-0022); **not
implemented in M1** (security core and encryption at rest planned for M9;
cluster security integrates with M11)
**Related:** PRD-17, PRD-21, PRD-22, PRD-24, [`replication.md`](replication.md),
[`deployment.md`](deployment.md), [`backup-recovery.md`](backup-recovery.md),
OQ-02, OQ-17, OQ-18

This document is the long-term security architecture: authentication,
authorization, audit, encryption at rest, key management, cluster credential
handling, and extension isolation. Confirmed requirements come from the
project brief; cryptographic mechanisms labelled "proposed" are engineering
recommendations to be finalized and reviewed before M9 coding. M1 implements
none of these features and adds no security metadata to the storage format.

## 1. Principles and threat model

**Principles**

1. **Deny by default**, least privilege, defense in depth, complete mediation.
2. **One authorization engine** for native protocol, PostgreSQL wire, REST,
   CLI, dashboard, and embedded API. No interface bypasses authorization.
3. **No custom cryptography.** Only vetted, maintained libraries and standard
   constructions (TLS 1.3, AEAD, Argon2id/SCRAM, Ed25519/X.509, OS CSPRNG).
4. **Secrets never leak:** not in logs, error messages, audit details, admin
   APIs, telemetry, database metadata, or storage headers.
5. **Explicit administration:** destructive or trust-changing operations require
   authorization and confirmation; key and credential operations are audited.
6. **Security does not depend on secrecy of the design** (format and protocols
   are documented; only keys and credentials are secret).

**Assets:** database contents; data encryption keys and key-encryption keys;
node/cluster authority private keys; user credentials and API keys; enrollment
tokens; audit records; backup contents and keys; availability of the service.

**Threat actors considered:** unauthenticated network clients; authenticated
users attempting privilege escalation or unauthorized data access; compromised
or revoked cluster nodes; eavesdroppers/man-in-the-middle on networks; a stolen
backup or data directory (encryption at rest); malicious or buggy extensions;
insiders with limited roles (audited); accidental secret leakage via logs or
diagnostics. Out of scope for this document: hardware/firmware attacks, an
attacker with full root/administrator control of a running node and its live
memory unless mitigated by external KMS/HSM.

## 2. Authentication

| Method | Use | Proposed mechanism |
|---|---|---|
| Password | Users on native protocol / PG wire | Stored as salted verifier (never plaintext). PG wire: SCRAM-SHA-256 exchange. At-rest verifier: Argon2id-derived key or SCRAM-compatible salted verifier (M9 specification; password change re-derives). |
| TLS (server certificate) | All remote client connections | TLS 1.3; server certificate validated by client; remote connections require TLS by default. |
| Client certificates (mTLS) | Users/roles mapped to client certificates | Certificate validated against configured CA; subject/SAN mapped to a role or principal; revocation respected. |
| API keys | REST admin API, automation | Random high-entropy token with public identifier prefix; only a cryptographic hash of the secret is stored; scoped permissions, expiry, revocation; constant-time verification; never logged. |
| Node certificates (mTLS) | Cluster replication, enrollment, control plane | Each node has a distinct key pair and certificate signed by the cluster authority; revocation and rotation supported. |
| Local/embedded bootstrap | First administrator, embedded applications | Protected local bootstrap credential/OS-level access; same role/authorization model applies once a principal is established. |

- Authentication failures return generic errors that do not reveal user
  existence or secret details, are rate-limited/logged without secrets, and
  are audited.
- Password verifiers and API key hashes are never exported in logical dumps or
  readable by non-administrators.
- Remote access is disabled by default beyond loopback/configured interfaces;
  remote connections require TLS unless an explicit, audited insecure-local
  override exists for a trusted loopback/test configuration.

## 3. Authorization model

### 3.1 Principals and roles

- Users are roles with login capability; roles group privileges. Role
  membership can be inherited automatically or marked non-inherit; sessions can
  `SET ROLE` to roles they are members of. Membership cycles are rejected.
- Objects have owners with implicit privileges; ownership transfer is an
  authorized, audited operation.
- A bootstrap superuser/administrator role exists for initial setup; its use
  is audited. Built-in system roles are documented and cannot be deleted.
- Privileges are granted with `GRANT` and removed with `REVOKE`, with
  `WITH GRANT OPTION`/`WITH ADMIN OPTION` chains. Revocation handles dependent
  grants according to documented dependency rules (`RESTRICT` vs `CASCADE`
  behavior); a revoked privilege cannot persist through grant chains.
- Default privileges for newly created objects are explicit (default: only
  owner and superuser; `PUBLIC` gets no privileges unless explicitly granted).

### 3.2 Permission hierarchy

| Level | Privileges (initial set) |
|---|---|
| **Cluster / instance** | Cluster administration, node/enrollment management, key management, backup/replication/security administration, cluster-level monitoring. |
| **Database** | `CONNECT`, `CREATE` (schemas), `TEMP`, plus administrative capabilities for backup policy, replication policy, encryption configuration where granted. |
| **Schema** | `USAGE`, `CREATE`. |
| **Table / view** | `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`, `REFERENCES`, `TRIGGER`. |
| **Column** | `SELECT`, `INSERT`, `UPDATE` (table-level privileges imply column privileges unless revoked at column level per the M9 catalog design). |
| **Sequence** | `USAGE`, `SELECT`, `UPDATE`. |
| **Function / procedure** | `EXECUTE` (with separate grant options where applicable). |
| **Type / domain** | `USAGE`. |
| **Tablespace** | `CREATE`. |

- Privilege checks are evaluated at bind/plan time and re-checked where
  execution expands access (e.g., views run with definer vs invoker rules
  defined in M7/M9; default proposed: security-invoker semantics with explicit
  rules for views/functions).
- **Cross-database reads** (ADR-0014) require effective privileges in every
  referenced database: `CONNECT` on the database, `USAGE` on schemas, and
  object privileges on referenced objects. Cross-database writes are rejected
  regardless of privileges.
- System catalogs expose only objects/privileges visible to the principal
  (matching policy defined with `sql-compatibility.md`); restricted columns
  (password verifiers, key references) are never readable by ordinary roles.
- Authorization applies identically in embedded mode, native protocol, PG wire,
  REST admin API, CLI and dashboard. The dashboard authenticates as a
  principal with its own granted roles and never uses a privileged backdoor.

## 4. Audit logging

- Audited events include: authentication success/failure and lockouts,
  authorization denials where required, role/user/privilege changes, DDL,
  administrative operations (backup/restore, replication policy, promotion,
  enrollment, revocation, rotation), key-management operations, security
  configuration changes, and conflict-resolution decisions.
- Each audit record includes timestamp (UTC), principal, effective role,
  source endpoint/session (where applicable), action, target object, outcome,
  and correlation/session ID. Secrets, passwords, keys, tokens, and sensitive
  row values are never included.
- Audit records are written to an append-only audit stream that survives
  transaction rollback (security events are not undone by `ROLLBACK`).
  Storage is local by default with optional forwarding to remote logging/SIEM;
  access is restricted to security administrators. Tamper-evidence
  (hash-chaining/signing) is evaluated in M9.
- Audit logging failures for security-critical events are surfaced and
  configurable (fail-closed vs alerting policy documented in M9).

## 5. Encryption at rest

Encryption at rest is configurable at **database** level and **tablespace**
level; each database has a separate data encryption key (confirmed
requirement). It is **not implemented in M1**.

### 5.1 Envelope encryption (proposed, ADR-0019)

```text
KEK (instance/cluster key-encryption key; in keystore/OS store/KMS, outside DB metadata)
 ├── wraps DEK_db1 (per-database data key) ── encrypts tablespace/data pages of DB1
 │      └── wraps DEK_ts (per-tablespace key, optional) ── encrypts tablespace pages
 ├── wraps DEK_db2 ...
 └── wraps backup keys / other wrapped keys
```

- **Algorithms:** AEAD with AES-256-GCM or ChaCha20-Poly1305 (selection and
  crate approval with dependency evaluation; no custom ciphers). Key wrapping
  uses the same approved AEAD/KW constructions from vetted crates. Randomness
  comes from the OS CSPRNG.
- **Nonces:** unique per key; derived from/bound to unique file identity, key
  generation, and page/chunk location so a nonce never repeats under the same
  key. A deterministic construction (e.g., key generation ‖ file id ‖ page id)
  is specified with the encrypted file format before M9 implementation (OQ-02).
- **Associated data:** binds database identity, file identity/role, page or
  chunk location, format version, and key generation so ciphertext cannot be
  swapped between files/pages/versions without detection.
- **Encrypted file format:** a versioned header (metadata only: cipher suite,
  key identifier, key generation, file identity—never key material or plaintext
  secrets) plus encrypted pages/chunks. The M1 header (ADR-0005) has no
  speculative encryption fields; encrypted formats arrive via versioned format
  evolution (OQ-02).
- **Scope:** database-level keys protect its data/catalog/index/WAL content;
  tablespace-level keys protect pages stored in that tablespace. Metadata files
  requiring confidentiality are encrypted under the appropriate database key;
  instance-level public metadata remains integrity-protected. WAL, temporary
  files, and backups containing user data require protection consistent with
  their data (WAL encryption/secure temporary handling specified in M9/M10).

### 5.2 Key management, rotation, recovery

- KEKs live outside database metadata: an instance keystore with restrictive
  permissions, OS keystore, or external KMS through a pluggable interface.
  Database metadata stores only key identifiers/references and wrapped key
  material where the design requires it (never plaintext keys).
- **KEK rotation:** re-wrap database/tablespace DEKs under the new KEK; old
  wrapped copies are invalidated per procedure.
- **DEK rotation:** new pages/data are encrypted under the new key generation;
  existing data is re-encrypted in the background or lazily with generation
  tracking; completion and old-key retirement are tracked and audited.
- **Recovery:** a documented recovery-key/escrow procedure (e.g., additional
  wrapping under an offline recovery key or threshold shares) must exist before
  encryption ships; losing all copies of a key means data is unrecoverable.
  Recovery operations are authorized, audited, and never log key material.
- **External KMS:** optional integration via a provider trait; the engine
  requests wrap/unwrap operations without exposing plaintext keys to logs or
  admin APIs.
- Memory containing keys uses best-effort zeroization and restricted exposure
  via approved crates; keys are never formatted into `Debug` output.
- Backups use backup-specific encryption keys (or wrapped DEKs) as described in
  `backup-recovery.md`.

### 5.3 M1 boundaries

No encryption code, key storage, or key fields exist in M1. Format 1.0 files
are plaintext and checksummed only for accidental corruption. No cryptographic
metadata is added speculatively.

## 6. Cluster and node security

Cluster security is specified in `replication.md` (ADR-0018):

- Cluster identity and authority credentials are generated at initialization;
  enrollment uses a signed, single-use, expiring enrollment bundle transferred
  out-of-band; temporary enrollment credentials are distinct from permanent
  node credentials.
- Nodes receive individual key pairs and certificates signed by the cluster
  authority; all node-to-node replication/enrollment/control traffic uses
  authenticated, encrypted channels (mTLS/TLS 1.3).
- Revocation removes a node's ability to authenticate, vote, hold leases,
  replicate, or connect. Rotation replaces credentials without changing node
  identity semantics. Stale/compromised nodes are fenced (ADR-0017).
- Per-database encryption keys are separate; replicating encrypted databases
  requires an explicit, documented key/re-encryption flow (OQ-17), never
  plaintext key transfer in metadata or logs.
- Key material and enrollment secrets never appear in database metadata,
  headers, or logs.

## 7. Extension security model (ADR-0022)

- Extensions are installed, upgraded, enabled/disabled, and removed only by
  authorized administrators, with audit records including version, origin and
  signature/verification information.
- Every extension declares required capabilities (e.g., specific system
  interfaces, network, filesystem paths, resource limits). Capabilities are
  granted explicitly and are least-privilege.
- Untrusted extensions never receive unrestricted native execution. Proposed
  isolation: WebAssembly sandbox with no ambient capabilities, or an isolated
  worker process with OS-level sandboxing and CPU/memory/time/I/O limits; the
  final choice is OQ-18 (M14).
- Trusted built-in modules are compiled into the engine and reviewed like core
  code. SQL-level extensions run in-engine with defined privileges and resource
  limits.
- Extension failure must not corrupt storage or bypass authorization; extension
  state changes are transactional where feasible and crash-safe.

## 8. Interface and operational security

- **Native protocol:** TLS 1.3 for remote connections, SCRAM-based password or
  certificate authentication, per-session authorization context, protocol
  message size limits and rate limiting.
- **PostgreSQL wire protocol:** compatibility layer enforces the same
  authentication/authorization/TLS policy (SCRAM-SHA-256, TLS); PG-specific
  settings never bypass KorekuDB permissions.
- **REST admin API:** separate authenticated listener/endpoint, scoped
  credentials/API keys, per-operation authorization, CSRF/CORS protections
  suitable for browser use, input validation, audit logging, and no arbitrary
  query execution (it is not a replacement for the database protocol). TLS
  required for non-local access.
- **Dashboard:** separate application; authenticates users and calls the admin
  API; never accesses storage files or bypasses authorization; follows secure
  session/cookie practices; output encoding prevents injection in displayed
  catalog/query text.
- **CLI:** local administration uses protected credential files or prompts;
  remote operations use the authenticated APIs; secrets are not passed in
  process arguments by default and never printed.
- **Diagnostic logs/errors:** structured logs redact secrets; error messages
  are useful without leaking credentials or key material; debug/telemetry
  features cannot dump keys.
- **Secure defaults:** loopback binding unless configured otherwise; TLS
  required for remote clients; no default passwords; least-privilege bootstrap
  guidance documented for operators; database ports not publicly exposed by
  default.

## 9. Dependencies and library guidance (for M9 and later)

Candidate vetted crates to evaluate with ADR-0024 dependency justification
(none are currently dependencies): `rustls` (TLS 1.3), a vetted crypto provider
(`ring` or `aws-lc-rs`), `argon2`, `aes-gcm` / `chacha20poly1305`, `hkdf`,
`zeroize`, `secrecy`, `getrandom`, an X.509 crate (e.g., `rcgen`/`x509-parser`
as appropriate). No cryptography, random number generation, key derivation, or
certificate handling is implemented from scratch. Dependency selection is
recorded when added, with security/maintenance review.

## 10. Milestones, acceptance criteria, and open questions

**Milestones:** M9 delivers authentication (password/TLS/mTLS/API keys), the
role/privilege model and catalog, audit logging, key management, and encryption
at rest at database/tablespace level with rotation/recovery procedures. M11
delivers cluster identity, enrollment, node mTLS, revocation/rotation, and
fencing. M12 integrates admin API/dashboard security. M14 delivers extension
sandboxing. M1 implements none of this.

**Acceptance criteria (M9, broad):** authentication methods implemented and
tested; authorization enforced on every surface with privilege inheritance and
revocation tests; audit records for security-relevant events without secrets;
encryption at database and tablespace level with separate keys, rotation, and
documented recovery; no plaintext key/secret in metadata, headers, logs, or
admin responses (verified by tests/reviews); permission-denied and
authentication-failure tests for every protocol.

**Open questions:** OQ-02 (encrypted header/metadata layout), OQ-17
(KMS/keystore backends, envelope format, escrow/recovery, rotation
orchestration), OQ-18 (extension sandbox), OQ-11/OQ-13 (privilege catalog and
PG compatibility surfaces).
