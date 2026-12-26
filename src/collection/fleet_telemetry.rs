// SPDX-License-Identifier: AGPL-3.0-only

//! Fleet Telemetry. The Hub receives no telemetry push. [`replay`] turns
//! recorded or synthetic messages into drives and charges offline.
//!
//! This file holds the per-signal times of retained rows: a catalogue of an
//! earlier version can still hold a merged row beside the accumulator state it
//! came from. The current summary reads that state, so an old value never looks
//! freshly measured.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value, json};

mod accumulator;
mod connections;
mod decoder;
mod memory;
/// Offline only, for tests and later use: no command or listener calls it.
#[doc(hidden)]
pub mod replay;

const MAX_STATE_BYTES: usize = 256 * 1024;
const MAX_FIELDS: usize = 256;
const MAX_FIELD_NAME_BYTES: usize = 128;
const MAX_TEXT_BYTES: usize = 1024;
const MAX_CONNECTION_ID_BYTES: usize = 128;
const EARLIEST_TIMESTAMP_MS: i64 = 946_684_800_000;
const MAX_PACK_COMPONENT_SKEW_MS: u64 = 30 * 1000;
const COMPLETE_STATE_VERSION: u32 = 2;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimedPackValue {
    value: f64,
    timestamp_ms: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteAccumulatorState {
    version: u32,
    vin: String,
    owner_data: Map<String, Value>,
    field_watermarks: BTreeMap<String, i64>,
    pack_voltage: Option<TimedPackValue>,
    pack_current: Option<TimedPackValue>,
    ac_power: Option<TimedPackValue>,
    dc_power: Option<TimedPackValue>,
    connection_id: Option<String>,
    /// Absent in states written before it was recorded.
    #[serde(default)]
    replaced_connection_id: Option<String>,
    connection_boundary_ms: Option<i64>,
    created_at_ms: i64,
}

/// The stored state of the vehicle `expected_vin`, validated, or `None` when it
/// is unusable or belongs to another vehicle.
fn restore_complete_for_vin(input: &[u8], expected_vin: &str) -> Option<CompleteAccumulatorState> {
    if input.len() > MAX_STATE_BYTES {
        return None;
    }
    let mut state: CompleteAccumulatorState = serde_json::from_slice(input).ok()?;
    if state.version != COMPLETE_STATE_VERSION
        || state.created_at_ms < 0
        || state.field_watermarks.len() > MAX_FIELDS + 1
        || state.field_watermarks.iter().any(|(field, timestamp)| {
            field.len() > MAX_FIELD_NAME_BYTES
                || field.is_empty()
                || *timestamp < EARLIEST_TIMESTAMP_MS
        })
        || state
            .connection_boundary_ms
            .is_some_and(|boundary| boundary < EARLIEST_TIMESTAMP_MS)
        || [&state.connection_id, &state.replaced_connection_id]
            .into_iter()
            .flatten()
            .any(|id| !valid_connection_id(id))
        || [
            state.pack_voltage,
            state.pack_current,
            state.ac_power,
            state.dc_power,
        ]
        .into_iter()
        .flatten()
        .any(|value| !value.value.is_finite() || value.timestamp_ms < EARLIEST_TIMESTAMP_MS)
        || !valid_vin(&state.vin)
        || state.vin != expected_vin
    {
        return None;
    }
    state.owner_data = sanitize_existing_owner(&state.owner_data)?;
    if state
        .owner_data
        .get("vin")
        .and_then(Value::as_str)
        .is_some_and(|owner_vin| owner_vin != state.vin)
    {
        return None;
    }
    Some(state)
}

/// Only use the complete state that produced this retained observation.
/// State and snapshot are read together, and never supplied over HTTP.
pub(crate) fn retained_clocks(
    bytes: &[u8],
    owner: &Map<String, Value>,
    observed: i64,
) -> Option<BTreeMap<String, i64>> {
    let vin = owner.get("vin")?.as_str()?;
    let state = restore_complete_for_vin(bytes, vin)?;
    if state.created_at_ms != observed {
        return None;
    }
    // The stored response passes through the same allowlist as a poll.
    // In particular, created_at belongs to the accumulator alone.
    let raw = json!({"response": state.owner_data});
    let mut kept = crate::owner_api::allowlisted_provider_response_v1(&raw).ok()?;
    let mut owner = owner.clone();
    forget_unplugged(&mut kept);
    forget_unplugged(&mut owner);
    if kept != owner {
        return None;
    }
    let mut clocks = member_clocks(&state.field_watermarks);
    if let Some(chosen) = chosen_charger_power(state.ac_power, state.dc_power) {
        clocks.insert("chargerpower", chosen.timestamp_ms);
    } else if specific_power_seen(&state.field_watermarks, state.connection_boundary_ms) {
        clocks.remove("chargerpower");
    }
    if let (Some(voltage), Some(current)) = (state.pack_voltage, state.pack_current)
        && voltage.timestamp_ms.abs_diff(current.timestamp_ms) <= MAX_PACK_COMPONENT_SKEW_MS
    {
        let time = voltage.timestamp_ms.max(current.timestamp_ms);
        let direct = clocks.entry("power").or_insert(time);
        *direct = (*direct).max(time);
    }
    Some(
        clocks
            .into_iter()
            .filter(|(_, t)| {
                *t <= observed && state.connection_boundary_ms.is_none_or(|end| *t > end)
            })
            .map(|(key, t)| (key.to_owned(), t))
            .collect(),
    )
}

/// The cable and fast-charger facts are no longer true of an unplugged car. A
/// stored state does not keep them, though the row it came from does.
fn forget_unplugged(owner: &mut Map<String, Value>) {
    if let Some(charge) = owner.get_mut("charge_state").and_then(Value::as_object_mut)
        && charge.get("charging_state").and_then(Value::as_str) == Some("Disconnected")
    {
        for key in ["conn_charge_cable", "fast_charger_present", "fast_charger_type"] {
            charge.remove(key);
        }
    }
}

/// Receiver signals have independent clocks. Several spellings feed the
/// same Owner field, and a structured signal can supply more than one.
/// The default is the Owner key with punctuation and case removed.
fn projected_members(signal: &str) -> impl Iterator<Item = &str> {
    let fields: &'static [&str] = match signal {
        "location" => &["latitude", "longitude"],
        "vehiclespeed" => &["speed"],
        "gear" => &["shiftstate"],
        "gpsheading" => &["heading"],
        "elevation" => &["nativelocationelevation"],
        "soc" | "usablesoc" => &["usablebatterylevel"],
        "ratedrange" => &["batteryrange"],
        "idealrange" => &["idealbatteryrange"],
        "estimatedrange" | "estrange" => &["estbatteryrange"],
        "chargestate" | "detailedchargestate" => &["chargingstate"],
        "dcchargingenergyin" => &["chargeenergyadded"],
        "chargeamps" => &["chargeractualcurrent"],
        "chargetofull" => &["timetofullcharge"],
        "chargecable" => &["connchargecable"],
        "hvacpower" => &["isclimateon"],
        "preconditioningenabled" => &["ispreconditioning"],
        "hvacfanstatus" => &["fanstatus"],
        "hvaclefttemperaturerequest" => &["drivertempsetting"],
        "hvacrighttemperaturerequest" => &["passengertempsetting"],
        "frontdefroster" => &["isfrontdefrosteron"],
        "reardefroster" => &["isreardefrosteron"],
        "version" | "firmwareversion" => &["carversion"],
        "doorstate" => &["df", "dr", "pf", "pr", "ft", "rt"],
        "driverfrontdoor" => &["df"],
        "driverreardoor" => &["dr"],
        "passengerfrontdoor" => &["pf"],
        "passengerreardoor" => &["pr"],
        "driverfrontwindow" => &["fdwindow"],
        "driverrearwindow" => &["rdwindow"],
        "passengerfrontwindow" => &["fpwindow"],
        "passengerrearwindow" => &["rpwindow"],
        "trunk" | "reartrunk" => &["rt"],
        "frunk" | "fronttrunk" => &["ft"],
        "tpmssoftwarnings" => &[
            "tpmssoftwarningfl",
            "tpmssoftwarningfr",
            "tpmssoftwarningrl",
            "tpmssoftwarningrr",
        ],
        "displayname" => &["vehiclename"],
        "model" => &["cartype"],
        "trim" => &["trimbadging"],
        "softwareupdatestatus" | "updatestatus" => &["status"],
        "softwareupdateversion" | "updateversion" => &["version"],
        "softwareupdatedownloadpercentcomplete" | "softwareupdatedownloadpercent" => {
            &["downloadperc"]
        }
        "softwareupdateinstallationpercentcomplete" | "softwareupdateinstallpercent" => {
            &["installperc"]
        }
        _ => &[],
    };
    fields
        .iter()
        .copied()
        .chain(fields.is_empty().then_some(signal))
}

