// SPDX-License-Identifier: AGPL-3.0-only

//! Reader of the telemetry state an earlier Hub stored.
//!
//! The Fleet API is used for polling only: nothing receives telemetry and
//! nothing writes this state. A database from an earlier Hub may still hold a
//! car's last telemetry snapshot together with the accumulator state that
//! produced it, and that state alone says when each value of the snapshot was
//! measured. The current summary reads it for that.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value, json};

const MAX_STATE_BYTES: usize = 256 * 1024;
const MAX_STATE_FIELDS: usize = 256;
const MAX_FIELD_NAME_BYTES: usize = 128;
const MAX_TEXT_BYTES: usize = 1024;
const MAX_CONNECTION_ID_BYTES: usize = 128;
const EARLIEST_TIMESTAMP_MS: i64 = 946_684_800_000;
const MAX_PACK_COMPONENT_SKEW_MS: u64 = 30 * 1000;
const COMPLETE_STATE_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimedPackValue {
    value: f64,
    timestamp_ms: i64,
}

/// The stored state, version 2.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FleetTelemetryAccumulator {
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

impl FleetTelemetryAccumulator {
    /// The state of `vin`, or `None` when it is damaged, of another version or
    /// of another car.
    fn stored_for_vin(input: &[u8], vin: &str) -> Option<Self> {
        if input.len() > MAX_STATE_BYTES {
            return None;
        }
        let mut state: Self = serde_json::from_slice(input).ok()?;
        let measured = [
            state.pack_voltage,
            state.pack_current,
            state.ac_power,
            state.dc_power,
        ];
        let usable = state.version == COMPLETE_STATE_VERSION
            && state.created_at_ms >= 0
            && state.field_watermarks.len() <= MAX_STATE_FIELDS + 1
            && state.field_watermarks.iter().all(|(field, timestamp)| {
                !field.is_empty()
                    && field.len() <= MAX_FIELD_NAME_BYTES
                    && *timestamp >= EARLIEST_TIMESTAMP_MS
            })
            && state
                .connection_boundary_ms
                .is_none_or(|boundary| boundary >= EARLIEST_TIMESTAMP_MS)
            && [&state.connection_id, &state.replaced_connection_id]
                .into_iter()
                .flatten()
                .all(|id| is_connection_id(id))
            && measured
                .into_iter()
                .flatten()
                .all(|value| value.value.is_finite() && value.timestamp_ms >= EARLIEST_TIMESTAMP_MS)
            && is_vin(vin)
            && state.vin == vin;
        if !usable {
            return None;
        }
        state.owner_data = sanitize_existing_owner(&state.owner_data)?;
        state
            .owner_data
            .get("vin")
            .and_then(Value::as_str)
            .is_none_or(|owner_vin| owner_vin == vin)
            .then_some(state)
    }

    /// Only use the complete state that produced this retained observation.
    /// State and snapshot are read together, and never supplied over HTTP.
    pub(crate) fn retained_clocks(
        bytes: &[u8],
        owner: &Map<String, Value>,
        observed: i64,
    ) -> Option<BTreeMap<String, i64>> {
        let vin = owner.get("vin")?.as_str()?;
        let state = Self::stored_for_vin(bytes, vin)?;
        if state.created_at_ms != observed {
            return None;
        }
        // The stored response passes through the same allowlist as a poll.
        // In particular, created_at belongs to the accumulator alone.
        let raw = json!({"response": state.owner_data});
        if crate::owner_api::allowlisted_provider_response_v1(&raw).ok()? != *owner {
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
        if signal == "chargeenergyadded" || !is_owner_signal(signal) {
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

/// The signals that supplied a field of the snapshot. The state also keeps the
/// clocks of its own bookkeeping, which are no field.
fn is_owner_signal(key: &str) -> bool {
    matches!(
        key,
        "location" | "latitude" | "longitude" | "vehiclespeed" | "speed" | "gear"
            | "shiftstate" | "power" | "heading" | "gpsheading" | "elevation" | "packvoltage"
            | "packcurrent" | "soc" | "batterylevel" | "usablebatterylevel" | "usablesoc"
            | "ratedrange" | "batteryrange" | "idealrange" | "idealbatteryrange"
            | "estimatedrange" | "estrange" | "estbatteryrange" | "chargestate"
            | "detailedchargestate" | "chargingstate" | "chargeenergyadded"
            | "dcchargingenergyin" | "chargerpower" | "fastchargerpresent" | "fastchargertype"
            | "acchargingpower" | "dcchargingpower" | "chargeractualcurrent" | "chargeamps"
            | "chargerpilotcurrent" | "chargervoltage" | "chargerphases" | "chargetofull"
            | "timetofullcharge" | "chargelimitsoc" | "chargeportdooropen" | "chargecable"
            | "connchargecable" | "insidetemp" | "outsidetemp" | "hvacpower" | "isclimateon"
            | "preconditioningenabled" | "ispreconditioning" | "climatekeepermode"
            | "hvacfanstatus" | "fanstatus" | "hvaclefttemperaturerequest"
            | "drivertempsetting" | "hvacrighttemperaturerequest" | "passengertempsetting"
            | "frontdefroster" | "isfrontdefrosteron" | "reardefroster" | "isreardefrosteron"
            | "cartype" | "model" | "trimbadging" | "trim" | "exteriorcolor" | "wheeltype"
            | "spoilertype" | "softwareupdatestatus" | "updatestatus" | "softwareupdateversion"
            | "updateversion" | "softwareupdatedownloadpercentcomplete"
            | "softwareupdatedownloadpercent" | "downloadperc"
            | "softwareupdateinstallationpercentcomplete" | "softwareupdateinstallpercent"
            | "installperc" | "odometer" | "locked" | "sentrymode" | "isuserpresent"
            | "servicemode" | "version" | "carversion" | "firmwareversion" | "doorstate"
            | "driverfrontdoor" | "driverreardoor" | "passengerfrontdoor" | "passengerreardoor"
            | "driverfrontwindow" | "fdwindow" | "rdwindow" | "fpwindow" | "rpwindow"
            | "driverrearwindow" | "passengerfrontwindow" | "passengerrearwindow" | "trunk"
            | "reartrunk" | "frunk" | "fronttrunk" | "tpmspressurefl" | "tpmspressurefr"
            | "tpmspressurerl" | "tpmspressurerr" | "tpmssoftwarningfl" | "tpmssoftwarningfr"
            | "tpmssoftwarningrl" | "tpmssoftwarningrr" | "tpmssoftwarnings" | "vehiclename"
            | "displayname"
    )
}

fn is_vin(value: &str) -> bool {
    value.len() == 17
        && value.bytes().all(|byte| {
            byte.is_ascii_digit()
                || (byte.is_ascii_uppercase() && !matches!(byte, b'I' | b'O' | b'Q'))
        })
}

fn is_connection_id(value: &str) -> bool {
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
