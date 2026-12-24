// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Payments
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI spec assembly for Simul8:Payments.

use utoipa::OpenApi;

/// The OpenAPI document for this service.
#[derive(OpenApi)]
#[openapi(
    info(title = "Simul8:Payments", version = "1.0.0"),
    paths(crate::handlers::health, crate::rails::sepa_credit_transfer,
        crate::rails::sepa_instant, crate::rails::fedwire_transfer, crate::rails::swift_agi)
)]
pub struct PaymentsOpenApi;

/// Dump the OpenAPI document as JSON (for the registration printer).
#[must_use]
pub fn dump() -> serde_json::Value {
    serde_json::to_value(PaymentsOpenApi::openapi()).unwrap_or(serde_json::Value::Null)
}