fn member_clocks(watermarks: &BTreeMap<String, i64>) -> BTreeMap<&str, i64> {
    let mut clocks = BTreeMap::new();
    for (signal, time) in watermarks {
        if signal == "chargeenergyadded" || !is_known_signal(signal) {
            continue;
        }
        for member in projected_members(signal) {
            let clock = clocks.entry(member).or_insert(*time);
            *clock = (*clock).max(*time);
        }
    }
    clocks
}

fn specific_power_seen(watermarks: &BTreeMap<String, i64>, boundary: Option<i64>) -> bool {
    ["acchargingpower", "dcchargingpower"].iter().any(|key| {
        watermarks
            .get(*key)
            .is_some_and(|t| boundary.is_none_or(|end| *t > end))
    })
}

/// AC above zero wins; otherwise delivered DC power; otherwise a delivered
/// zero. Each value keeps the time of the signal that supplied it.
fn chosen_charger_power(
    ac: Option<TimedPackValue>,
    dc: Option<TimedPackValue>,
) -> Option<TimedPackValue> {
    match (ac, dc) {
        (Some(ac), _) if ac.value > 0.0 => Some(ac),
        (_, Some(dc)) if dc.value > 0.0 => Some(dc),
        (Some(ac), _) => Some(ac),
        (None, dc) => dc,
    }
}

