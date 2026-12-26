// SPDX-License-Identifier: AGPL-3.0-only

// Whether a paired device can fetch a car's newest closed sessions. Recording
// goes on while these stop it: a physical 1.4 head that is refused or damaged,
// a 1.x compatibility lineage that keeps its changes queued because it is full
// or because publications fail, and a car that never got its first 1.x base.
// The answer is read from the store as it is now. The 1.4 head and the 1.x
// history are judged apart, each with its own `hub_metadata` mark per vehicle,
// which holds what is awaited, when its wait began, when it was last looked at
// and what the last publication pass said. A
// publication pass, an import, a failed publication and the running service's
// own look write the marks. They are no part of what a seal, an import or a
// publication writes.
//
// A wait begins when it is first noticed: its mark holds that time, and with no
// mark the start is unknown. No time read back from the store is a start, as a
// session can close, and be sealed, hours after it ended. It ends when a look
// finds the car served. Only observed time counts: when the last look is much
// older or newer than the clock, because the Hub was off or the clock was
// changed, the start moves by that difference. No stored time corrects the
// clock: a discovery dated ahead may stay for days, and must not postpone a
// wait.

use super::*;

/// How long a car may wait before `recording-check` calls its delivery stalled.
/// A publication that did not complete runs again after 1, 2, 4, 8, 16 and then
/// every 30 minutes, so this is past the sixth attempt.
pub const DELIVERY_STALL_LIMIT_MS: i64 = 90 * 60 * 1_000;

/// Followed by the kind, `1.4` or `1.x`, and the vehicle.
const DELIVERY_WAITING_PREFIX: &str = "delivery_waiting:";

const PHYSICAL: &str = "1.4";
const LINEAGE: &str = "1.x";

/// Looks further apart than this, three times the running service's own
/// five-minute look, leave the time between them unobserved.
const LOOK_GAP_MS: u64 = 15 * 60 * 1_000;

/// The head of a car that has no 1.4 head and could not be given one.
const NO_PHYSICAL_HEAD: &str = "1.4:none";

/// Whether a paired device can fetch a car's newest closed sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarDelivery {
    pub fetchable: bool,
    /// A fixed word, `null` while the car can be fetched.
    pub reason: Option<&'static str>,
    /// Since when. `null` while the car can be fetched, and until a wait has
    /// been noticed.
    pub not_since_ms: Option<i64>,
}

impl CarDelivery {
    /// Blocked for longer than the normal retries take.
    pub fn stalled(&self, now_ms: i64) -> bool {
        self.not_since_ms
            .is_some_and(|since| now_ms.saturating_sub(since) > DELIVERY_STALL_LIMIT_MS)
    }
}

const FETCHABLE: CarDelivery = CarDelivery { fetchable: true, reason: None, not_since_ms: None };

/// The reasons a publication pass may leave in a mark.
const PASS_REFUSALS: [&str; 2] = ["plan_restates_import", "head_not_planned"];

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeliveryMark {
    /// What was found blocked. Another name is another wait.
    head: String,
    reason: String,
    since_ms: i64,
    /// The last look that found it.
    seen_ms: i64,
    /// Every look so far found a head that only its lost pack file stopped.
    #[serde(default)]
    file_lost_only: bool,
}

impl DeliveryMark {
    /// Whether `block` is the wait that this mark times. A head that lost a
    /// pack file and nothing else was served again once the file is back.
    fn times(&self, block: &Block) -> bool {
        self.head == block.head && (block.file_lost || !self.file_lost_only)
    }
}

/// What stops one kind of delivery now, as far as the store alone can say.
struct Block {
    /// Begins with its kind.
    head: String,
    reason: &'static str,
    /// A pack file of the head is missing or truncated.
    file_lost: bool,
    /// That file is all that stops the head.
    only_file_lost: bool,
}

fn delivery_waiting_key(kind: &str, vehicle_id: Uuid) -> String {
    format!("{DELIVERY_WAITING_PREFIX}{kind}:{vehicle_id}")
}

fn delivery_mark_in(
    connection: &Connection,
    kind: &str,
    vehicle_id: Uuid,
) -> Result<Option<DeliveryMark>, StoreError> {
    Ok(metadata_value_in(connection, &delivery_waiting_key(kind, vehicle_id))?
        .and_then(|value| serde_json::from_str(&value).ok()))
}

