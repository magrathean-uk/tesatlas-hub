// SPDX-License-Identifier: AGPL-3.0-only

//! `control export-history`: the drives and charges of one period as a new
//! folder of CSV and GPX files, a summary and, written last, a manifest.
//!
//! Errors name no stored value, and the terminal gets counts only.

use std::{
    error::Error,
    fs::{self, DirBuilder, File},
    io::{self, BufWriter, Write},
    os::{fd::OwnedFd, unix::fs::DirBuilderExt},
    path::{Path, PathBuf},
};

use rustix::fs::{AtFlags, CWD, Mode, OFlags, fchmod, fstat, fsync, open, openat, renameat, statat, unlinkat};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tesatlas_hub::{
    db::{
        HubStore,
        history_export::{
            DriveTrack, HistoryExport, HistoryRow, OpenHistoryKind, OpenHistorySession, TrackState,
        },
        hub_ids::is_hub_id,
    },
    gpx::{write_gpx_end, write_gpx_point, write_gpx_start},
    hub_pack::ProjectionPosition,
    runtime::history_rebuild::available_bytes,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

const FORMAT_VERSION: u32 = 1;
const UNREADABLE: &str = "a stored row cannot be read";
const UNKNOWN_FIELDS: &str = "other_fields_json";
/// The export stops below this much free space, on the volume of its folder and
/// on that of the Hub's data, far above the recorder's emergency reserve.
const FREE_SPACE_FLOOR: u64 = 512 * 1024 * 1024;
const ROWS_PER_SPACE_CHECK: u64 = 2_000;

/// The stored JSON member and the CSV column of each field. A member that ends
/// in `_ms` is written as a UTC time.
pub(super) const DRIVE_COLUMNS: &[(&str, &str)] = &[
    ("id", "drive_id"),
    ("car_id", "car_id"),
    ("start_date_ms", "start_time_utc"),
    ("end_date_ms", "end_time_utc"),
    ("optimized_at_ms", "optimized_time_utc"),
    ("distance_km", "distance_km"),
    ("duration_min", "duration_min"),
    ("efficiency", "efficiency"),
    ("outside_temp_avg", "outside_temp_avg_c"),
    ("inside_temp_avg", "inside_temp_avg_c"),
    ("speed_max", "speed_max_kmh"),
    ("power_max", "power_max_kw"),
    ("power_min", "power_min_kw"),
    ("start_ideal_range_km", "start_ideal_range_km"),
    ("end_ideal_range_km", "end_ideal_range_km"),
    ("start_address", "start_address"),
    ("end_address", "end_address"),
    ("start_geofence", "start_geofence"),
    ("end_geofence", "end_geofence"),
    ("start_latitude", "start_latitude_deg"),
    ("start_longitude", "start_longitude_deg"),
    ("end_latitude", "end_latitude_deg"),
    ("end_longitude", "end_longitude_deg"),
    ("start_soc", "start_battery_percent"),
    ("end_soc", "end_battery_percent"),
    ("start_rated_range_km", "start_rated_range_km"),
    ("end_rated_range_km", "end_rated_range_km"),
    ("ascent", "ascent_m"),
    ("descent", "descent_m"),
];

pub(super) const CHARGE_COLUMNS: &[(&str, &str)] = &[
    ("id", "charge_id"),
    ("car_id", "car_id"),
    ("start_date_ms", "start_time_utc"),
    ("end_date_ms", "end_time_utc"),
    ("charge_energy_added", "charge_energy_added_kwh"),
    ("charge_energy_used_kwh", "charge_energy_used_kwh"),
    ("start_ideal_range_km", "start_ideal_range_km"),
    ("end_ideal_range_km", "end_ideal_range_km"),
    ("cost", "cost"),
    ("fast_charger_type", "fast_charger_type"),
    ("billing_type", "billing_type"),
    ("cost_per_unit", "cost_per_unit"),
    ("session_fee", "session_fee"),
    ("start_latitude", "start_latitude_deg"),
    ("start_longitude", "start_longitude_deg"),
    ("start_battery_level", "start_battery_percent"),
    ("end_battery_level", "end_battery_percent"),
    ("duration_min", "duration_min"),
    ("address", "address"),
    ("location_name", "location_name"),
    ("geofence", "geofence"),
    ("is_dc", "is_dc"),
    ("charge_rate_km_per_hour", "charge_rate_km_per_h"),
    ("max_charger_power_kw", "max_charger_power_kw"),
    ("outside_temp_avg", "outside_temp_avg_c"),
    ("start_rated_range_km", "start_rated_range_km"),
    ("end_rated_range_km", "end_rated_range_km"),
];

pub(super) const POSITION_COLUMNS: &[(&str, &str)] = &[
    ("id", "position_id"),
    ("drive_id", "drive_id"),
    ("car_id", "car_id"),
    ("date_ms", "time_utc"),
    ("latitude", "latitude_deg"),
    ("longitude", "longitude_deg"),
    ("speed", "speed_kmh"),
    ("power", "power_kw"),
    ("battery_level", "battery_percent"),
    ("usable_battery_level", "usable_battery_percent"),
    ("elevation", "elevation_m"),
    ("odometer", "odometer_km"),
    ("ideal_battery_range_km", "ideal_battery_range_km"),
    ("est_battery_range_km", "est_battery_range_km"),
    ("rated_battery_range_km", "rated_battery_range_km"),
    ("fan_status", "fan_status"),
    ("driver_temp_setting", "driver_temp_setting_c"),
    ("passenger_temp_setting", "passenger_temp_setting_c"),
    ("is_climate_on", "is_climate_on"),
    ("is_rear_defroster_on", "is_rear_defroster_on"),
    ("is_front_defroster_on", "is_front_defroster_on"),
    ("inside_temp", "inside_temp_c"),
    ("outside_temp", "outside_temp_c"),
    ("battery_heater", "battery_heater"),
    ("battery_heater_on", "battery_heater_on"),
    ("battery_heater_no_power", "battery_heater_no_power"),
    ("tpms_pressure_fl", "tpms_pressure_fl_bar"),
    ("tpms_pressure_fr", "tpms_pressure_fr_bar"),
    ("tpms_pressure_rl", "tpms_pressure_rl_bar"),
    ("tpms_pressure_rr", "tpms_pressure_rr_bar"),
];

pub(super) const SAMPLE_COLUMNS: &[(&str, &str)] = &[
    ("id", "sample_id"),
    ("charge_process_id", "charge_id"),
    ("timestamp_ms", "time_utc"),
    ("battery_level", "battery_percent"),
    ("usable_battery_level", "usable_battery_percent"),
    ("charge_energy_added_kwh", "charge_energy_added_kwh"),
    ("charger_power_kw", "charger_power_kw"),
    ("charger_voltage", "charger_voltage_v"),
    ("charger_actual_current", "charger_actual_current_a"),
    ("charger_pilot_current", "charger_pilot_current_a"),
    ("charger_phases", "charger_phases"),
    ("ideal_range_km", "ideal_range_km"),
    ("rated_range_km", "rated_range_km"),
    ("outside_temp_c", "outside_temp_c"),
    ("battery_heater_on", "battery_heater_on"),
    ("battery_heater", "battery_heater"),
    ("battery_heater_no_power", "battery_heater_no_power"),
    ("not_enough_power_to_heat", "not_enough_power_to_heat"),
    ("fast_charger_present", "fast_charger_present"),
    ("fast_charger_brand", "fast_charger_brand"),
    ("fast_charger_type", "fast_charger_type"),
    ("charge_cable", "charge_cable"),
];

const ORIGINS: [&str; 3] =
    ["made by the Hub", "from the source", "from the source, continued by the Hub"];

type Failure = Box<dyn Error>;

/// Watches the free space while rows are written.
struct Space<'a> {
    free: &'a mut dyn FnMut() -> Option<u64>,
    rows: u64,
}

