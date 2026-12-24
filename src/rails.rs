// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Payments
// SPDX-License-Identifier: Apache-2.0

//! The bank rail simulator endpoints (PAY-1, PAY-2,
//! `../../design/sentin8-simul8-simulators-design.md` §2.3).
//!
//! Each endpoint plays one outside rail the bank sends an outbound transfer to,
//! using the deterministic rules extracted from `bank8:payments`:
//!
//! - `POST /v1/sepa/credit-transfer` - a SEPA Credit Transfer (`pacs.008`),
//!   answered with a `pacs.002` acknowledgement and, when refused, a `pacs.004`
//!   return.
//! - `POST /v1/sepa/instant` - a SEPA Instant / TIPS transfer, with the TIPS
//!   timeout classification.
//! - `POST /v1/fedwire/transfer` - a FedWire transfer.
//! - `POST /v1/swift/agi` - a SWIFT AGI inbound indication mapped to an
//!   instruction input.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::handlers::{record_simulated, AppState};
use crate::scheme_simulator::{
    pacs002_ack, pacs004_return, pacs008_message, validate_ack, SchemeAnswer, SchemeChannel,
};

/// The SEPA recall reason types and their deadlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SepaRecallType {
    /// Duplicate payment.
    Dupl,
    /// Technical error.
    Tech,
    /// Fraudulent transaction.
    Frad,
}

impl SepaRecallType {
    /// Parse a recall type from its word.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "DUPL" => Some(Self::Dupl),
            "TECH" => Some(Self::Tech),
            "FRAD" => Some(Self::Frad),
            _ => None,
        }
    }

    /// The published reason code.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dupl => "DUPL",
            Self::Tech => "TECH",
            Self::Frad => "FRAD",
        }
    }

    /// The recall deadline in days (DUPL/TECH 10 business days, FRAD ~13 months).
    #[must_use]
    pub fn deadline_days(&self) -> i64 {
        match self {
            Self::Dupl | Self::Tech => 10,
            Self::Frad => 365 * 13 / 12 * 30,
        }
    }
}

/// The TIPS timeout classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipsTimeoutStatus {
    /// Within the target SLA.
    WithinTarget,
    /// Past the target but before the hard deadline.
    WithinHardDeadline,
    /// Past the hard deadline.
    Expired,
}

impl TipsTimeoutStatus {
    /// The status word.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WithinTarget => "within_target",
            Self::WithinHardDeadline => "within_hard_deadline",
            Self::Expired => "expired",
        }
    }
}

/// Classify an elapsed time against the TIPS target (5s) and hard deadline (7s).
#[must_use]
pub fn tips_timeout_status(elapsed_seconds: i64) -> TipsTimeoutStatus {
    if elapsed_seconds <= 5 {
        TipsTimeoutStatus::WithinTarget
    } else if elapsed_seconds <= 7 {
        TipsTimeoutStatus::WithinHardDeadline
    } else {
        TipsTimeoutStatus::Expired
    }
}

/// The SWIFT AGI message-type to logic mapping.
#[must_use]
pub fn swift_logic_for(message_type: &str) -> Option<&'static str> {
    match message_type {
        "pacs.008" => Some("credit_transfer_logic"),
        "pacs.004" => Some("payment_return_logic"),
        "pain.001" => Some("pain001_initiation_logic"),
        "camt.054" => Some("camt054_logic"),
        _ => None,
    }
}

/// Read a string field from a JSON body with a fallback.
fn field(req: &Value, key: &str, fallback: &str) -> String {
    req.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(fallback)
        .to_string()
}

/// Parse the scheme answer word from the body, defaulting to accepted.
fn answer_from(req: &Value) -> SchemeAnswer {
    let word = field(req, "answer", "accepted");
    SchemeAnswer::parse(&word).unwrap_or(SchemeAnswer::Accepted)
}

/// `POST /v1/sepa/credit-transfer` - play one SEPA credit transfer (PAY-1).
///
/// # Errors
/// Returns 422 when the acknowledgement fails the validator.
#[utoipa::path(post, path = "/v1/sepa/credit-transfer", tag = "rails",
    request_body = serde_json::Value,
    responses((status = 200, description = "SEPA credit transfer acknowledged"),
              (status = 422, description = "Invalid acknowledgement")))]
pub async fn sepa_credit_transfer(
    State(state): State<AppState>,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "sepa-credit-transfer").await
        {
            return Err((status, msg));
        }
    }

    transfer(State(state), Json(req), SchemeChannel::Domestic, "sepa-credit-transfer").await
}

/// `POST /v1/sepa/instant` - play one SEPA Instant / TIPS transfer (PAY-2).
///
/// # Errors
/// Returns 422 when the acknowledgement fails the validator.
#[utoipa::path(post, path = "/v1/sepa/instant", tag = "rails",
    request_body = serde_json::Value,
    responses((status = 200, description = "SEPA instant transfer acknowledged"),
              (status = 422, description = "Invalid acknowledgement")))]
pub async fn sepa_instant(
    State(state): State<AppState>,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "sepa-instant").await
        {
            return Err((status, msg));
        }
    }

    transfer(State(state), Json(req), SchemeChannel::RealTime, "sepa-instant").await
}