impl HubStore {
    fn is_published(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sync_manifests WHERE vehicle_id = ?1)",
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    /// What stops the 1.4 head of a published car. `served` is what
    /// [`Self::physical_v3_current_head_served`] said.
    fn physical_block(
        &self,
        vehicle_id: Uuid,
        served: Option<bool>,
        mark: Option<&DeliveryMark>,
    ) -> Result<Option<Block>, StoreError> {
        match served {
            Some(false) => {}
            // A car that never had a head, which a pass could not give one.
            None if mark.is_some_and(|mark| mark.head == NO_PHYSICAL_HEAD) => {
                return Ok(Some(Block {
                    head: NO_PHYSICAL_HEAD.to_owned(),
                    reason: "head_not_planned",
                    file_lost: false,
                    only_file_lost: false,
                }));
            }
            _ => return Ok(None),
        }
        // Read without the pack files: one may be what is missing.
        let head = self.stored_physical_v3_head(
            vehicle_id,
            false,
            PhysicalV3AdmissionVisibility::PublicMarker,
        )?;
        let mut block = Block {
            head: format!("{PHYSICAL}:"),
            reason: "head_refused",
            file_lost: false,
            only_file_lost: false,
        };
        if let Some(head) = head {
            let snapshot = head.admission.snapshot_id;
            block.head = format!("{PHYSICAL}:{snapshot}");
            block.file_lost = head.damaged_pack.is_some();
            block.only_file_lost =
                block.file_lost && self.physical_v3_admission_served(vehicle_id, snapshot)?;
        }
        Ok(Some(block))
    }

    /// What stops the 1.x history, or the car's first publication. `failed`
    /// says that a publication just failed.
    fn lineage_block(
        &self,
        vehicle_id: Uuid,
        mark: Option<&DeliveryMark>,
        failed: bool,
    ) -> Result<Option<Block>, StoreError> {
        if !self.is_published(vehicle_id)? {
            if !self.has_closed_sessions(vehicle_id)? {
                return Ok(None);
            }
            return Ok(Some(Block {
                head: format!("{LINEAGE}:unpublished"),
                reason: "not_published",
                file_lost: false,
                only_file_lost: false,
            }));
        }
        let connection = self.open_read_only_connection()?;
        let vehicle = vehicle_id.to_string();
        let flag = |sql: &str| -> Result<bool, StoreError> {
            connection
                .query_row(sql, params![vehicle], |row| row.get(0))
                .map_err(StoreError::Query)
        };
        if !flag("SELECT EXISTS(SELECT 1 FROM sync_mutations WHERE vehicle_id = ?1 AND published = 0)")? {
            return Ok(None);
        }
        let served: Option<String> = connection
            .query_row(
                "SELECT head_digest FROM sync_heads WHERE vehicle_id = ?1",
                params![vehicle],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let served = served.unwrap_or_default();
        let head = format!("{LINEAGE}:{served}");
        let block = |head, reason| {
            Some(Block { head, reason, file_lost: false, only_file_lost: false })
        };
        // The collector asks for a fresh base when the lineage takes no more. A
        // request for an older head was overtaken by a publication.
        if let Some(request) = v2_lineage_rebase_request_in(&connection, vehicle_id)?
            .filter(|request| request.head_digest == served)
        {
            let reason = match request.state {
                V2LineageRebaseState::Requested => "lineage_full",
                V2LineageRebaseState::Refused => "fresh_base_refused",
            };
            return Ok(block(head, reason));
        }
        // A new observation clears the outbox's error, so a mark for this same
        // head still counts: a publication that succeeds moves the head.
        let failing = failed
            || mark.is_some_and(|mark| mark.head == head)
            || flag("SELECT EXISTS(SELECT 1 FROM export_outbox WHERE vehicle_id = ?1 AND last_error IS NOT NULL)")?;
        Ok(if failing { block(head, "publication_failed") } else { None })
    }

    /// Reads only. Of two blocks, the one that has waited longer answers.
    pub fn car_delivery(&self, vehicle_id: Uuid) -> Result<CarDelivery, StoreError> {
        let connection = self.open_read_only_connection()?;
        let physical_mark = delivery_mark_in(&connection, PHYSICAL, vehicle_id)?;
        let lineage_mark = delivery_mark_in(&connection, LINEAGE, vehicle_id)?;
        let physical = if self.is_published(vehicle_id)? {
            let served = self.physical_v3_current_head_served(vehicle_id)?;
            self.physical_block(vehicle_id, served, physical_mark.as_ref())?
        } else {
            None
        };
        let lineage = self.lineage_block(vehicle_id, lineage_mark.as_ref(), false)?;
        let answer = [(physical, physical_mark), (lineage, lineage_mark)]
            .into_iter()
            .filter_map(|(block, mark)| {
                let block = block?;
                let mark = mark.filter(|mark| mark.times(&block));
                let refusal = mark.as_ref().and_then(|mark| {
                    PASS_REFUSALS.into_iter().find(|refusal| *refusal == mark.reason)
                });
                Some(CarDelivery {
                    fetchable: false,
                    reason: Some(
                        refusal.filter(|_| block.head.starts_with(PHYSICAL)).unwrap_or(block.reason),
                    ),
                    not_since_ms: mark.map(|mark| mark.since_ms),
                })
            })
            .min_by_key(|delivery| delivery.not_since_ms.unwrap_or(i64::MAX));
        Ok(answer.unwrap_or(FETCHABLE))
    }

    /// The cars that are in no published list although they have closed
    /// sessions. An import can store a charge that is still open.
    pub fn unpublished_cars_with_sessions(&self) -> Result<Vec<Uuid>, StoreError> {
        self.cars(
            "SELECT vehicle_id FROM vehicles AS v WHERE retired_at_ms IS NULL
               AND NOT EXISTS (SELECT 1 FROM sync_manifests AS m WHERE m.vehicle_id = v.vehicle_id)
               AND (EXISTS (SELECT 1 FROM materialised_drives AS d WHERE d.vehicle_id = v.vehicle_id
                               AND json_extract(d.drive_json, '$.end_date_ms') IS NOT NULL)
                 OR EXISTS (SELECT 1 FROM materialised_charges AS c WHERE c.vehicle_id = v.vehicle_id
                               AND json_extract(c.charge_json, '$.end_date_ms') IS NOT NULL))
             ORDER BY vehicle_id",
        )
    }

    fn cars(&self, sql: &str) -> Result<Vec<Uuid>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let mut statement = connection.prepare(sql).map_err(StoreError::Query)?;
        let cars = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        Ok(cars.iter().filter_map(|car| car.parse().ok()).collect())
    }