impl Space<'_> {
    fn check(&mut self) -> Result<(), Failure> {
        match (self.free)() {
            Some(free) if free >= FREE_SPACE_FLOOR => Ok(()),
            Some(_) => Err("less than 512 MiB of free space is left, so the export stopped and \
                 removed what it had made"
                .into()),
            None => Err("the free space cannot be read, so the export stopped and removed what \
                 it had made"
                .into()),
        }
    }

    fn row(&mut self) -> Result<(), Failure> {
        self.rows += 1;
        if self.rows.is_multiple_of(ROWS_PER_SPACE_CHECK) {
            self.check()?;
        }
        Ok(())
    }
}

/// The folder of this run and the files it made in it. The files are made,
/// renamed and removed through the folder's own descriptor, so a link or
/// another folder later put at its path is never followed.
struct Folder {
    path: PathBuf,
    descriptor: OwnedFd,
    made: Vec<String>,
}

impl Folder {
    fn create_file(&mut self, name: &str) -> io::Result<File> {
        let private = Mode::RUSR | Mode::WUSR;
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let file = File::from(openat(&self.descriptor, name, flags, private)?);
        self.made.push(name.to_owned());
        // The mode above is narrowed by the umask.
        fchmod(&file, private)?;
        Ok(file)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        renameat(&self.descriptor, from, &self.descriptor, to)?;
        self.made.push(to.to_owned());
        Ok(())
    }

