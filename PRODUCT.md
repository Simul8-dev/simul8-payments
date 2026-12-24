# Simul8:Payments - the outbound payment scheme and bank rail outside world

The outside-world payment rails an environment needs to send and settle
outbound transfers without a live scheme.

## What it stands in for

- **The receiving scheme acknowledgement** (`pacs.002`) and the **payment
  return** (`pacs.004`) over the ISO 20022 messages the bank already implements
- **The bank rails** - SEPA Credit Transfer, SEPA Instant / TIPS (with the TIPS
  timeout classification: 5s target, 7s hard deadline), FedWire, and the
  **SWIFT AGI** receive indication mapping
- The published recall deadlines (DUPL/TECH at 10 business days, FRAD at about
  13 months) carried as named types

## How an environment adopts it

An environment's payment integration base URL points at the simulator. The
bank's outbound transfer path is unchanged.

## What it guarantees

The rails answer with the scheme's own statuses - ACSC, ACSP, PDNG, RJCT with
the rejection reason code - and the same request always produces the same
answer, so a settlement test is reproducible rather than flaky.

## Full documentation

- [Architecture (DDD)](design)
- [Business rules (BRD)](business)
- [Security](security)
- [Overview (repo README)](/docs/reference/payments/)
