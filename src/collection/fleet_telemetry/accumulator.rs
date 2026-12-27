// SPDX-License-Identifier: AGPL-3.0-only

//! The state of one car, merged over the decoded records, in the Owner-shaped
//! groups the lifecycle reads. A car sends a signal when it changes, so what
//! it stated last stays, until the charge or the connection it belonged to
//! ends.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::decoder::{PLAIN, Record, Signal};
use super::memory::AcrossLoss;
use super::{MAX_PACK_COMPONENT_SKEW_MS, TimedPackValue, chosen_charger_power};

/// How long after the message that ended a charge a last reading of it is
/// still taken into the ending, and how long before the message that began a
/// charge a reading already belongs to it.
const LATE_READING_MS: i64 = 30 * 1000;
/// Values that describe one fix. Kept past their own time, they would be stored
/// again as a new position.
const OF_ONE_FIX: [&str; 3] = ["latitude", "longitude", "heading"];
/// Readings of one charge. They end with it.
const OF_ONE_CHARGE: [&str; 6] = [
    "DCChargingEnergyIn",
    "ACChargingPower",
    "DCChargingPower",
    "ChargeAmps",
    "ChargerVoltage",
    "ChargerPhases",
];
/// Facts of the cable and the charger. They outlast a completed charge, while
/// the car stays plugged, and end when it is unplugged.
const OF_ONE_PLUG_IN: [&str; 3] = ["ChargingCableType", "FastChargerPresent", "FastChargerType"];
/// The signals a late reading may still bring into an ending.
const OF_AN_ENDING: [&str; 6] = [
    "DCChargingEnergyIn",
    "BatteryLevel",
    "Soc",
    "RatedRange",
    "IdealBatteryRange",
    "EstBatteryRange",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Complete,
    Disconnected,
}

#[derive(Default)]
pub(super) struct Accumulator {
    groups: Map<String, Value>,
    /// When each member was last stated, by its name without `_`: what the
    /// current summary reads.
    clocks: BTreeMap<String, i64>,
    pack_voltage: Option<TimedPackValue>,
    pack_current: Option<TimedPackValue>,
    ac_power: Option<TimedPackValue>,
    dc_power: Option<TimedPackValue>,
    /// The last report of the gear named one, and the car has not been plugged
    /// in since.
    gear_stated: bool,
    /// The car's last charging state ends a charge.
    ended: Option<End>,
    /// The state of the last time applied ended a charge or a plug-in.
    closing: bool,
    /// Charge readings stated while no charge runs. They belong to the next
    /// charge if it begins soon enough, and to nothing otherwise.
    held: BTreeMap<String, (i64, Signal)>,
    /// Readings up to this time went into an ending.
    taken_until_ms: i64,
    /// What a loss keeps aside until a later reading confirms it.
    across_loss: AcrossLoss,
}

impl Accumulator {
    /// Apply every record of one time and return the response of that time,
    /// without `vin`, with whether the car is connected. `later` holds the
    /// records that follow, in order, with their times.
    pub(super) fn apply<'a>(
        &mut self,
        time_ms: i64,
        records: &[&Record],
        later: impl Iterator<Item = (i64, &'a Record)>,
    ) -> (Map<String, Value>, bool) {
        if let Some(drive) = self.group_mut("drive_state") {
            drive.retain(|key, _| !OF_ONE_FIX.contains(&key.as_str()));
        }
        if std::mem::take(&mut self.closing) {
            self.end_readings();
        }
        let mut online = true;
        let mut lost = false;
        let mut signals = Vec::new();
        for record in records {
            match record {
                Record::Connection { online: connected, .. } => {
                    online = *connected;
                    lost |= !connected;
                }
                Record::Signals(stated) => signals.extend(stated.iter()),
            }
        }
        // A car that moves has left its charge. A charging state drops what was
        // kept too, but only once the counter of its time has been judged.
        if signals
            .iter()
            .any(|(name, signal)| name != "DetailedChargeState" && goes_on(name, signal.as_ref()))
        {
            self.across_loss.car_went_on();
            // A charging state in the same message speaks for itself.
            if !signals.iter().any(|(name, signal)| {
                name == "DetailedChargeState"
                    && matches!(signal, Some(Signal::Text(text)) if charge_state(text).is_some())
            }) {
                self.unplugged_unseen();
            }
        }
        // The counter is judged before the states: one that ends the charge
        // drops what was kept of it.
        for (name, signal) in &signals {
            if name == "DCChargingEnergyIn"
                && let Some(Signal::Number(text)) = signal
                && let Ok(counter) = text.parse::<f64>()
            {
                self.charge_goes_on(time_ms, counter);
            }
        }
        // The charging state first: it decides what the rest of this time is.
        let was_ended = self.ended;
        for (name, signal) in &signals {
            if name == "DetailedChargeState" {
                self.charging_state(time_ms, signal.as_ref());
            }
        }
        for (name, signal) in &signals {
            if name == "DetailedChargeState" {
                continue;
            }
            if was_ended.is_some()
                && self.ended.is_some()
                && OF_ONE_CHARGE.contains(&name.as_str())
            {
                // Held or dropped, it is what a loss must remember.
                if name == "DCChargingEnergyIn"
                    && let Some(Signal::Number(text)) = signal
                    && let Ok(counter) = text.parse::<f64>()
                {
                    self.across_loss.counter_stated(counter);
                }
                match signal {
                    Some(signal) => {
                        self.held.insert(name.clone(), (time_ms, signal.clone()));
                    }
                    None => {
                        self.held.remove(name);
                    }
                }
                continue;
            }
            self.signal(time_ms, name, signal.as_ref());
        }
        if self.ended != was_ended && self.ended.is_some() {
            self.closing = true;
            if was_ended.is_none() {
                self.take_late_readings(time_ms, later);
            }
        }
        // A car that moves is not parked, so it is still in the gear it was in.
        if signals
            .iter()
            .any(|(name, signal)| name == "VehicleSpeed" && goes_on(name, signal.as_ref()))
            && let Some(gear) = self.across_loss.moving_again()
        {
            self.gear_stated = true;
            self.set(time_ms, "drive_state", "shift_state", Some(Value::from(gear)));
        }
        if online {
            self.keep_driving(time_ms);
        }
        // What was stated at the time of a loss was still true then. Nothing
        // of it, and nothing older, is carried past the loss.
        if lost && signals.is_empty() {
            self.lose();
        }
        let response = self.groups.clone();
        if lost {
            // The clocks still describe this response.
            self.clocks = self.lose();
        }
        (response, online)
    }

