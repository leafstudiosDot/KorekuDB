# Architectural Decision Records (ADRs)

This directory is the canonical register of significant KorekuDB architecture
decisions.

- The full register lives in
  [`architecture-decision-records.md`](architecture-decision-records.md).
- Decisions are numbered sequentially (`ADR-0001`, `ADR-0002`, ...) and are
  never renumbered. A superseded decision keeps its identifier and links to its
  replacement.

## Why ADRs exist

KorekuDB is a long-lived database engine. Storage formats, protocol behaviour,
and security properties become compatibility contracts. Recording the context
and alternatives behind each decision prevents accidental re-litigation and
makes it possible to tell a confirmed product requirement apart from an
engineering choice that can still change.

## Decision origins

Every ADR states where the decision came from:

| Origin | Meaning |
|---|---|
| **Confirmed requirement** | Stated in the project brief or explicitly confirmed by the project owner. Changing it requires explicit user approval. |
| **Engineering recommendation** | Chosen by the development team to satisfy requirements. May be revisited with a new or superseding ADR. |
| **Proposed** | Recommended direction that has not been confirmed or implemented yet. |
| **Unresolved** | Recorded as an open question (`OQ-nn`) until a decision is made. |

An assumption is never presented as a confirmed requirement. When an ADR mixes
confirmed requirements and engineering choices, both are labelled separately.

## Status values

| Status | Meaning |
|---|---|
| `Accepted` | Decision is in force. |
| `Proposed` | Recommended, pending confirmation or a later milestone. |
| `Deferred` | Deliberately postponed; dependencies are named. |
| `Superseded` | Replaced by a later ADR (linked). |
| `Rejected` | Considered and not adopted. |

## Adding or changing a decision

1. Add a new entry at the end of the register using the template below; do not
   rewrite history in place.
2. If a decision changes, add a new ADR and mark the old one `Superseded` with a
   link.
3. Update the index table and any documents that reference the decision.
4. Link the affected milestone in `docs/development-roadmap.md`.
5. Never promote an open question to a confirmed requirement without explicit
   user confirmation.

## Template

```markdown
### ADR-NNNN — Title

- **Origin:** Confirmed requirement | Engineering recommendation | Proposed
- **Status:** Accepted | Proposed | Deferred | Superseded by ADR-NNNN
- **Implementation milestone:** Mx
- **Related requirements:** PRD-nn, ... / OQ-nn

**Context:** Why a decision is needed.

**Decision:** What is decided (confirmed part and engineering part separately
where relevant).

**Alternatives considered:** Viable options and why they were not chosen.

**Consequences:** Positive, negative, follow-up work, compatibility impact.
```

## Open questions

Unresolved design questions are listed once, in section 4 of the register, with
identifiers `OQ-nn`. Other documents reference those identifiers instead of
restating the question, so there is a single place to update when a question is
resolved.