    /// Whether the path still names the folder this run made.
    fn is_at_its_path(&self) -> bool {
        match (fstat(&self.descriptor), statat(CWD, &self.path, AtFlags::SYMLINK_NOFOLLOW)) {
            (Ok(made), Ok(found)) => made.st_dev == found.st_dev && made.st_ino == found.st_ino,
            _ => false,
        }
    }

    /// Removes what this run made and nothing else: the folder stays when
    /// something else is in it.
    fn remove(&self) {
        for name in &self.made {
            let _ = unlinkat(&self.descriptor, name.as_str(), AtFlags::empty());
        }
        if self.is_at_its_path() {
            let _ = fs::remove_dir(&self.path);
        }
    }
}

/// A new private file that adds up the SHA-256 of what is written to it.
struct OutputFile {
    name: String,
    file: BufWriter<File>,
    hasher: Sha256,
}

impl OutputFile {
    fn create(folder: &mut Folder, name: impl Into<String>) -> io::Result<Self> {
        let name = name.into();
        let file = folder.create_file(&name)?;
        Ok(Self { name, file: BufWriter::new(file), hasher: Sha256::new() })
    }

    /// Puts the file on the disk and gives its manifest entry.
    fn finish(mut self, rows: Option<u64>) -> io::Result<Value> {
        self.file.flush()?;
        self.file.get_ref().sync_all()?;
        let sum: String =
            self.hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(json!({"name": self.name, "rows": rows, "sha256": sum}))
    }
}

impl Write for OutputFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.file.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// A text cell. It is always quoted, and one that a spreadsheet would run as a
/// formula starts with an apostrophe; so does one that already starts with an
/// apostrophe, so that removing one gives the stored text back.
fn text_cell(writer: &mut impl Write, text: &str) -> io::Result<()> {
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r', '\'']) { "'" } else { "" };
    write!(writer, "\"{guard}{}\"", text.replace('"', "\"\""))
}

fn utc(epoch_ms: i64) -> Result<String, Failure> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(epoch_ms) * 1_000_000)
        .ok()
        .and_then(|time| time.format(&Rfc3339).ok())
        .ok_or_else(|| UNREADABLE.into())
}

struct Table {
    file: OutputFile,
    columns: &'static [(&'static str, &'static str)],
    rows: u64,
}

impl Table {
    fn create(
        folder: &mut Folder,
        name: &str,
        columns: &'static [(&'static str, &'static str)],
        beside: &[&str],
    ) -> io::Result<Self> {
        let mut file = OutputFile::create(folder, name)?;
        let headers: Vec<&str> = columns
            .iter()
            .map(|(_, header)| *header)
            .chain(beside.iter().copied())
            .chain([UNKNOWN_FIELDS])
            .collect();
        write!(file, "{}\r\n", headers.join(","))?;
        Ok(Self { file, columns, rows: 0 })
    }

