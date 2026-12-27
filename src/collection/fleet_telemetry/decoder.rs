// SPDX-License-Identifier: AGPL-3.0-only

//! Reads receiver envelopes (`receiver-v1`) and the signals in them. It owns no
//! socket, login or store.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use super::replay::ReplayError;
use super::{
    EARLIEST_TIMESTAMP_MS, MAX_FIELDS, MAX_FIELD_NAME_BYTES, MAX_TEXT_BYTES, valid_connection_id,
};

pub(super) const MAX_ENVELOPE_BYTES: usize = 256 * 1024;
const FUTURE_SKEW_MS: i64 = 5 * 60 * 1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireEnvelope {
    version: u32,
    vin: String,
    txid: String,
    tx_type: String,
    received_at_ms: i64,
    timestamp_ms: i64,
    payload: Map<String, Value>,
    /// May be absent, but not null.
    #[serde(default, deserialize_with = "stated")]
    device_client_version: Option<String>,
    #[serde(default, deserialize_with = "stated")]
    firmware_version: Option<String>,
}

fn stated<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

/// The profile's pattern for a name of at most `longest` characters.
fn printable(text: &str, longest: usize) -> bool {
    (1..=longest).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(super) struct Envelope {
    pub(super) vin: String,
    pub(super) txid: String,
    pub(super) timestamp_ms: i64,
    pub(super) received_at_ms: i64,
    pub(super) record: Record,
}

/// What one envelope states. The order is the order of application when two
/// envelopes share a time: a connection status speaks after the signals.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Record {
    /// Signal name and decoded value, `None` where the car states none.
    Signals(Vec<(String, Option<Signal>)>),
    Connection { online: bool, id: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Signal {
    /// A number, as its text, so that records stay ordered and comparable.
    Number(String),
    Text(String),
    Flag(bool),
    Place { latitude: String, longitude: String },
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Number,
    Text,
    Flag,
}

/// Signals that are copied to one field of one group as they are. The names and
/// units are those of Tesla's published list.
pub(super) const PLAIN: &[(&str, &str, &str, Kind)] = &[
    ("VehicleSpeed", "drive_state", "speed", Kind::Number),
    ("GpsHeading", "drive_state", "heading", Kind::Number),
    ("BatteryLevel", "charge_state", "battery_level", Kind::Number),
    // `Soc` is the usable level, not `BatteryLevel`.
    ("Soc", "charge_state", "usable_battery_level", Kind::Number),
    ("RatedRange", "charge_state", "battery_range", Kind::Number),
    ("IdealBatteryRange", "charge_state", "ideal_battery_range", Kind::Number),
    ("EstBatteryRange", "charge_state", "est_battery_range", Kind::Number),
    ("DCChargingEnergyIn", "charge_state", "charge_energy_added", Kind::Number),
    ("ChargeAmps", "charge_state", "charger_actual_current", Kind::Number),
    ("ChargerVoltage", "charge_state", "charger_voltage", Kind::Number),
    ("ChargerPhases", "charge_state", "charger_phases", Kind::Number),
    ("FastChargerPresent", "charge_state", "fast_charger_present", Kind::Flag),
    ("FastChargerType", "charge_state", "fast_charger_type", Kind::Text),
    ("ChargingCableType", "charge_state", "conn_charge_cable", Kind::Text),
    ("BatteryHeaterOn", "charge_state", "battery_heater_on", Kind::Flag),
    ("NotEnoughPowerToHeat", "charge_state", "not_enough_power_to_heat", Kind::Flag),
    ("InsideTemp", "climate_state", "inside_temp", Kind::Number),
    ("OutsideTemp", "climate_state", "outside_temp", Kind::Number),
    ("HvacFanStatus", "climate_state", "fan_status", Kind::Number),
    ("HvacLeftTemperatureRequest", "climate_state", "driver_temp_setting", Kind::Number),
    ("HvacRightTemperatureRequest", "climate_state", "passenger_temp_setting", Kind::Number),
    ("RearDefrostEnabled", "climate_state", "is_rear_defroster_on", Kind::Flag),
    ("Odometer", "vehicle_state", "odometer", Kind::Number),
    ("ServiceMode", "vehicle_state", "service_mode", Kind::Flag),
    ("TpmsPressureFl", "vehicle_state", "tpms_pressure_fl", Kind::Number),
    ("TpmsPressureFr", "vehicle_state", "tpms_pressure_fr", Kind::Number),
    ("TpmsPressureRl", "vehicle_state", "tpms_pressure_rl", Kind::Number),
    ("TpmsPressureRr", "vehicle_state", "tpms_pressure_rr", Kind::Number),
];

/// Signals with a rule of their own in the accumulator.
const SPECIAL: &[(&str, Kind)] = &[
    ("Gear", Kind::Text),
    ("DetailedChargeState", Kind::Text),
    ("HvacPower", Kind::Text),
    ("PackVoltage", Kind::Number),
    ("PackCurrent", Kind::Number),
    ("ACChargingPower", Kind::Number),
    ("DCChargingPower", Kind::Number),
];

/// What [`parse_seen`] reads before anything is discarded.
pub(super) enum Seen<'a> {
    /// The header of a valid envelope, of any kind.
    Header { vin: &'a str, timestamp_ms: i64 },
    /// One signal of a data record. `field` is `None` for a name the Hub does
    /// not use.
    Entry { field: Option<&'static str>, usable: bool },
}

/// Parse and validate one envelope. `None` is an alert or error record, which
/// states nothing about drives or charges.
pub(super) fn parse(input: &[u8]) -> Result<Option<Envelope>, ReplayError> {
    parse_seen(input, &mut |_| {})
}

/// [`parse`], reporting what it reads. A later check can still refuse an
/// envelope, so what was reported counts only if this succeeds.
pub(super) fn parse_seen(
    input: &[u8],
    seen: &mut dyn FnMut(Seen<'_>),
) -> Result<Option<Envelope>, ReplayError> {
    if input.len() > MAX_ENVELOPE_BYTES {
        return Err(ReplayError::Envelope);
    }
    let wire: WireEnvelope =
        serde_json::from_slice(input).map_err(|_| ReplayError::Envelope)?;
    let vin_is_valid = wire.vin.len() == 17
        && wire.vin.bytes().all(|byte| {
            byte.is_ascii_digit()
                || (byte.is_ascii_uppercase() && !matches!(byte, b'I' | b'O' | b'Q'))
        });
    if wire.version != 1
        || !vin_is_valid
        || !printable(&wire.txid, 128)
        || !printable(&wire.tx_type, 64)
        || [&wire.device_client_version, &wire.firmware_version]
            .into_iter()
            .flatten()
            .any(|version| !printable(version, 64))
        || wire.received_at_ms < EARLIEST_TIMESTAMP_MS
        || wire.timestamp_ms < EARLIEST_TIMESTAMP_MS
        || wire.timestamp_ms > wire.received_at_ms.saturating_add(FUTURE_SKEW_MS)
    {
        return Err(ReplayError::Envelope);
    }
    seen(Seen::Header { vin: &wire.vin, timestamp_ms: wire.timestamp_ms });
    let tx_type: String = wire
        .tx_type
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| char::from(byte.to_ascii_lowercase()))
        .collect();
    let record = match tx_type.as_str() {
        "v" | "data" | "vehicledata" => match signals(&wire, seen)? {
            Some(record) => record,
            None => return Ok(None),
        },
        "connectivity" => connection(&wire.payload)?,
        "alerts" | "errors" => return Ok(None),
        _ => return Err(ReplayError::Envelope),
    };
    Ok(Some(Envelope {
        vin: wire.vin,
        txid: wire.txid,
        timestamp_ms: wire.timestamp_ms,
        received_at_ms: wire.received_at_ms,
        record,
    }))
}

fn connection(payload: &Map<String, Value>) -> Result<Record, ReplayError> {
    let status = payload
        .get("status")
        .or_else(|| payload.get("Status"))
        .and_then(Value::as_str)
        .ok_or(ReplayError::Envelope)?;
    match status.to_ascii_lowercase().as_str() {
        "connected" | "online" => Ok(Record::Connection { online: true, id: connection_id(payload) }),
        "disconnected" | "offline" => {
            Ok(Record::Connection { online: false, id: connection_id(payload) })
        }
        _ => Err(ReplayError::Envelope),
    }
}

/// `None` is a status message without a usable connection ID.
fn connection_id(payload: &Map<String, Value>) -> Option<String> {
    ["ConnectionId", "connectionId", "connection_id"]
        .iter()
        .find_map(|key| payload.get(*key).and_then(Value::as_str))
        .filter(|id| valid_connection_id(id))
        .map(str::to_owned)
}

/// The known signals of one vehicle record. `data` is a map by signal name or
/// a list of `key` and `value` pairs. `None` is a record without data.
fn signals(
    wire: &WireEnvelope,
    seen: &mut dyn FnMut(Seen<'_>),
) -> Result<Option<Record>, ReplayError> {
    if wire.payload.get("vin").is_some_and(|vin| vin.as_str() != Some(&wire.vin)) {
        return Err(ReplayError::Vehicle);
    }
    let fields: Vec<(&str, &Value)> = match wire.payload.get("data") {
        Some(Value::Object(map)) => map.iter().map(|(name, value)| (name.as_str(), value)).collect(),
        Some(Value::Array(list)) => list
            .iter()
            .map(|datum| {
                let name = datum.get("key").and_then(Value::as_str);
                name.zip(datum.get("value")).ok_or(ReplayError::Envelope)
            })
            .collect::<Result<_, _>>()?,
        None | Some(Value::Null) => return Ok(None),
        _ => return Err(ReplayError::Envelope),
    };
    if fields.len() > MAX_FIELDS {
        return Err(ReplayError::Envelope);
    }
    let mut names = BTreeSet::new();
    let mut signals = Vec::new();
    for (name, value) in fields {
        if name.len() > MAX_FIELD_NAME_BYTES || !names.insert(name) {
            return Err(ReplayError::Envelope);
        }
        if name == "Location" {
            let signal = place(value);
            seen(Seen::Entry { field: Some("Location"), usable: signal.is_some() });
            signals.push((name.to_owned(), signal));
            continue;
        }
        let known = PLAIN
            .iter()
            .find(|(known, ..)| *known == name)
            .map(|(known, .., kind)| (*known, *kind))
            .or_else(|| SPECIAL.iter().find(|(known, _)| *known == name).copied());
        // A signal the Hub does not use is left alone, whatever its shape.
        if let Some((field, kind)) = known {
            let signal = scalar(value, kind).filter(|signal| possible(name, signal));
            seen(Seen::Entry { field: Some(field), usable: signal.is_some() });
            signals.push((name.to_owned(), signal));
        } else {
            seen(Seen::Entry { field: None, usable: false });
        }
    }
    signals.sort();
    Ok(Some(Record::Signals(signals)))
}

/// The value inside a `{"…Value": …}` wrapper, or the value itself. `None` is
/// no value: the car states none, or the wrapper cannot be read.
fn unwrapped(value: &Value) -> Option<&Value> {
    let Value::Object(fields) = value else {
        return Some(value).filter(|value| !value.is_null());
    };
    match fields.iter().next() {
        Some((key, inner))
            if fields.len() == 1 && (key.ends_with("Value") || key.ends_with("_value")) =>
        {
            Some(inner).filter(|inner| !inner.is_null())
        }
        _ => None,
    }
}

fn finite(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .filter(|number: &f64| number.is_finite())
}

/// `None` is a value that is not stated or cannot be read. Either empties the
/// signal; it does not stop the replay.
fn scalar(value: &Value, kind: Kind) -> Option<Signal> {
    let value = unwrapped(value)?;
    match kind {
        Kind::Number => Some(Signal::Number(finite(value)?.to_string())),
        Kind::Flag => Some(Signal::Flag(match value {
            Value::Bool(flag) => *flag,
            Value::String(text) if text.eq_ignore_ascii_case("true") => true,
            Value::String(text) if text.eq_ignore_ascii_case("false") => false,
            _ => return None,
        })),
        Kind::Text => {
            let text = value.as_str().map(str::trim)?;
            if text.len() > MAX_TEXT_BYTES || text.chars().any(char::is_control) {
                return None;
            }
            let lower = text.to_ascii_lowercase();
            let unstated = ["unknown", "invalid", "unavailable", "notavailable", "sna"];
            (!text.is_empty() && !unstated.iter().any(|end| lower.ends_with(end)))
                .then(|| Signal::Text(text.to_owned()))
        }
    }
}

/// Whether a car can have measured this number.
fn possible(name: &str, signal: &Signal) -> bool {
    let Signal::Number(text) = signal else {
        return true;
    };
    let Ok(number) = text.parse::<f64>() else {
        return false;
    };
    match name {
        "GpsHeading" => (0.0..=360.0).contains(&number),
        "VehicleSpeed" | "RatedRange" | "IdealBatteryRange" | "EstBatteryRange"
        | "DCChargingEnergyIn" | "Odometer" | "TpmsPressureFl" | "TpmsPressureFr"
        | "TpmsPressureRl" | "TpmsPressureRr" => number >= 0.0,
        _ => true,
    }
}

fn place(value: &Value) -> Option<Signal> {
    let value = value.get("locationValue").or_else(|| value.get("location_value")).unwrap_or(value);
    if value.get("invalid").is_some() {
        return None;
    }
    let coordinate = |key: &str, limit: f64| {
        let number = finite(value.get(key)?)?;
        (number.abs() <= limit).then(|| number.to_string())
    };
    Some(Signal::Place {
        latitude: coordinate("latitude", 90.0)?,
        longitude: coordinate("longitude", 180.0)?,
    })
}
