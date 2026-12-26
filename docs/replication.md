# KorekuDB Replication and Distributed Architecture

**Status:** M0 design (ADR-0015, ADR-0016, ADR-0017, ADR-0018); **not
implemented in M1** (planned for M11, with WAL in M2, backup/snapshots in M10,
security infrastructure in M9)
**Related:** PRD-13 through PRD-20, [`transactions.md`](transactions.md),
[`backup-recovery.md`](backup-recovery.md), [`security.md`](security.md),
OQ-14, OQ-15, OQ-17

Replication is a major architectural feature and is documented here before any
implementation. This specification separates **confirmed requirements** from
**proposed mechanisms** (to be finalized in a protocol specification before
M11 coding). Nothing in this document is implemented in M1.

## 1. Topology

- **Default mode: primary/replica.** One authorized primary accepts writes for
  a replication scope; replicas apply the primary's stream and serve reads as
  configured. Replicas can be chained if specified later.
- **Multi-primary:** disabled by default; must be explicitly enabled by an
  administrator for a defined set of nodes and scope. Every node in a
  multi-primary group may accept writes according to its configured
  availability policy.
- **Cluster membership:** nodes have stable node identities (ADR-0018). A
  cluster configuration declares members, roles, replication scopes/policies,
  and voting/witness participation.
- **Independent policies:** an individual cluster may have multiple nodes and
  independently configured replication policies per instance, database, or
  schema.
- **Primary authority** is not inferred from reachability alone (section 8).

## 2. Replication scope and policies

Replication is configurable at:

| Scope | What is replicated |
|---|---|
| **Instance** | All databases of the instance (each database remains independently identified and ordered). |
| **Database** | One database's changes (catalog/DDL and data for that database). |
| **Schema** | Objects inside one schema of a database (tables, sequences, types, etc. belonging to that schema). |

A **replication policy** identifies: the replication scope (what objects are
replicated), source and target node(s), synchronization mode and
acknowledgment requirements, conflict resolution policy (multi-primary), and
encryption handling. Policies are stored in cluster/instance metadata (not in
database data files) and validated against object dependencies. Policy changes
are administrative actions with audit records.

Scope rules and constraints:

- Per-database policies can differ (for example replicate database A fully,
  schema S of database B, and nothing from database C).
- Schema-scoped replication is a **logical** replication capability: it
  replicates changes to selected objects, DDL affecting them, and required
  type/sequence metadata. Objects referenced across schema boundaries require
  policy validation (a replicated table referencing a non-replicated table is
  rejected or requires a policy covering the dependency).
- Cross-database transactions do not exist (ADR-0014), so policies never split
  a transaction across databases.
- Sequences are handled per policy: replicated sequence state can conflict in
  multi-primary; documented options include node-specific ranges/allocators or
  non-replicated node-local sequences (proposed, OQ-14).
- Physical/snapshot copies always operate per database or instance; schema-level
  replicas initialize from a consistent snapshot projected to the policy's
  objects plus a log position.

## 3. Replication stream and positions

Proposed architecture (final protocol in the M11 specification, OQ-14):

- Every database change is recorded in WAL (M2) and can be decoded into a
  **change stream** ordered by log sequence number (LSN) within a database.
  Whole-instance/database replicas may use physical WAL shipping; scoped and
  multi-primary replication require a logical, transaction-aware stream
  (row/DDL changes with origin/version metadata).
- **Replication positions** identify progress in the stream (LSN or
  logical position), per policy per target. Positions are tracked by receivers
  and reported back to senders for retention/acknowledgment.
- **Replication origins** identify where a change was first produced. Changes
  applied from another node retain origin metadata and are not re-replicated
  back to their origin.
- Transactions are streamed as atomic units: a replica applies and makes
  visible all changes of a committed transaction together, in commit order per
  database stream. Large transactions may be streamed incrementally but commit
  visibility remains atomic.
- WAL retention for replication is governed by replication slots/positions:
  vacuum and WAL recycling must not discard records needed by a connected or
  lagging replica or an outstanding backup.

## 4. Initial synchronization

New peers receive a consistent database snapshot followed by incremental logs:

1. **Snapshot:** taken at a defined log position (WAL-consistent snapshot) so
   all files/records in the snapshot correspond exactly to that position. The
   sender records the snapshot position in a signed/authenticated manifest with
   per-object/per-chunk digests.