    /// The car was lost: nothing it stated is known any more. Returns the clocks
    /// of what was known, which are read here before they go.
    pub(super) fn lose(&mut self) -> BTreeMap<String, i64> {
        let charging = matches!(
            self.stated("charge_state", "charging_state").and_then(Value::as_str),
            Some("Starting" | "Charging" | "Stopped" | "NoPower")
        );
        let odometer = self
            .stated("vehicle_state", "odometer")
            .and_then(Value::as_f64)
            .zip(self.clocks.get("odometer").copied());
        let gear = self
            .stated("drive_state", "shift_state")
            .and_then(Value::as_str)
            .and_then(gear)
            .filter(|gear| self.gear_stated && *gear != "P");
        let mut across_loss = std::mem::take(&mut self.across_loss);
        across_loss.lost(charging, self.ended.is_some(), odometer, gear);
        let clocks = std::mem::take(&mut self.clocks);
        *self = Self { across_loss, ..Self::default() };
        clocks
    }

    /// A car that moves is not plugged in. Unless it has stated that it was
    /// unplugged, it was unplugged unseen: what it stated of that charge and
    /// plug-in goes, and its counter is an ended one. After a loss no state may
    /// be known, while the old counter has been stated again.
    fn unplugged_unseen(&mut self) {
        if self
            .stated("charge_state", "charging_state")
            .and_then(Value::as_str)
            .is_some_and(|state| state == "Disconnected")
        {
            return;
        }
        if let Some(fields) = self.group_mut("charge_state") {
            fields.remove("charging_state");
        }
        self.clocks.remove("chargingstate");
        self.ended = Some(End::Disconnected);
        self.end_readings();
    }

    /// A plugged-in car is not in the drive of the gear it last stated. One
    /// whose Park was never seen keeps neither that gear nor its speed, or the
    /// pack current, which dates their group anew, would show it moving.
    fn plugged_in(&mut self) {
        self.gear_stated = false;
        self.across_loss.forget_gear();
        let Some(drive) = self.group_mut("drive_state") else { return };
        if drive.get("shift_state").and_then(Value::as_str) != Some("P") {
            drive.remove("shift_state");
            drive.remove("speed");
            self.clocks.remove("shiftstate");
            self.clocks.remove("speed");
        }
    }

    /// When each member of the last response was stated.
    pub(super) fn clocks(&self) -> &BTreeMap<String, i64> {
        &self.clocks
    }

    /// A counter that has risen since a loss shows the car charging, and still
    /// at the odometer it had unless it states another.
    fn charge_goes_on(&mut self, time_ms: i64, counter: f64) {
        let Some(odometer) = self.across_loss.shows_charging(counter) else { return };
        self.plugged_in();
        self.set(time_ms, "charge_state", "charging_state", Some(Value::from("Charging")));
        if let Some((odometer, stated_ms)) = odometer
            && self.stated("vehicle_state", "odometer").is_none()
        {
            self.set(time_ms, "vehicle_state", "odometer", Some(Value::from(odometer)));
            // It was not measured again. A new time would let travel since its
            // sample count towards the next drive.
            self.clocks.insert("odometer".to_owned(), stated_ms);
        }
    }