/// Whether an accumulator watermark names a signal that feeds an Owner field.
fn is_known_signal(key: &str) -> bool {
    matches!(
        key,
        "location"
            | "latitude"
            | "longitude"
            | "vehiclespeed"
            | "speed"
            | "gear"
            | "shiftstate"
            | "power"
            | "heading"
            | "gpsheading"
            | "elevation"
            | "packvoltage"
            | "packcurrent"
            | "soc"
            | "batterylevel"
            | "usablebatterylevel"
            | "usablesoc"
            | "ratedrange"
            | "batteryrange"
            | "idealrange"
            | "idealbatteryrange"
            | "estimatedrange"
            | "estrange"
            | "estbatteryrange"
            | "chargestate"
            | "detailedchargestate"
            | "chargingstate"
            | "chargeenergyadded"
            | "dcchargingenergyin"
            | "chargerpower"
            | "fastchargerpresent"
            | "fastchargertype"
            | "acchargingpower"
            | "dcchargingpower"
            | "chargeractualcurrent"
            | "chargeamps"
            | "chargerpilotcurrent"
            | "chargervoltage"
            | "chargerphases"
            | "chargetofull"
            | "timetofullcharge"
            | "chargelimitsoc"
            | "chargeportdooropen"
            | "chargecable"
            | "connchargecable"
            | "insidetemp"
            | "outsidetemp"
            | "hvacpower"
            | "isclimateon"
            | "preconditioningenabled"
            | "ispreconditioning"
            | "climatekeepermode"
            | "hvacfanstatus"
            | "fanstatus"
            | "hvaclefttemperaturerequest"
            | "drivertempsetting"
            | "hvacrighttemperaturerequest"
            | "passengertempsetting"
            | "frontdefroster"
            | "isfrontdefrosteron"
            | "reardefroster"
            | "isreardefrosteron"
            | "cartype"
            | "model"
            | "trimbadging"
            | "trim"
            | "exteriorcolor"
            | "wheeltype"
            | "spoilertype"
            | "softwareupdatestatus"
            | "updatestatus"
            | "softwareupdateversion"
            | "updateversion"
            | "softwareupdatedownloadpercentcomplete"
            | "softwareupdatedownloadpercent"
            | "downloadperc"
            | "softwareupdateinstallationpercentcomplete"
            | "softwareupdateinstallpercent"
            | "installperc"
            | "odometer"
            | "locked"
            | "sentrymode"
            | "isuserpresent"
            | "servicemode"
            | "version"
            | "carversion"
            | "firmwareversion"
            | "doorstate"
            | "driverfrontdoor"
            | "driverreardoor"
            | "passengerfrontdoor"
            | "passengerreardoor"
            | "driverfrontwindow"
            | "fdwindow"
            | "rdwindow"
            | "fpwindow"
            | "rpwindow"
            | "driverrearwindow"
            | "passengerfrontwindow"
            | "passengerrearwindow"
            | "trunk"
            | "reartrunk"
            | "frunk"
            | "fronttrunk"
            | "tpmspressurefl"
            | "tpmspressurefr"
            | "tpmspressurerl"
            | "tpmspressurerr"
            | "tpmssoftwarningfl"
            | "tpmssoftwarningfr"
            | "tpmssoftwarningrl"
            | "tpmssoftwarningrr"
            | "tpmssoftwarnings"
            | "vehiclename"
            | "displayname"
    )
}