2. **Transfer:** snapshot chunks followed by streamed changes from the snapshot
   position. Supported over authenticated, encrypted channels (TLS/mTLS).
3. **Resume:** transfers support resume after interruption using chunk/offset
   acknowledgments and idempotent chunk application into temporary/staging
   areas; partial staging is never exposed as a live database.
4. **Integrity validation:** each chunk and the complete snapshot are verified
   against manifest digests before activation; the receiver validates storage
   files and applies required changes.
5. **Progress tracking and replication position:** sender/receiver expose
   progress; the receiver tracks its applied position durably (survives
   restart).
6. **Synchronized state:** a peer is not considered synchronized until it has
   verified the complete snapshot *and* applied all required changes up to the
   sender's declared catch-up position. Until then its status is explicitly
   "initializing/catching up".
7. **Encryption/keys:** for encrypted databases, the snapshot is transferred
   encrypted in transit; whether data is re-encrypted under the replica's own
   database key or keys are wrapped for the replica is part of key management
   (OQ-17, `security.md`). Keys are never sent in clear text.

## 5. Synchronization modes and durability semantics

| Mode | Commit behavior on primary | Possible loss on failover |
|---|---|---|
| **Asynchronous** | Commit succeeds after local WAL flush; stream is sent in background. | Recent committed transactions may be lost. |
| **Synchronous (remote flush)** | Commit waits until configured replicas confirm durable receipt (flush) up to the commit LSN. | Loss limited to configured acknowledgment semantics; unacknowledged commits are reported as failed/unknown. |
| **Synchronous with quorum / configurable acknowledgment** | Commit waits for a configured number of acknowledgments, specific node sets, or quorum among synchronous standbys. | Depends on configuration; quorum requirements tie into failover rules. |

**Local durability vs replication acknowledgment (normative distinction):**

- **Local transaction durability** means the commit record and changes are
  durably written to the primary's WAL/stable storage. It says nothing about
  copies elsewhere.
- **Replication acknowledgment** is a separate, configurable requirement that
  specified remote nodes have durably received/applied changes. Only then may
  the primary report the configured replication level as satisfied.
- Reporting commit success to a client means local durability requirements were
  met and, if configured, the required replication acknowledgments were met
  within the configured timeout. If a synchronous acknowledgment times out or
  is impossible (e.g., partition), the commit outcome is reported according to
  the configured policy (error/uncertain), never as silently successful at a
  level that was not reached.
- Disconnected nodes do **not** provide globally consistent transactions. Even
  synchronous replication does not create a distributed transaction or global
  serializability; replicas serve reads at their applied position and may lag.

## 6. Multi-primary mode and conflict handling

Multi-primary mode is explicitly enabled by an administrator. Authorized nodes
accept local writes according to their configured availability policy
(continue-local-writes vs stop-accepting-writes during loss of connectivity).

### 6.1 Divergence and metadata

Disconnected nodes may accumulate divergent changes. To detect and resolve
conflicts, the architecture tracks as required by the chosen policy:

- replication history and origin node/transaction identifiers;
- row versions and optional causal metadata (version vectors or equivalent
  per-row/per-table metadata) sufficient to detect concurrent updates;
- conflict records for concurrent changes, preserved until resolved, audited
  and observable;
- schema/version state for replicated objects.

Metadata must not silently change user-visible row semantics; hidden causal
metadata and/or user-visible version columns are design options evaluated in
M11 (OQ-14).

### 6.2 Conflict resolution strategies

All four strategies are required:

1. **Last-write-wins (LWW):** deterministic tie-break (timestamp + node id).
   Must be explicitly selected; never a universal default.
2. **Version-based conflict detection:** concurrent versions of the same row
   are detected using causal/version metadata; the conflict is rejected or
   flagged for resolution (rather than silently merged).
3. **Manual conflict resolution:** conflicting versions are preserved in a
   resolution queue; an authorized operator chooses/applies a resolution.
4. **Application-defined conflict resolution:** a registered resolver for the
   policy receives the conflicting versions and returns a resolution using a
   defined API; resolvers are sandboxed with the extension model (ADR-0022).

**Policy granularity:** configurable at database, table, or column level where
technically safe. Column-level policies must respect row-level invariants
(e.g., uniqueness/foreign-key columns need table-level coordination).
Resolution for one row cannot violate declared constraints silently; when a
resolution would violate a constraint, it is rejected or escalated per policy.

