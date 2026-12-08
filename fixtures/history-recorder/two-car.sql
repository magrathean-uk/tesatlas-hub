-- Synthetic two-car recorder data. Every value is fabricated: no real vehicle,
-- place, address, account or token. Run after schema.sql, as the fixture owner,
-- in the disposable database `recorder`:
--   psql -X -v ON_ERROR_STOP=1 -f two-car.sql
--
-- Car 101 is the car the Hub is asked to import; car 202 is a second car that
-- the import must never carry. Their drives and charges overlap in time.
--   car 101: completed drive 1101 and charge 1201; drive 1102 is still open.
--   car 202: completed drive 2101 and charge 2201; drive 2102 is still open.
-- two-car-advance.sql then closes both open drives and adds charges 1202 and 2202.
BEGIN;
DO $fixture$
BEGIN
    IF current_database() <> 'recorder' OR current_user <> 'fixture_owner' THEN
        RAISE EXCEPTION 'run this seed only in the disposable fixture database';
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
VALUES
    (101, 21, 15, false, false, false, true, false),
    (202, 21, 15, false, false, false, true, false);

INSERT INTO public.cars
    (id, eid, vid, model, efficiency, inserted_at, updated_at,
     vin, name, trim_badging, settings_id, exterior_color,
     spoiler_type, wheel_type, display_priority, marketing_name)
VALUES
    (101, 10101, 20101, '3', 0.15, '2026-12-01', '2026-12-01',
     'TEST0000X00000101', 'Fixture 101', 'LR', 101, 'white', 'none', 'fixture-wheel', 1, 'Fixture 3'),
    (202, 10202, 20202, '3', 0.15, '2026-12-01', '2026-12-01',
     'TEST0000X00000202', 'Fixture 202', 'LR', 202, 'white', 'none', 'fixture-wheel', 2, 'Fixture 3');

INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES
    (1101, 101, '2026-12-01 10:10:00', 100.0),
    (1102, 101, '2026-12-01 12:10:00', 120.0),
    (2101, 202, '2026-12-01 10:11:00', 200.0),
    (2102, 202, '2026-12-01 12:11:00', 220.0);

INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (1301, 101, 1101, '2026-12-01 10:10:00', -38.012000, -15.003000, 100.0),
    (1302, 101, 1101, '2026-12-01 10:30:00', -38.015000, -15.004000, 115.0),
    (1303, 101, 1102, '2026-12-01 12:10:00', -38.021000, -15.003000, 120.0),
    (2301, 202, 2101, '2026-12-01 10:11:00', -38.011000, -15.005000, 200.0),
    (2302, 202, 2101, '2026-12-01 10:31:00', -38.014000, -15.006000, 215.0),
    (2303, 202, 2102, '2026-12-01 12:11:00', -38.020000, -15.004000, 220.0);

UPDATE public.drives
SET start_position_id = position.id
FROM public.positions AS position
WHERE position.drive_id = drives.id AND position.date = drives.start_date;

UPDATE public.drives AS drive
SET end_date = position.date, end_position_id = position.id,
    end_km = position.odometer, distance = 15.0, duration_min = 20
FROM public.positions AS position
WHERE (drive.id, position.id) IN ((1101, 1302), (2101, 2302));

INSERT INTO public.charging_processes
    (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
VALUES
    (1201, 101, 1302, '2026-12-01 10:35:00', '2026-12-01 11:35:00', 6.0, 60),
    (2201, 202, 2302, '2026-12-01 10:36:00', '2026-12-01 11:36:00', 7.0, 60);

INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
VALUES
    (1401, 1201, '2026-12-01 10:35:00', 42, 0.0, 6, 168.0),
    (1402, 1201, '2026-12-01 11:35:00', 53, 6.0, 0, 212.0),
    (2401, 2201, '2026-12-01 10:36:00', 44, 0.0, 7, 176.0),
    (2402, 2201, '2026-12-01 11:36:00', 57, 7.0, 0, 228.0);


-- A table the reader must never see: the denial sentinel for the reader role.
CREATE SCHEMA IF NOT EXISTS private;
CREATE TABLE private.tokens (id integer PRIMARY KEY, fixture_value text NOT NULL);
INSERT INTO private.tokens VALUES (1, 'synthetic-access-denial-sentinel');
REVOKE ALL ON SCHEMA private FROM PUBLIC;
REVOKE ALL ON private.tokens FROM PUBLIC;
COMMIT;