    fn row(&mut self, mut stored: Map<String, Value>, beside: &[Option<&str>]) -> Result<(), Failure> {
        for (index, (member, _)) in self.columns.iter().enumerate() {
            if index > 0 {
                self.file.write_all(b",")?;
            }
            match stored.remove(*member) {
                None | Some(Value::Null) => {}
                Some(value) if member.ends_with("_ms") => {
                    let time = value.as_i64().ok_or(UNREADABLE)?;
                    self.file.write_all(utc(time)?.as_bytes())?;
                }
                Some(Value::String(text)) => text_cell(&mut self.file, &text)?,
                Some(value) => write!(self.file, "{value}")?,
            }
        }
        for value in beside {
            self.file.write_all(b",")?;
            if let Some(value) = value {
                text_cell(&mut self.file, value)?;
            }
        }
        self.file.write_all(b",")?;
        // Nothing stored is dropped for want of a column. The identification
        // number of the car is never written.
        stored.remove("vin");
        if !stored.is_empty() {
            text_cell(&mut self.file, &Value::Object(stored).to_string())?;
        }
        self.file.write_all(b"\r\n")?;
        self.rows += 1;
        Ok(())
    }

    fn finish(self) -> io::Result<Value> {
        self.file.finish(Some(self.rows))
    }
}

fn members(row: &HistoryRow) -> Result<Map<String, Value>, Failure> {
    serde_json::from_str(&row.json).map_err(|_| UNREADABLE.into())
}

#[derive(Default)]
struct Total {
    sum: f64,
    missing: u64,
}

impl Total {
    fn add(&mut self, value: Option<&Value>) {
        match value.and_then(Value::as_f64) {
            Some(value) => self.sum += value,
            None => self.missing += 1,
        }
    }
}

#[derive(Default)]
struct Summary {
    drives: [u64; 3],
    charges: [u64; 3],
    distance: Total,
    added: Total,
    used: Total,
    first_ms: Option<i64>,
    last_ms: Option<i64>,
    sessions: Vec<String>,
    tracks: Vec<String>,
}

impl Summary {
    fn seen(&mut self, stored: &Map<String, Value>, members: &[&str]) {
        for time in members.iter().filter_map(|member| stored.get(*member)?.as_i64()) {
            self.first_ms = Some(self.first_ms.map_or(time, |first| first.min(time)));
            self.last_ms = Some(self.last_ms.map_or(time, |last| last.max(time)));
        }
    }

    /// Counts one drive or charge and gives the words for where it came from.
    fn session(
        &mut self,
        kind: &str,
        row: &HistoryRow,
        stored: &Map<String, Value>,
    ) -> Result<&'static str, Failure> {
        let origin = if is_hub_id(row.id) {
            0
        } else if row.holds_hub_rows {
            2
        } else {
            1
        };
        let counts = if kind == "drive" { &mut self.drives } else { &mut self.charges };
        counts[origin] += 1;
        self.seen(stored, &["start_date_ms", "end_date_ms"]);
        let time = |member| {
            stored
                .get(member)
                .and_then(Value::as_i64)
                .map_or_else(|| Ok("no stored time".to_owned()), utc)
        };
        self.sessions.push(format!(
            "{kind} {}, {} to {}, {}",
            row.id,
            time("start_date_ms")?,
            time("end_date_ms")?,
            ORIGINS[origin],
        ));
        Ok(ORIGINS[origin])
    }
}

struct Counts {
    drives: u64,
    charges: u64,
    positions: u64,
    samples: u64,
    gpx: u64,
    open: u64,
    open_unreadable: bool,
    incomplete: u64,
}

/// Writes one drive's track to its GPX file and to `positions.csv`.
fn write_track(
    folder: &mut Folder,
    drive_id: i64,
    start_ms: i64,
    track: &DriveTrack,
    positions: &mut Table,
    summary: &mut Summary,
    space: &mut Space<'_>,
) -> Result<Value, Failure> {
    let mut file = OutputFile::create(folder, format!("drive-{drive_id}.gpx"))?;
    write_gpx_start(&mut file, start_ms)?;
    for point in &track.points {
        let position: ProjectionPosition =
            serde_json::from_str(&point.json).map_err(|_| UNREADABLE)?;
        write_gpx_point(&mut file, &position)?;
        let stored = serde_json::from_str(&point.json).map_err(|_| UNREADABLE)?;
        write_position(positions, summary, space, stored)?;
    }
    write_gpx_end(&mut file)?;
    Ok(file.finish(Some(track.points.len() as u64))?)
}

