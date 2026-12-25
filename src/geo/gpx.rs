// SPDX-License-Identifier: AGPL-3.0-only

//! Bounded GPX 1.1 drive export.

use std::io::{self, Write};

use thiserror::Error;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    db::{HubStore, StoreError, history_export::TrackState},
    hub_pack::ProjectionPosition,
};

#[derive(Debug, Error)]
pub enum GpxError {
    #[error("drive {0} was not found")]
    DriveNotFound(i64),
    #[error(
        "the Hub's database holds no positions of drive {0}, so no GPX is written; the track of \
         an imported drive is not there until the Hub has fetched it from the source"
    )]
    TrackNotHeld(i64),
    #[error(
        "only part of the track of drive {0} is held, or may be; what was written to standard \
         output is not known to be the whole drive"
    )]
    TrackPartlyHeld(i64),
    #[error("a stored position cannot be read")]
    UnreadablePosition,
    #[error("drive timestamp is outside the GPX date range")]
    InvalidTimestamp,
    #[error("cannot format GPX timestamp")]
    FormatTimestamp(#[source] time::error::Format),
    #[error("cannot access drive history")]
    Store(#[from] StoreError),
    #[error("cannot write GPX")]
    Io(#[from] io::Error),
}

/// Writes one drive. Nothing is written for a drive whose track is not held;
/// one held in part is written and then reported as an error.
pub fn export_drive_gpx<W: Write>(
    store: &HubStore,
    vehicle_id: Uuid,
    drive_id: i64,
    writer: &mut W,
) -> Result<(), GpxError> {
    let drive = store
        .materialised_drive_for_vehicle(vehicle_id, drive_id)?
        .ok_or(GpxError::DriveNotFound(drive_id))?;
    // The period does not matter to one drive's track. The read transaction
    // ends before anything is written.
    let track = store.open_history_export(vehicle_id, 0, 0)?.drive_track(drive_id)?;
    if track.state == TrackState::NotHeld {
        return Err(GpxError::TrackNotHeld(drive_id));
    }
    write_gpx_start(writer, drive.start_date_ms)?;
    for point in &track.points {
        let position: ProjectionPosition =
            serde_json::from_str(&point.json).map_err(|_| GpxError::UnreadablePosition)?;
        write_gpx_point(writer, &position)?;
    }
    write_gpx_end(writer)?;
    if track.state == TrackState::PartlyHeld {
        writer.flush()?;
        return Err(GpxError::TrackPartlyHeld(drive_id));
    }
    Ok(())
}

/// The document up to its first point: one track of one segment, named with the
/// time the drive started. [`write_gpx_point`] follows for each position in time
/// order, and [`write_gpx_end`] closes it.
pub fn write_gpx_start<W: Write>(writer: &mut W, start_ms: i64) -> Result<(), GpxError> {
    let name = timestamp(start_ms)?;
    writeln!(writer, "<?xml version=\"1.0\"?>")?;
    writeln!(
        writer,
        "<gpx xmlns=\"http://www.topografix.com/GPX/1/1\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"1.1\" creator=\"Tesatlas Hub\" xsi:schemaLocation=\"http://www.topografix.com/GPX/1/1 http://www.topografix.com/GPX/1/1/gpx.xsd\">"
    )?;
    writeln!(writer, "  <trk>")?;
    writeln!(writer, "    <name>{name}</name>")?;
    writeln!(writer, "    <trkseg>")?;
    Ok(())
}

pub fn write_gpx_end<W: Write>(writer: &mut W) -> Result<(), GpxError> {
    writeln!(writer, "    </trkseg>")?;
    writeln!(writer, "  </trk>")?;
    writeln!(writer, "</gpx>")?;
    Ok(())
}

pub fn write_gpx_point<W: Write>(writer: &mut W, position: &ProjectionPosition) -> Result<(), GpxError> {
    // GPX 1.1 excludes the positive representation of the antimeridian.
    let longitude = if position.longitude == 180.0 {
        -180.0
    } else {
        position.longitude
    };
    writeln!(
        writer,
        "      <trkpt lat=\"{}\" lon=\"{}\">",
        position.latitude, longitude
    )?;
    if let Some(elevation) = position.elevation {
        writeln!(writer, "        <ele>{elevation}</ele>")?;
    }
    writeln!(
        writer,
        "        <time>{}</time>",
        timestamp(position.date_ms)?
    )?;
    writeln!(writer, "      </trkpt>")?;
    Ok(())
}

fn timestamp(epoch_ms: i64) -> Result<String, GpxError> {
    let nanos = i128::from(epoch_ms)
        .checked_mul(1_000_000)
        .ok_or(GpxError::InvalidTimestamp)?;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .map_err(|_| GpxError::InvalidTimestamp)?
        .format(&Rfc3339)
        .map_err(GpxError::FormatTimestamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(id: i64, elevation: Option<i64>) -> ProjectionPosition {
        ProjectionPosition {
            id,
            drive_id: Some(7),
            car_id: 1,
            date_ms: 1_700_000_000_000 + id,
            latitude: 47.5,
            longitude: 19.0,
            speed: None,
            power: None,
            battery_level: None,
            usable_battery_level: None,
            elevation,
            odometer: None,
            ideal_battery_range_km: None,
            est_battery_range_km: None,
            rated_battery_range_km: None,
            fan_status: None,
            driver_temp_setting: None,
            passenger_temp_setting: None,
            is_climate_on: None,
            is_rear_defroster_on: None,
            is_front_defroster_on: None,
            inside_temp: None,
            outside_temp: None,
            battery_heater: None,
            battery_heater_on: None,
            battery_heater_no_power: None,
            tpms_pressure_fl: None,
            tpms_pressure_fr: None,
            tpms_pressure_rl: None,
            tpms_pressure_rr: None,
        }
    }

    #[test]
    fn position_xml_uses_negative_antimeridian_longitude() {
        for longitude in [-180.0, 180.0] {
            let mut point = position(0, None);
            point.longitude = longitude;
            let mut output = Vec::new();
            write_gpx_point(&mut output, &point).unwrap();
            let output = String::from_utf8(output).unwrap();
            assert!(output.contains("<trkpt lat=\"47.5\" lon=\"-180\">"));
        }
    }

    #[test]
    fn position_xml_matches_the_source_db_gpx_surface() {
        let mut output = Vec::new();
        write_gpx_point(&mut output, &position(0, Some(123))).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("<trkpt lat=\"47.5\" lon=\"19\">"));
        assert!(output.contains("<ele>123</ele>"));
        assert!(output.contains("<time>2023-11-14T22:13:20Z</time>"));

        let mut output = Vec::new();
        write_gpx_point(&mut output, &position(1, None)).unwrap();
        assert!(!String::from_utf8(output).unwrap().contains("<ele>"));
    }
}