fn valid_vin(value: &str) -> bool {
    value.len() == 17
        && value.bytes().all(|byte| {
            byte.is_ascii_digit()
                || (byte.is_ascii_uppercase() && !matches!(byte, b'I' | b'O' | b'Q'))
        })
}

fn valid_connection_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_CONNECTION_ID_BYTES
        && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn sanitize_existing_owner(source: &Map<String, Value>) -> Option<Map<String, Value>> {
    let mut target = Map::new();
    for key in [
        "id",
        "vehicle_id",
        "vin",
        "display_name",
        "state",
        "created_at",
    ] {
        if let Some(value) = source.get(key).and_then(safe_scalar) {
            target.insert(key.to_owned(), value);
        }
    }
    for group in [
        "drive_state",
        "charge_state",
        "climate_state",
        "vehicle_state",
        "vehicle_config",
        "gui_settings",
    ] {
        let Some(fields) = source.get(group).and_then(Value::as_object) else {
            continue;
        };
        let mut copied = Map::new();
        for (key, value) in fields {
            if key == "software_update" {
                let update = value
                    .as_object()?
                    .iter()
                    .filter_map(|(key, value)| safe_scalar(value).map(|value| (key.clone(), value)))
                    .collect();
                copied.insert(key.clone(), Value::Object(update));
            } else if let Some(value) = safe_scalar(value) {
                copied.insert(key.clone(), value);
            }
        }
        if !copied.is_empty() {
            target.insert(group.to_owned(), Value::Object(copied));
        }
    }
    Some(target)
}

fn safe_scalar(value: &Value) -> Option<Value> {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => Some(value.clone()),
        Value::String(text)
            if text.len() <= MAX_TEXT_BYTES && !text.chars().any(char::is_control) =>
        {
            Some(value.clone())
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "fleet_telemetry/tests.rs"]
mod tests;