**Integrity-sensitive data:** financial and other integrity-sensitive records
must not have concurrent changes silently discarded. LWW is not permitted as
the effective policy for such tables unless explicitly configured by an
administrator with an informed override and documented rationale; the proposed
default is version-based detection plus manual/application resolution.

### 6.3 Consequences for constraints and isolation during partitions

These consequences must be documented per policy and tested in M11:

- **Uniqueness / primary keys:** two partitioned nodes can independently insert
  the same key. Resolution can require re-keying or conflict escalation; the
  engine must not claim global uniqueness during partitions unless a
  conflict-free key allocation scheme (e.g., node-partitioned IDs) is chosen.
- **Foreign keys:** referenced rows may not yet exist at the applying node
  (or may be concurrently deleted). Apply order and deferred verification rules
  are defined in M11; violations are conflicts, not silent drops.
- **Sequences/identity:** independent nodes drawing from the same sequence
  produce duplicate or divergent values. Options: node-specific ranges,
  non-replicated local sequences, or conflict handling; exact behavior is part
  of policy (OQ-14).
- **SERIALIZABLE / snapshots:** local isolation levels apply only to local
  transactions; they do not imply global serializability across nodes. Write
  skew across nodes is possible and is handled only by conflict policies.
- **CRDTs:** CRDT-based types/structures (e.g., counters, sets, text editing
  structures) may be evaluated for specific data structures where their
  semantics fit. They are not adopted as a universal row conflict model.

## 7. Peer discovery

Eventually combine:

1. **Static bootstrap endpoints:** configured IP addresses/ports (default
   mechanism; explicit and firewall-friendly).
2. **Automatic LAN discovery:** optional, opt-in discovery on local networks
   (e.g., mDNS-style broadcast/multicast), announced only on explicitly enabled
   interfaces and disabled by default in untrusted networks.
3. **Optional internet-based peer discovery:** evaluated with rendezvous/lookup
   service, NAT traversal (endpoint discovery/relay-style techniques), endpoint
   configuration, firewall guidance, and relay options for unreachable peers.
   Any rendezvous/relay is optional and operator-configured.

Security constraints:

- Database ports are **not** exposed publicly by default; cluster replication
  uses a dedicated, authenticated, encrypted endpoint/port separate from
  client database ports, bound to configured interfaces.
- Discovery is never performed by arbitrary internet scanning or probing of
  unknown hosts.
- Discovery candidates are untrusted until authenticated/enrolled; discovery
  does not grant membership. Cluster membership is authorized by credentials
  and policy.

## 8. Enrollment, identity, and key management

### 8.1 First-time cluster initialization

At cluster initialization KorekuDB generates (ADR-0018):

1. **Cluster identity** and cluster authority credentials (proposed: Ed25519
   authority key or threshold-protected equivalent; held outside database
   metadata).
2. **Initial administrator credential** via a protected out-of-band mechanism.
3. **Protected initial enrollment mechanism:** a signed, single-use,
   time-limited enrollment bundle/file containing cluster identity, authority
   public key/certificate, bootstrap endpoints, and enrollment token, protected
   for transfer.
4. **Distinct node identities** for each node (created at enrollment; proposed
   mTLS node certificate/key signed by the cluster authority).
5. **Separate database encryption keys** per database and wrapping keys
   (envelope encryption, `security.md`).

An administrator transfers the enrollment file securely to another machine
(out-of-band channel), verifies the cluster fingerprint through a trusted
channel, and runs enrollment on the new node.

### 8.2 Credential rules

- Temporary enrollment credentials are single-use, expiring, and distinct from
  permanent node credentials; they cannot act as node credentials after
  enrollment and are invalidated on use/expiry/revocation.
- Each node has its own permanent identity and revocable credentials (node
  certificate/key). Revocation and rotation are supported (certificate
  revocation/new enrollment mechanism); revoked nodes cannot vote, hold leases,
  replicate, or connect.
- Per-database encryption keys are separate; private keys are stored encrypted/
  protected (OS keystore/KMS) and never left unencrypted inside database
  metadata or logs.
- Passwords, enrollment secrets, private keys, and encryption keys are never
  logged (including error messages, telemetry, audit details).

### 8.3 Existing data on an incoming node

