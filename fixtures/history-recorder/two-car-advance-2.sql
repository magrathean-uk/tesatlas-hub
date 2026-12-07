-- The recorder moves on again: one more completed drive and charge per car.
-- Run as the fixture owner, after two-car-advance.sql:
--   psql -X -v ON_ERROR_STOP=1 -f two-car-advance-2.sql
-- Afterwards car 101 has completed drives 1101 to 1103 and charges 1201 to 1203;
-- car 202 changes the same way but must stay out of the Hub.
BEGIN;
DO $fixture$
BEGIN
    IF current_database() <> 'recorder' OR current_user <> 'fixture_owner' THEN
        RAISE EXCEPTION 'run this seed only in the disposable fixture database';
    END IF;
END
$fixture$;

INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min)
VALUES
    (1103, 101, '2026-12-01 14:10:00', '2026-12-01 14:30:00', 128.0, 141.0, 13.0, 20),
    (2103, 202, '2026-12-01 14:11:00', '2026-12-01 14:31:00', 228.0, 241.0, 13.0, 20);

INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (1305, 101, 1103, '2026-12-01 14:10:00', -38.027000, -15.004000, 128.0),
    (1306, 101, 1103, '2026-12-01 14:30:00', -38.030000, -15.005000, 141.0),
    (2305, 202, 2103, '2026-12-01 14:11:00', -38.026000, -15.005000, 228.0),
    (2306, 202, 2103, '2026-12-01 14:31:00', -38.029000, -15.006000, 241.0);

UPDATE public.drives SET
    start_position_id = CASE id WHEN 1103 THEN 1305 ELSE 2305 END,
    end_position_id = CASE id WHEN 1103 THEN 1306 ELSE 2306 END
WHERE id IN (1103, 2103);

INSERT INTO public.charging_processes
    (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
VALUES
    (1203, 101, 1306, '2026-12-01 14:35:00', '2026-12-01 15:35:00', 3.5, 60),
    (2203, 202, 2306, '2026-12-01 14:36:00', '2026-12-01 15:36:00', 4.5, 60);

INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
VALUES
    (1405, 1203, '2026-12-01 14:35:00', 50, 0.0, 5, 200.0),
    (1406, 1203, '2026-12-01 15:35:00', 57, 3.5, 0, 226.0),
    (2405, 2203, '2026-12-01 14:36:00', 45, 0.0, 6, 180.0),
    (2406, 2203, '2026-12-01 15:36:00', 55, 4.5, 0, 220.0);
COMMIT;