/// `POST /v1/fedwire/transfer` - play one FedWire transfer (PAY-1).
///
/// # Errors
/// Returns 422 when the acknowledgement fails the validator.
#[utoipa::path(post, path = "/v1/fedwire/transfer", tag = "rails",
    request_body = serde_json::Value,
    responses((status = 200, description = "FedWire transfer acknowledged"),
              (status = 422, description = "Invalid acknowledgement")))]
pub async fn fedwire_transfer(
    State(state): State<AppState>,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "fedwire").await
        {
            return Err((status, msg));
        }
    }

    transfer(State(state), Json(req), SchemeChannel::CrossBorder, "fedwire").await
}

/// The shared transfer body: build the `pacs.008`, the `pacs.002` and the
/// `pacs.004`, validate the ack, and record the run.
async fn transfer(
    State(state): State<AppState>,
    Json(req): Json<Value>,
    channel: SchemeChannel,
    simulator: &str,
) -> Result<Json<Value>, (StatusCode, String)> {
    let msg_id = field(&req, "msg_id", &format!("MSG-{}", Uuid::nil()));
    let uetr = field(&req, "end_to_end_id", "E2E-1");
    let debtor_account = field(&req, "debtor_account", "ACCT-DEBTOR");
    let creditor_account = field(&req, "creditor_account", "ACCT-CREDITOR");
    let amount = field(&req, "amount", "10.00");
    let currency = field(&req, "currency", "CAD");
    let reason = field(&req, "reason", "AC04");
    let answer = answer_from(&req);

    let pacs008 = pacs008_message(
        channel,
        &msg_id,
        &uetr,
        &debtor_account,
        &creditor_account,
        &amount,
        &currency,
    );
    let pacs002 = pacs002_ack(channel, answer, &msg_id, &uetr, &amount, &currency);
    let pacs004 = pacs004_return(&msg_id, &uetr, &amount, &currency, &reason);
    validate_ack(&pacs002).map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e))?;

    let mut response = json!({
        "simulator": simulator,
        "channel": channel.as_str(),
        "answer": answer.status_code(),
        "pacs008": pacs008,
        "pacs002": pacs002,
        "pacs004": pacs004,
        "simulated": true,
    });
    if channel == SchemeChannel::RealTime {
        let elapsed = req.get("elapsed_seconds").and_then(|v| v.as_i64()).unwrap_or(0);
        response["tips_timeout"] = json!(tips_timeout_status(elapsed).as_str());
    }

    let run_id = record_simulated(&state, simulator, req, response.clone(), "acknowledged").await;
    response["run_id"] = json!(run_id);
    Ok(Json(response))
}

/// `POST /v1/swift/agi` - map a SWIFT AGI receive indication to an instruction
/// input (PAY-2).
#[utoipa::path(post, path = "/v1/swift/agi", tag = "rails",
    request_body = serde_json::Value,
    responses((status = 200, description = "Receive indication mapped")))]
pub async fn swift_agi(
    State(state): State<AppState>,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "swift-agi").await
        {
            return Err((status, msg));
        }
    }
    let message_type = field(&req, "message_type", "pacs.008");
    let message_id = field(&req, "message_id", "MSG-1");
    let direction = field(&req, "direction", "inbound");
    let logic = swift_logic_for(&message_type);

    // The idempotency key is a deterministic UUIDv5 over the message id, so a
    // re-delivered indication collapses to the same instruction.
    let idempotency_key = Uuid::new_v5(
        &Uuid::NAMESPACE_URL,
        format!("swift-agi|{message_id}").as_bytes(),
    );

    let response = json!({
        "simulator": "swift-agi",
        "message_id": message_id,
        "message_type": message_type,
        "direction": direction,
        "idempotency_key": idempotency_key,
        "logic": logic,
        "simulated": true,
    });
    let run_id = record_simulated(&state, "swift-agi", req, response.clone(), "mapped").await;
    let mut out = response;
    out["run_id"] = json!(run_id);
    Ok(Json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recall_deadlines_follow_the_published_rules() {
        assert_eq!(SepaRecallType::Dupl.deadline_days(), 10);
        assert_eq!(SepaRecallType::Tech.deadline_days(), 10);
        assert!(SepaRecallType::Frad.deadline_days() > 300);
        assert_eq!(SepaRecallType::parse("frad"), Some(SepaRecallType::Frad));
        assert_eq!(SepaRecallType::parse("nope"), None);
    }

    #[test]
    fn tips_timeout_classifies_against_target_and_hard_deadline() {
        assert_eq!(tips_timeout_status(1), TipsTimeoutStatus::WithinTarget);
        assert_eq!(tips_timeout_status(5), TipsTimeoutStatus::WithinTarget);
        assert_eq!(tips_timeout_status(6), TipsTimeoutStatus::WithinHardDeadline);
        assert_eq!(tips_timeout_status(7), TipsTimeoutStatus::WithinHardDeadline);
        assert_eq!(tips_timeout_status(8), TipsTimeoutStatus::Expired);
    }

    #[test]
    fn swift_agi_maps_known_message_types_to_logic() {
        assert_eq!(swift_logic_for("pacs.008"), Some("credit_transfer_logic"));
        assert_eq!(swift_logic_for("pacs.004"), Some("payment_return_logic"));
        assert_eq!(swift_logic_for("pain.001"), Some("pain001_initiation_logic"));
        assert_eq!(swift_logic_for("camt.054"), Some("camt054_logic"));
        assert_eq!(swift_logic_for("unknown"), None);
    }
}