fn write_position(
    positions: &mut Table,
    summary: &mut Summary,
    space: &mut Space<'_>,
    stored: Map<String, Value>,
) -> Result<(), Failure> {
    summary.seen(&stored, &["date_ms"]);
    positions.row(stored, &[])?;
    space.row()
}

fn summary_text(
    summary: &Summary,
    period: (&str, &str),
    counts: &Counts,
    open: &[OpenHistorySession],
    readable: bool,
    imported: bool,
) -> Result<String, Failure> {
    let time = |value: Option<i64>| value.map_or_else(|| Ok("none".to_owned()), utc);
    let origins = |counts: [u64; 3]| {
        format!(
            "{} (made by the Hub {}, from the source {}, from the source and continued by the Hub {})",
            counts.iter().sum::<u64>(),
            counts[0],
            counts[1],
            counts[2],
        )
    };
    let mut lines = vec![
        format!("Tesatlas Hub history export, format {FORMAT_VERSION}"),
        format!("Period (UTC): from {} up to but not including {}", period.0, period.1),
        format!("First recorded time: {}", time(summary.first_ms)?),
        format!("Last recorded time: {}", time(summary.last_ms)?),
        String::new(),
        format!("Drives: {}", origins(summary.drives)),
        format!("Charges: {}", origins(summary.charges)),
        format!("Positions: {}", counts.positions),
        format!("Charge samples: {}", counts.samples),
        format!("GPX files: {}", counts.gpx),
        format!(
            "Distance: {:.3} km (drives without a figure: {})",
            summary.distance.sum, summary.distance.missing
        ),
        format!(
            "Energy added to the battery: {:.3} kWh (charges without a figure: {})",
            summary.added.sum, summary.added.missing
        ),
        format!(
            "Energy drawn from the charger: {:.3} kWh (charges without a figure: {})",
            summary.used.sum, summary.used.missing
        ),
        "Totals count whole drives and charges, also those that cross the start or end of the period."
            .to_owned(),
        String::new(),
        "Drives and charges:".to_owned(),
    ];
    if imported {
        // No count: the database holds nothing to count them by.
        let at = lines.len() - 2;
        lines.insert(
            at,
            "Not in this folder, and not counted: imported positions of a drive that never closed \
             in the source, and imported parked positions that arrived since the last full import."
                .to_owned(),
        );
    }
    lines.extend(summary.sessions.iter().cloned());
    if !summary.tracks.is_empty() {
        lines.push(String::new());
        lines.push("Drives whose track is NOT wholly in this folder:".to_owned());
        lines.extend(summary.tracks.iter().cloned());
        lines.extend(
            [
                "The Hub's database does not hold those positions. An imported drive's track is",
                "there once the Hub has fetched it from the source; a drive that an import merged",
                "or a repair changed may stay as it is. Keep the source database, or a backup of",
                "the Hub, for as long as you want these tracks.",
            ]
            .map(str::to_owned),
        );
    }
    if !open.is_empty() || !readable {
        lines.push(String::new());
        lines.push("Still open, NOT exported:".to_owned());
        for session in open {
            let started = time(session.start_ms)?;
            let held = match session.held_rows {
                1 => "1 stored reading".to_owned(),
                rows => format!("{rows} stored readings"),
            };
            lines.push(match (session.kind, session.id) {
                (OpenHistoryKind::Drive, Some(id)) => {
                    format!("drive {id}, started {started}, {held} not exported")
                }
                (OpenHistoryKind::Charge, Some(id)) => {
                    format!("charge {id}, started {started}, {held} not exported")
                }
                _ => format!("a charge reading held until the next one, from {started}"),
            });
        }
        if !readable {
            lines.push(
                "The record of this car's open sessions cannot be read, so one may be missing. \
                 Run `tesatlas-hub doctor`."
                    .to_owned(),
            );
        }
        lines.extend(
            [
                "",
                "How to close them, then export again into a new folder:",
                "A drive or charge closes by itself when the Hub sees it end.",
                "With collection windows, run `tesatlas-hub window close`.",
                "With always-on collection, stop the service, set mode = \"windows\" or switch to",
                "history-only, and start it once.",
                "One that was open in the source when a history-only Hub imported it closes with a",
                "later import, after the source has finished it.",
                "A held charge reading is settled by the next reading from the car.",
            ]
            .map(str::to_owned),
        );
    }
    lines.push(String::new());
    Ok(lines.join("\n"))
}

