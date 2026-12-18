-- Synthetic input for the two native_complete_corpus PostgreSQL tests.
-- Run after schema.sql on an empty disposable recorder, as fixture_owner.
-- Drive 1101 closes with two positions. Drive 1102 is still open with one.
BEGIN;
DO $fixture$
BEGIN
    IF current_database() <> 'recorder' OR current_user <> 'fixture_owner'
       OR EXISTS (SELECT 1 FROM public.cars) THEN
        RAISE EXCEPTION 'run only in the empty disposable fixture database';
    END IF;
END
$fixture$;

INSERT INTO public.settings
    (id, inserted_at, updated_at, unit_of_length, unit_of_temperature, preferred_range,
     base_url, grafana_url, language, unit_of_pressure, theme_mode)
VALUES
    (100, '2026-12-01', '2026-12-01', 'km', 'C', 'rated', NULL, NULL, 'en', 'bar', 'system');
INSERT INTO public.car_settings
    (id, suspend_min, suspend_after_idle_min, req_not_unlocked, free_supercharging,
     use_streaming_api, enabled, lfp_battery)
VALUES (101, 21, 15, false, false, false, true, false);
INSERT INTO public.cars
    (id, eid, vid, model, efficiency, inserted_at, updated_at, vin, name, trim_badging,
     settings_id, exterior_color, spoiler_type, wheel_type, display_priority, marketing_name)
VALUES
    (1, 10101, 20101, '3', 0.15, '2026-12-01', '2026-12-01', 'TEST0000X00000101',
     'Fixture 1', 'LR', 101, 'white', 'none', 'fixture-wheel', 1, 'Fixture 3');
INSERT INTO public.states (id, car_id, state, start_date, end_date)
VALUES (301, 1, 'online', '2026-12-01 10:00:00.000750', '2026-12-01 12:00:00.999999');
INSERT INTO public.updates (id, car_id, version, start_date, end_date)
VALUES (401, 1, '2026.1', '2026-12-01 09:00:00.000501', '2026-12-01 09:30:00.999999');
INSERT INTO public.addresses (id, display_name, latitude, longitude, inserted_at, updated_at)
VALUES
    (601, 'Test stop', -38.012, -15.003, '2026-12-01', '2026-12-01'),
    (602, 'Second stop', -38.015, -15.004, '2026-12-01', '2026-12-01');
INSERT INTO public.geofences (id, name, latitude, longitude, radius, billing_type, inserted_at, updated_at)
VALUES (701, 'Test fence', -38.012, -15.003, 100, 'per_kwh', '2026-12-01', '2026-12-01');
INSERT INTO public.drives (id, car_id, start_date, start_km, start_position_id)
VALUES
    (1101, 1, '2026-12-01 10:10', 100.0, 1301),
    (1102, 1, '2026-12-01 12:10', 120.0, 1303);
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
VALUES
    (1301, 1, 1101, '2026-12-01 10:10', -38.012, -15.003, 100.0),
    (1302, 1, 1101, '2026-12-01 10:30', -38.015, -15.004, 115.0),
    (1303, 1, 1102, '2026-12-01 12:10', -38.021, -15.003, 120.0);
UPDATE public.drives
SET end_date = '2026-12-01 10:30', end_position_id = 1302, end_km = 115.0,
    distance = 15.0, duration_min = 20, start_address_id = 601, end_address_id = 602,
    start_geofence_id = 701, end_geofence_id = 701
WHERE id = 1101;
INSERT INTO public.charging_processes
    (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min, address_id, geofence_id)
VALUES (1201, 1, 1302, '2026-12-01 10:35', '2026-12-01 11:35', 6.0, 60, 601, 701);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
VALUES (1401, 1201, '2026-12-01 10:35', 42, 0.0, 6, 168.0);
COMMIT;
