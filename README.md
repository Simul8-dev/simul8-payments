# Simul8:Payments

**Website: [simul8.sentin8.dev](https://simul8.sentin8.dev/)** - the product
pages, the per-service design of record, and the security model.

The outbound payment scheme and bank rail outside world (PAY-1, PAY-2).

## 1. Summary

Simul8:Payments serves the outside-world payment rails an environment needs to
send and settle outbound transfers without a live scheme:

- the **receiving scheme acknowledgement** (`pacs.002`) and the **payment
  return** (`pacs.004`) over the ISO 20022 messages the bank already
  implements;
- the **bank rails**: SEPA Credit Transfer, SEPA Instant / TIPS (with the TIPS
  timeout classification), FedWire and the **SWIFT AGI** receive indication
  mapping.

## 2. Motivation

`bank8:payments` sends outbound transfers to a receiving scheme and to the
bank rails. None of those rails exists in a sandbox, and the rules that stood
in for them (the SEPA recall deadlines, the TIPS timeout SLA, the SWIFT AGI
message-to-logic mapping) lived inside the payments service. Simul8:Payments is
that outside world as its own service, reached through the environment's
payment integration base URL exactly like a real scheme.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    PAY["bank8:payments outbound transfer"] -->|"pacs.008"| S["/v1/sepa/credit-transfer"]
    PAY -->|"pacs.008"| I["/v1/sepa/instant"]
    PAY -->|"pacs.008"| F["/v1/fedwire/transfer"]
    PAY -->|"SWIFT AGI indication"| A["/v1/swift/agi"]
    S --> RUN[("payments.runs")]
    I --> RUN
    F --> RUN
    A --> RUN
    OP["operator console / Dash"] --> MGMT["shared management surface"]
```

## 4. Key Traits and Data Structures

- **`SchemeChannel`**: domestic, cross-border, real-time. Each carries the
  payment system its read names (B8, SWIFT, TIPS).
- **`SchemeAnswer`**: ACSC, ACSP, PDNG, RJCT, with the rejection reason code.
- **`SepaRecallType`**: DUPL, TECH, FRAD, with the published deadlines
  (10 business days for DUPL/TECH, ~13 months for FRAD).
- **`TipsTimeoutStatus`**: the TIPS SLA classification (5s target, 7s hard
  deadline).
- **SWIFT AGI mapping**: `pacs.008`, `pacs.004`, `pain.001`, `camt.054` to
  their logic ids.

## 5. Rationale, Trade-offs, and Alternatives

- **Why one service for the rails**: SEPA, FedWire and TIPS all answer the
  same `pacs.008` with the same `pacs.002`/`pacs.004` shapes; the channel
  field distinguishes them.
- **Why the SWIFT AGI mapping lives here**: an inbound indication is an
  outside-world event, so mapping it to the bank's instruction input belongs
  with the outside world.

## 6. Internal Implementation & Invariants

- Every rule is pure and deterministic: the same request yields the same
  answer.
- The acknowledgement is validated with the same validator the bank's own
  scheme reader uses.
- The SWIFT AGI idempotency key is a deterministic UUIDv5 over the message id,
  so a re-delivered indication collapses to the same instruction.
- Every interaction is recorded in the run log and audit journal.

## 7. Unresolved Questions / Future Designs

- The full SWIFT FIN message set (MT103, MT202) is not covered; the AGI
  mapping carries the ISO 20022 message types the bank implements.