/// Writes the folder. The manifest comes last, under its name only when whole.
fn write_export(
    export: &HistoryExport,
    folder: &mut Folder,
    period: (&str, &str),
    space: &mut Space<'_>,
) -> Result<Counts, Failure> {
    space.check()?;
    let mut files = Vec::new();
    let mut summary = Summary::default();

    let mut drives = Table::create(
        folder,
        "drives.csv",
        DRIVE_COLUMNS,
        &["elevation_coverage", "origin", "track"],
    )?;
    let mut positions = Table::create(folder, "positions.csv", POSITION_COLUMNS, &[])?;
    let mut gpx = 0;
    export.drives(|row| -> Result<(), Failure> {
        let stored = members(&row)?;
        summary.distance.add(stored.get("distance_km"));
        let origin = summary.session("drive", &row, &stored)?;
        let start = stored.get("start_date_ms").and_then(Value::as_i64).ok_or(UNREADABLE)?;
        let track = export.drive_track(row.id)?;
        let (word, line) = match track.state {
            TrackState::Complete => ("complete", None),
            TrackState::PartlyHeld => {
                ("partly held", Some("its track is held only in part, or may be"))
            }
            TrackState::NotHeld => ("not held", Some("none of its track is held")),
        };
        summary.tracks.extend(line.map(|line| format!("drive {}: {line}", row.id)));
        drives.row(stored, &[row.beside[0].as_deref(), Some(origin), Some(word)])?;
        space.row()?;
        files.push(write_track(folder, row.id, start, &track, &mut positions, &mut summary, space)?);
        gpx += 1;
        Ok(())
    })?;
    // The first row of a query comes after its sort, which may have used room.
    let mut sorted = false;
    export.positions_without_a_drive(|row| -> Result<(), Failure> {
        if !std::mem::replace(&mut sorted, true) {
            space.check()?;
        }
        write_position(&mut positions, &mut summary, space, members(&row)?)
    })?;

    let mut charges = Table::create(
        folder,
        "charges.csv",
        CHARGE_COLUMNS,
        &["continues_plug_in", "owner_cost_marker", "origin"],
    )?;
    export.charges(|row| -> Result<(), Failure> {
        let stored = members(&row)?;
        summary.added.add(stored.get("charge_energy_added"));
        summary.used.add(stored.get("charge_energy_used_kwh"));
        let origin = summary.session("charge", &row, &stored)?;
        charges.row(stored, &[row.beside[0].as_deref(), row.beside[1].as_deref(), Some(origin)])?;
        space.row()
    })?;

    let mut samples = Table::create(folder, "charge_samples.csv", SAMPLE_COLUMNS, &[])?;
    let mut sorted = false;
    export.charge_samples(|row| -> Result<(), Failure> {
        if !std::mem::replace(&mut sorted, true) {
            space.check()?;
        }
        let stored = members(&row)?;
        summary.seen(&stored, &["timestamp_ms"]);
        samples.row(stored, &[])?;
        space.row()
    })?;

    let (open, readable) = export.open_sessions()?;
    let imported = export.has_imported_history()?;
    let counts = Counts {
        drives: drives.rows,
        charges: charges.rows,
        positions: positions.rows,
        samples: samples.rows,
        gpx,
        open: open.len() as u64,
        open_unreadable: !readable,
        incomplete: summary.tracks.len() as u64,
    };
    for table in [drives, charges, positions, samples] {
        files.push(table.finish()?);
    }
    let mut text = OutputFile::create(folder, "summary.txt")?;
    let report = summary_text(&summary, period, &counts, &open, readable, imported)?;
    text.write_all(report.as_bytes())?;
    files.push(text.finish(None)?);

    let manifest = json!({
        "formatVersion": FORMAT_VERSION,
        "period": {"from": period.0, "to": period.1},
        "openSessionsNotExported": counts.open,
        "drivesWithoutWholeTrack": counts.incomplete,
        "files": files,
    });
    let mut file = OutputFile::create(folder, "manifest.json.partial")?;
    serde_json::to_writer_pretty(&mut file, &manifest)?;
    file.write_all(b"\n")?;
    file.finish(None)?;
    folder.rename("manifest.json.partial", "manifest.json")?;
    fsync(&folder.descriptor).map_err(io::Error::from)?;
    if !folder.is_at_its_path() {
        return Err("the --output folder was moved or replaced during the export".into());
    }
    Ok(counts)
}