    /// Marks each car that is blocked, keeping the time of a wait that goes
    /// on, and unmarks the rest: at the end of a publication pass, and as the
    /// running service's own look. `refusals` are the cars whose head the pass
    /// could not plan, or `None` when no head was planned.
    pub(crate) fn record_delivery_marks(
        &self,
        refusals: Option<&[(Uuid, &'static str)]>,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        let mut outcome = Ok(());
        for vehicle_id in self.cars("SELECT vehicle_id FROM vehicles WHERE retired_at_ms IS NULL")? {
            let refusal = refusals
                .into_iter()
                .flatten()
                .find(|(refused, _)| *refused == vehicle_id)
                .map(|(_, reason)| *reason);
            let planned = refusals.is_some();
            // One car's fault leaves the others noted.
            outcome = outcome.and(self.record_delivery_mark(vehicle_id, refusal, planned, false, Some(now_ms)));
        }
        outcome
    }

    /// [`Self::record_delivery_marks`] at the end of a publication pass. One
    /// that ended in an error before it planned (`completed` is false and there
    /// are no `refusals`) planned no head for any car the Hub records itself:
    /// each of those without a head is noted. It says nothing about a head that
    /// exists, whose reason stays.
    pub(crate) fn record_delivery_marks_after_pass(
        &self,
        refusals: Option<&[(Uuid, &'static str)]>,
        completed: bool,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        let mut outcome = self.record_delivery_marks(refusals, now_ms);
        if refusals.is_none() && !completed {
            for vehicle_id in self.recorder_physical_vehicles()? {
                let noted = self.record_delivery_mark(
                    vehicle_id,
                    Some("head_not_planned"),
                    false,
                    false,
                    Some(now_ms),
                );
                outcome = outcome.and(noted);
            }
        }
        outcome
    }

    /// A publication of this car failed, which runs no pass of its own. Never
    /// part of the failure's result.
    pub(crate) fn note_publication_failure(&self, vehicle_id: Uuid, now_ms: i64) {
        if self.record_delivery_mark(vehicle_id, None, false, true, Some(now_ms)).is_err() {
            tracing::warn!("delivery state was not noted; the next publication notes it");
        }
    }

    /// Ends the waits of a car that can be fetched now. For a publication
    /// outside a pass. Never part of the publication's result.
    pub(crate) fn settle_delivery_mark(&self, vehicle_id: Uuid) {
        if self.record_delivery_mark(vehicle_id, None, false, false, None).is_err() {
            tracing::warn!("delivery state was not noted; the next publication notes it");
        }
    }

    /// Without `now_ms`, only ends waits.
    fn record_delivery_mark(
        &self,
        vehicle_id: Uuid,
        refusal: Option<&'static str>,
        planned: bool,
        failed: bool,
        now_ms: Option<i64>,
    ) -> Result<(), StoreError> {
        let connection = self.open_read_only_connection()?;
        let physical_mark = delivery_mark_in(&connection, PHYSICAL, vehicle_id)?;
        let lineage_mark = delivery_mark_in(&connection, LINEAGE, vehicle_id)?;
        let published = self.is_published(vehicle_id)?;
        let served = if published {
            self.physical_v3_current_head_served(vehicle_id)?
        } else {
            None
        };
        // A car without a head stays marked only while passes refuse it.
        let known = physical_mark
            .as_ref()
            .filter(|mark| !(planned && refusal.is_none() && mark.head == NO_PHYSICAL_HEAD));
        let mut physical = if published {
            self.physical_block(vehicle_id, served, known)?
        } else {
            None
        };
        if physical.is_none()
            && refusal.is_some()
            && published
            && served.is_none()
            && self.has_closed_sessions(vehicle_id)?
        {
            physical = Some(Block {
                head: NO_PHYSICAL_HEAD.to_owned(),
                reason: "head_not_planned",
                file_lost: false,
                only_file_lost: false,
            });
        }
        // Without a plan, `refusal` is only a failed pass's word, which is about
        // a car without a head. It never replaces why a head is not served.
        let refusal = refusal.filter(|_| {
            planned || physical.as_ref().is_some_and(|block| block.head == NO_PHYSICAL_HEAD)
        });
        let lineage = self.lineage_block(vehicle_id, lineage_mark.as_ref(), failed)?;
        for (kind, previous, block, refusal) in [
            (PHYSICAL, physical_mark, physical, refusal),
            (LINEAGE, lineage_mark, lineage, None),
        ] {
            let Some(block) = block else {
                if previous.is_some() {
                    self.open()?
                        .execute(
                            "DELETE FROM hub_metadata WHERE key = ?1",
                            params![delivery_waiting_key(kind, vehicle_id)],
                        )
                        .map_err(StoreError::Query)?;
                }
                continue;
            };
            let Some(now_ms) = now_ms else {
                continue;
            };
            let previous = previous.filter(|mark| mark.times(&block));
            let since_ms = previous.as_ref().map_or(now_ms, |mark| {
                let unseen = now_ms.saturating_sub(mark.seen_ms);
                if unseen.unsigned_abs() > LOOK_GAP_MS {
                    mark.since_ms.saturating_add(unseen)
                } else {
                    mark.since_ms
                }
            });
            let mark = DeliveryMark {
                reason: refusal
                    .map(str::to_owned)
                    .or_else(|| previous.as_ref().map(|mark| mark.reason.clone()))
                    .unwrap_or_else(|| block.reason.to_owned()),
                since_ms,
                seen_ms: now_ms,
                file_lost_only: block.only_file_lost
                    && previous.as_ref().is_none_or(|mark| mark.file_lost_only),
                head: block.head,
            };
            let value = serde_json::to_string(&mark)
                .map_err(|error| StoreError::SyncMutation(format!("delivery mark encoding: {error}")))?;
            put_metadata_in(&self.open()?, &delivery_waiting_key(kind, vehicle_id), &value)?;
        }
        Ok(())
    }

    fn has_closed_sessions(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM materialised_drives WHERE vehicle_id = ?1
                                  AND json_extract(drive_json, '$.end_date_ms') IS NOT NULL)
                     OR EXISTS(SELECT 1 FROM materialised_charges WHERE vehicle_id = ?1
                                  AND json_extract(charge_json, '$.end_date_ms') IS NOT NULL)",
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    /// Whether any device is paired, and neither revoked nor expired.
    pub fn has_paired_device(&self, now_ms: i64) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM paired_devices
                  WHERE revoked_at_ms IS NULL AND expires_at_ms > ?1)",
                params![now_ms],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }
}