If the incoming node already contains local database files that conflict with
the joining cluster's data, KorekuDB **never overwrites anything
automatically**. Enrollment presents exactly three explicit choices:

1. **Stop the enrollment process** — no change to existing data.
2. **Create and verify a backup copy, then replace** — the existing data is
   copied to a verified backup (integrity validation of the copy), and only
   after verification and explicit confirmation is the selected data replaced.
3. **Explicitly erase and replace** — requires explicit user confirmation
   (with clear irreversibility warning) before erasure.

Destructive operations never delete data outside the explicitly selected
KorekuDB data directory. Initial enrollment never automatically merges
unrelated existing databases.

## 9. Automatic failover, quorum, witness, and fencing

### 9.1 Promotion rules

- **Manual promotion** is always supported for an authorized administrator
  (with audit).
- **Automatic failover** is based on a **quorum of voting members** or a
  **trusted witness** configuration. A node must never become an authorized
  primary solely because it cannot reach another node (or a peer) for a certain
  amount of time.

### 9.2 Proposed mechanisms (to be specified in M11, OQ-15)

- **Terms/epochs:** primary authority carries a monotonically increasing term.
  Election/quorum/witness grants leadership for a term; a primary may serve
  writes only while holding valid authority for the highest known term.
- **Leader election:** a consensus group (among voting members) or a trusted
  witness protocol elects primaries and manages membership. Implementing or
  adopting a consensus component requires its own dependency/design review
  (ADR-0024) and is specified before coding.
- **Fencing:** storage/write paths check the current term/epoch; WAL records
  and replication streams carry term/origin information. Stale primaries are
  rejected by replicas (they refuse streams from older terms) and are fenced
  from committing writes once a higher term is established. Where the
  infrastructure allows, lease/fencing tokens prevent a stale primary from
  writing even if it believes it is still primary.
- **Split-brain protection:** quorum/witness issuance prevents two primaries
  for the same term/scope. Nodes in a minority partition cannot promote
  themselves. A witness is a trusted arbiter, not a data replica, and never
  stores database contents.
- **Stale logs / data loss:** a promoted primary must have applied all changes
  guaranteed by the failed primary's commit acknowledgments (synchronous
  policy) or fail over under the documented data-loss window (asynchronous
  policy). A node with a stale/incomplete log does not silently win leadership
  against quorum rules.
- **Revoked/compromised nodes:** credential revocation removes voting, leasing,
  and replication rights; their streams/leases are rejected.
- **Availability policy in multi-primary:** each node's write acceptance during
  partitions is explicitly configured and reported; there is no single primary
  to fail over in that mode.

## 10. Monitoring and audit

- Replication status exposes per-policy/per-target: mode, current applied/
  flushed positions, lag, synchronization state, conflict queue length, last
  errors, and failover/term history. Never exposes secrets.
- Administrative actions (policy changes, enrollment, promotion, conflict
  resolution, revocation, key operations) are audited.
- Health checks and metrics integrate with M12 tooling.

## 11. Dependencies, acceptance criteria, and open questions

**Dependencies:** M2 (WAL records, positions, retention), M4 (transactions/
MVCC/vacuum horizons), M9 (PKI, TLS, node identities, key management), M10
(consistent snapshots, backup manifests, restore verification), M12 (admin
surface).

**Acceptance criteria for M11 (broad):** documented protocols for enrollment,
authentication, change stream/snapshot transfer, conflict metadata, and
election/fencing; primary/replica asynchronous and synchronous replication with
configurable acknowledgments; instance/database/schema scopes; resumable
snapshot initialization with integrity verification and explicit Synchronized
state; multi-primary with all four conflict strategies and policy granularity,
including documented/tests for uniqueness, FK, sequence, and isolation
consequences; discovery limited to configured/opted-in mechanisms; enrollment
with the three existing-data choices and credential revocation/rotation;
failover tests proving no timeout-only promotion, no split-brain, stale-primary
fencing, and documented data-loss windows; security tests for secret handling.

**Open questions:** OQ-14 (stream format, scope filtering, conflict metadata,
constraint semantics, CRDT evaluation), OQ-15 (election/quorum/witness/fencing
mechanics, clock assumptions), OQ-17 (key management across replicas).

**Implementation status:** NOT STARTED. M1 implements only the storage
foundation and adds no replication metadata or behaviour.
