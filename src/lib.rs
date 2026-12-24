// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Payments
// SPDX-License-Identifier: Apache-2.0

//! # Simul8:Payments - the outbound payment scheme and bank rail outside world
//!
//! Owns the outside-world payment rails an environment needs to send and
//! settle outbound transfers without a live scheme (design of record §2.3):
//!
//! - **PAY-1**: the receiving scheme acknowledgement (`pacs.002`) and return
//!   (`pacs.004`) over the ISO 20022 messages the bank already implements.
//! - **PAY-2**: the bank rails - SEPA Credit Transfer, SEPA Instant / TIPS,
//!   FedWire and the SWIFT AGI receive indication mapping.
//!
//! Design reference: `simul8/DESIGN.md` and
//! `../../design/sentin8-simul8-simulators-design.md` §2.3.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

/// HTTP handlers: state, run recorder and health.
pub mod handlers;
/// OpenAPI spec assembly.
pub mod openapi;
/// The bank rail simulators (PAY-1, PAY-2).
pub mod rails;
/// Service self-registration declarations.
pub mod registration;
/// The receiving scheme simulator (PAY-1).
pub mod scheme_simulator;
/// Axum state construction and the router.
pub mod server;