    fn stated(&self, group: &str, key: &str) -> Option<&Value> {
        self.groups.get(group)?.get(key)
    }

    fn group_mut(&mut self, group: &str) -> Option<&mut Map<String, Value>> {
        self.groups.get_mut(group).and_then(Value::as_object_mut)
    }

    fn charging_state(&mut self, time_ms: i64, signal: Option<&Signal>) {
        let state = match signal {
            Some(Signal::Text(text)) => charge_state(text),
            _ => None,
        };
        if state.is_some() {
            self.across_loss.state_stated();
        }
        if state.is_some_and(|state| state != "Disconnected") {
            self.plugged_in();
        }
        match state {
            Some("Complete") => self.ended = Some(End::Complete),
            Some("Disconnected") => self.ended = Some(End::Disconnected),
            Some(_) => {
                let another_began = self.ended.take().is_some();
                if another_began {
                    for (name, (at, signal)) in std::mem::take(&mut self.held) {
                        if time_ms - at <= LATE_READING_MS && at > self.taken_until_ms {
                            self.signal(time_ms, &name, Some(&signal));
                        }
                    }
                }
            }
            // No value says nothing about whether a charge has ended.
            None => {}
        }
        self.set(time_ms, "charge_state", "charging_state", state.map(Value::from));
    }

    /// Messages are sorted before they are applied, so the one that ends a
    /// charge can take the readings the car sends just after it.
    fn take_late_readings<'a>(
        &mut self,
        ended_ms: i64,
        later: impl Iterator<Item = (i64, &'a Record)>,
    ) {
        for (at, record) in later {
            if at - ended_ms > LATE_READING_MS {
                break;
            }
            let Record::Signals(signals) = record else {
                if matches!(record, Record::Connection { online: false, .. }) {
                    break;
                }
                continue;
            };
            if signals.iter().any(|(name, signal)| goes_on(name, signal.as_ref())) {
                break;
            }
            for (name, signal) in signals {
                let Some(Signal::Number(text)) = signal else { continue };
                if !OF_AN_ENDING.contains(&name.as_str()) {
                    continue;
                }
                if name == "DCChargingEnergyIn" {
                    let so_far = self
                        .groups
                        .get("charge_state")
                        .and_then(|group| group["charge_energy_added"].as_f64());
                    // A counter that fell is the next charge's.
                    if text.parse::<f64>().ok() < so_far {
                        continue;
                    }
                    self.taken_until_ms = at;
                }
                self.signal(ended_ms, name, signal.as_ref());
            }
        }
    }

    fn end_readings(&mut self) {
        let unplugged = self.ended == Some(End::Disconnected);
        let plug_in = OF_ONE_PLUG_IN.iter().filter(|_| unplugged);
        for name in OF_ONE_CHARGE.iter().chain(plug_in) {
            let member = match *name {
                "ACChargingPower" | "DCChargingPower" => "charger_power",
                name => match PLAIN.iter().find(|(known, ..)| *known == name) {
                    Some((_, _, key, _)) => key,
                    None => continue,
                },
            };
            if let Some(fields) = self.group_mut("charge_state") {
                fields.remove(member);
            }
        }
        self.ac_power = None;
        self.dc_power = None;
    }

    /// A connected car whose gear is still a drive gear is still in its drive,
    /// also while only other signals change. Not once the car has stopped
    /// stating its gear, when it may be parked, or has been plugged in, when
    /// the lifecycle would take a stale gear over the charge.
    fn keep_driving(&mut self, time_ms: i64) {
        if self.gear_stated
            && let Some(drive) = self.group_mut("drive_state")
            && matches!(drive.get("shift_state").and_then(Value::as_str), Some("D" | "R" | "N"))
        {
            drive.insert("timestamp".to_owned(), Value::from(time_ms));
        }
    }

    /// A group carries the time of the last record that said something about
    /// it, so the lifecycle judges it fresh only then.
    fn set(&mut self, time_ms: i64, group: &str, key: &str, value: Option<Value>) {
        let fields = self
            .groups
            .entry(group)
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .expect("a group is an object");
        fields.insert("timestamp".to_owned(), Value::from(time_ms));
        match value {
            Some(value) => {
                fields.insert(key.to_owned(), value);
                self.clocks.insert(key.replace('_', ""), time_ms);
            }
            None => {
                fields.remove(key);
                self.clocks.remove(&key.replace('_', ""));
            }
        }
    }

