# Simul8:Payments - Business Requirements & Functionality

> Audience: product owners, business analysts, and anyone evaluating what
> Simul8:Payments **does for the business**. For architecture read `README.md`;
> for wire-level detail read `DESIGN.md`.

## 1. Business Purpose

- Send outbound transfers to a simulated receiving scheme without a live rail.
- Exercise the SEPA, TIPS, FedWire and SWIFT AGI paths deterministically.
- Script a rejection or return for a test environment.

## 2. Business Scope (What the Service Provides)

| Capability | What it does |
|---|---|
| SEPA credit transfer | Answers a `pacs.008` with `pacs.002`/`pacs.004` |
| SEPA instant / TIPS | Answers a real-time transfer with the TIPS SLA |
| FedWire | Answers a FedWire transfer |
| SWIFT AGI | Maps an inbound indication to an instruction input |

### What the service does NOT own

| Concern | Owner |
|---|---|
| Outbound instruction lifecycle and posting | bank8:payments / bank8:ledger |
| The integration base URL configuration | the environment |

## 3. Business Capabilities

| Area | Business rule |
|---|---|
| Acknowledgement fidelity | The answer follows the scheme's own status codes |
| Recall deadlines | DUPL/TECH 10 business days, FRAD ~13 months |
| TIPS SLA | 5s target, 7s hard deadline |
| SWIFT AGI mapping | Known message types map to their logic id |

## 4. Business Events (Outbound)

| Event | When it fires |
|---|---|
| `simul8:payments:transfer:acknowledged` | A transfer is acknowledged |
| `simul8:payments:instruction:mapped` | A SWIFT AGI indication is mapped |

## 5. Business Rules & Invariants

1. The answer follows the scheme's status codes.
2. The acknowledgement passes the validator.
3. A re-delivered indication collapses to the same instruction.
4. Every interaction is recorded.

## 6. Target-User Roles & Use Cases

| Persona | Use case |
|---|---|
| Payments developer | Prove the outbound transfer path end to end |
| QA engineer | Reproduce a rejected or returned transfer |
| Operator | Script a rejection for a test environment |

## 7. KPIs / Success Criteria

- An outbound transfer is acknowledged with no live rail.
- A scripted rejection is reproducible.

## 8. Dependencies & Reliance on Other Services

| Reliance | Service |
|---|---|
| Store, RLS, outbox | PostgreSQL schema `payments` |
| Management surface | simul8::runtime |

## 9. Acceptance Criteria

1. Each rail endpoint answers over the ISO 20022 messages.
2. The TIPS timeout classification follows the SLA.
3. The SWIFT AGI mapping covers the four message types.

## 10. Open Business Questions

- Which SWIFT FIN message set the bank needs beyond ISO 20022.
