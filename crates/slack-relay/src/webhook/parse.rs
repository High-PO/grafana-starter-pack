use serde_json::Value;

use super::fields;
use super::payload::Payload;
use super::validate::{Notification, Rules, validate};
use crate::config::UnknownFields;
use crate::error::RequestError;

fn only_known_keys(value: &Value, known: &[&str]) -> Result<(), RequestError> {
    let object = value
        .as_object()
        .ok_or(RequestError::BadRequest("payload_not_an_object"))?;
    if object.keys().all(|k| known.contains(&k.as_str())) {
        Ok(())
    } else {
        Err(RequestError::BadRequest("payload_unknown_field"))
    }
}

fn check_fields(value: &Value) -> Result<(), RequestError> {
    only_known_keys(value, fields::TOP_LEVEL)?;
    let alerts = value
        .get("alerts")
        .and_then(Value::as_array)
        .ok_or(RequestError::BadRequest("payload_alerts_missing"))?;
    alerts
        .iter()
        .try_for_each(|alert| only_known_keys(alert, fields::ALERT))
}

/// JSON (depth-limited by `serde_json`) → known fields → typed → validated.
pub(crate) fn parse(
    body: &[u8],
    unknown: UnknownFields,
    rules: &Rules<'_>,
) -> Result<Notification, RequestError> {
    let value: Value =
        serde_json::from_slice(body).map_err(|_| RequestError::BadRequest("payload_not_json"))?;
    if unknown == UnknownFields::Reject {
        check_fields(&value)?;
    }
    let payload: Payload =
        serde_json::from_value(value).map_err(|_| RequestError::BadRequest("payload_wrong_shape"))?;
    validate(&payload, rules)
}