    fn signal(&mut self, time_ms: i64, name: &str, signal: Option<&Signal>) {
        let number = match signal {
            Some(Signal::Number(text)) => text.parse::<f64>().ok(),
            _ => None,
        };
        let text = match signal {
            Some(Signal::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        if name == "DCChargingEnergyIn"
            && let Some(counter) = number
            && self.across_loss.is_old(counter)
        {
            return;
        }
        match name {
            "Location" => {
                let (latitude, longitude) = match signal {
                    Some(Signal::Place { latitude, longitude }) => (
                        latitude.parse::<f64>().ok().map(Value::from),
                        longitude.parse::<f64>().ok().map(Value::from),
                    ),
                    _ => (None, None),
                };
                self.set(time_ms, "drive_state", "latitude", latitude);
                self.set(time_ms, "drive_state", "longitude", longitude);
            }
            // A car that stops stating its gear has not left it, so the last
            // one stays until another is stated.
            "Gear" => {
                let gear = text.and_then(gear);
                self.gear_stated = gear.is_some();
                if let Some(gear) = gear {
                    self.across_loss.forget_gear();
                    self.set(time_ms, "drive_state", "shift_state", Some(Value::from(gear)));
                }
            }
            "HvacPower" => {
                let on = text.and_then(climate_on).map(Value::from);
                self.set(time_ms, "climate_state", "is_climate_on", on);
            }
            "PackVoltage" | "PackCurrent" => {
                let timed = number.map(|value| TimedPackValue { value, timestamp_ms: time_ms });
                if name == "PackVoltage" {
                    self.pack_voltage = timed;
                } else {
                    self.pack_current = timed;
                }
                // The pack current is negative while the car draws from it.
                let power = self
                    .pack_voltage
                    .zip(self.pack_current)
                    .filter(|(voltage, current)| {
                        voltage.timestamp_ms.abs_diff(current.timestamp_ms)
                            <= MAX_PACK_COMPONENT_SKEW_MS
                    })
                    .map(|(voltage, current)| Value::from(-(voltage.value * current.value) / 1_000.0));
                self.set(time_ms, "drive_state", "power", power);
            }
            "ACChargingPower" | "DCChargingPower" => {
                let timed = number.map(|value| TimedPackValue { value, timestamp_ms: time_ms });
                if name == "ACChargingPower" {
                    self.ac_power = timed;
                } else {
                    self.dc_power = timed;
                }
                let power = chosen_charger_power(self.ac_power, self.dc_power)
                    .map(|chosen| Value::from(chosen.value));
                self.set(time_ms, "charge_state", "charger_power", power);
            }
            _ => {
                if let Some((_, group, key, _)) = PLAIN.iter().find(|(known, ..)| *known == name) {
                    let value = match signal {
                        Some(Signal::Flag(flag)) => Some(Value::from(*flag)),
                        _ => number
                            .map(Value::from)
                            .or_else(|| text.map(|text| Value::from(plug_word(name, text)))),
                    };
                    self.set(time_ms, group, key, value);
                }
            }
        }
    }
}

/// Whether a record shows that the car has gone on to another charge or drive.
fn goes_on(name: &str, signal: Option<&Signal>) -> bool {
    match (name, signal) {
        ("DetailedChargeState", Some(Signal::Text(text))) => {
            !matches!(charge_state(text), None | Some("Complete" | "Disconnected"))
        }
        ("Gear", Some(Signal::Text(text))) => matches!(gear(text), Some("D" | "R" | "N")),
        ("VehicleSpeed", Some(Signal::Number(text))) => {
            text.parse::<f64>().is_ok_and(|speed| speed > 0.0)
        }
        _ => false,
    }
}

fn gear(text: &str) -> Option<&'static str> {
    match text.strip_prefix("ShiftState").unwrap_or(text) {
        "P" | "Park" => Some("P"),
        "R" | "Reverse" => Some("R"),
        "N" | "Neutral" => Some("N"),
        "D" | "Drive" => Some("D"),
        _ => None,
    }
}

fn charge_state(text: &str) -> Option<&'static str> {
    let name = text.strip_prefix("DetailedChargeState").unwrap_or(text);
    ["Disconnected", "NoPower", "Starting", "Charging", "Complete", "Stopped"]
        .into_iter()
        .find(|known| *known == name)
}

fn climate_on(text: &str) -> Option<bool> {
    match text.strip_prefix("HvacPowerState").unwrap_or(text) {
        "Off" => Some(false),
        "On" | "Precondition" | "OverheatProtect" => Some(true),
        _ => None,
    }
}

/// The words of the Hub's own readings for the cable and the fast charger.
fn plug_word<'a>(name: &str, text: &'a str) -> &'a str {
    let prefix = match name {
        "ChargingCableType" => "CableType",
        "FastChargerType" => "FastCharger",
        _ => return text,
    };
    text.strip_prefix(prefix).unwrap_or(text)
}