fn new_private_folder(output: &Path) -> Result<Folder, Failure> {
    DirBuilder::new().mode(0o700).create(output).map_err(|error| -> Failure {
        if error.kind() == io::ErrorKind::AlreadyExists {
            "the --output folder already exists; name a new one".into()
        } else {
            error.into()
        }
    })?;
    // A link put here since is refused, not followed.
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let opened = open(output, flags, Mode::empty())
        .and_then(|descriptor| fchmod(&descriptor, Mode::RWXU).map(|()| descriptor));
    match opened {
        Ok(descriptor) => Ok(Folder { path: output.to_path_buf(), descriptor, made: Vec::new() }),
        Err(error) => {
            // Removes an empty folder only, never a link or what it names.
            let _ = fs::remove_dir(output);
            Err(io::Error::from(error).into())
        }
    }
}

pub(super) fn run(
    store: &HubStore,
    vehicle_id: Uuid,
    from_ms: i64,
    to_ms: i64,
    output: &Path,
    terminal: &mut dyn Write,
) -> Result<(), Failure> {
    let data = store.database_path().parent().unwrap_or_else(|| Path::new("."));
    let mut free = || Some(available_bytes(output)?.min(available_bytes(data)?));
    run_with_space(store, vehicle_id, (from_ms, to_ms), output, terminal, &mut free)
}

/// [`run`] with the free space given by `free`.
fn run_with_space(
    store: &HubStore,
    vehicle_id: Uuid,
    (from_ms, to_ms): (i64, i64),
    output: &Path,
    terminal: &mut dyn Write,
    free: &mut dyn FnMut() -> Option<u64>,
) -> Result<(), Failure> {
    if from_ms >= to_ms {
        return Err("--from must be before --to".into());
    }
    let (from, to) = (utc(from_ms)?, utc(to_ms)?);
    let export = store.open_history_export(vehicle_id, from_ms, to_ms)?;
    let mut folder = new_private_folder(output)?;
    let written = write_export(&export, &mut folder, (&from, &to), &mut Space { free, rows: 0 });
    // The read transaction ends before anything is removed or reported.
    drop(export);
    let counts = match written {
        Ok(counts) => counts,
        Err(error) => {
            folder.remove();
            return Err(error);
        }
    };
    let sessions_missing = counts.open > 0 || counts.open_unreadable;
    writeln!(
        terminal,
        "{}",
        json!({
            "status": if sessions_missing {
                "exported_without_open_sessions"
            } else if counts.incomplete > 0 {
                "exported_with_incomplete_tracks"
            } else {
                "exported"
            },
            "drives": counts.drives,
            "charges": counts.charges,
            "positions": counts.positions,
            "chargeSamples": counts.samples,
            "gpxFiles": counts.gpx,
            "openSessionsNotExported": counts.open,
            "drivesWithoutWholeTrack": counts.incomplete,
        })
    )?;
    let mut problems = Vec::new();
    if counts.open_unreadable {
        problems.push(
            "the record of this car's open sessions cannot be read, so a session may be missing"
                .to_owned(),
        );
    } else if counts.open == 1 {
        problems.push("1 session is still open and was not exported".to_owned());
    } else if counts.open > 1 {
        problems.push(format!("{} sessions are still open and were not exported", counts.open));
    }
    match counts.incomplete {
        0 => {}
        1 => problems.push("the track of 1 drive is not wholly held".to_owned()),
        drives => problems.push(format!("the tracks of {drives} drives are not wholly held")),
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("{}; the rest is written, see summary.txt", problems.join("; ")).into())
}

#[cfg(test)]
#[path = "history_export_tests.rs"]
mod tests;
