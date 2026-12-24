# Simul8:Payments - Detailed Design Document

## 1. Scope & Context

Simul8:Payments owns the outside-world payment rails an environment needs to
send and settle outbound transfers (design of record
`../../design/sentin8-simul8-simulators-design.md` §2.3). It owns the rail
endpoints, the scheme message builders and validators, and the simulator
records, scenario store, run log and audit journal in schema `payments`.

It explicitly does NOT own:

| Concern | Owner |
|---|---|
| The outbound instruction lifecycle and ledger posting | bank8:payments / bank8:ledger |
| The payment integration base URL configuration | the environment (Sentin8:Sys config) |

### System Context

```mermaid
graph TD
    ENV["environment config (payments integration)"] -->|"base_url"| C["Simul8:Payments"]
    BANK["bank8:payments"] -->|"pacs.008 / SWIFT AGI"| C
    C --> DB[("PostgreSQL schema `payments`")]
```

## 2. Runtime Architecture

```mermaid
graph TD
    subgraph "simul8-payments"
        R["server::routes"] --> RA["rails"]
        RA --> SS["scheme_simulator"]
        RA --> H["handlers::record_simulated"]
        H --> RT["simul8::runtime"]
    end
    RT --> DB[("payments.* tables")]
```

### Request lifecycle - SEPA credit transfer

```mermaid
sequenceDiagram
    participant Bank as bank8:payments
    participant C as Simul8:Payments
    participant DB as payments schema
    Bank->>C: POST /v1/sepa/credit-transfer
    C->>C: build pacs.008, pacs.002, pacs.004
    C->>C: validate_ack(pacs.002)
    C->>DB: INSERT payments.runs
    DB-->>C: run id
    C-->>Bank: 200 { pacs002, pacs004, run_id }
```

## 3. Data Model

```mermaid
erDiagram
    SIMULATORS {
        uuid id PK
        uuid env_id
        text simulator
    }
    SCENARIOS {
        uuid id PK
        uuid env_id
        text simulator
        jsonb script
    }
    RUNS {
        uuid id PK
        uuid env_id
        text simulator
        jsonb request
        jsonb response
    }
    SIMULATORS ||--o{ RUNS : "records"
```

## 4. API Surface

| Endpoint | Rail | Auth |
|---|---|---|
| `POST /v1/sepa/credit-transfer` | SEPA Credit Transfer | M2M / caller token |
| `POST /v1/sepa/instant` | SEPA Instant / TIPS | M2M / caller token |
| `POST /v1/fedwire/transfer` | FedWire | M2M / caller token |
| `POST /v1/swift/agi` | SWIFT AGI receive indication | M2M / caller token |
| `GET /v1/health` | - | public |

## 5. Cross-Cutting Concerns

- **Tenant isolation**: RLS `ENABLE` + `FORCE` on every table.
- **Run recording**: every simulated interaction writes one `payments.runs` row.
- **Determinism**: pure builders; no clock, no randomness.

## 6. Failure Modes & Recovery

- A malformed acknowledgement is refused 422 with the validator's message.
- A missing `relay_state` is preserved as the empty string.

## 7. Concurrency & Performance Model

The rail functions are pure and lock-free.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

1. Every rail answer is deterministic.
2. The acknowledgement passes the validator.
3. The SWIFT AGI idempotency key is stable across re-deliveries.
4. No table has RLS without `FORCE`.

## 9. Testing Strategy

The unit tests cover the SEPA recall deadlines, the TIPS timeout
classification, the SWIFT AGI logic mapping and the scheme validator
(10 tests).

## 10. Open Questions

- Which full SWIFT FIN message set an environment needs next.
