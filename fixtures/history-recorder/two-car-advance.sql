-- The recorder moves on: both open drives close and each car gets a new charge.
-- Run as the fixture owner while the Hub is running or stopped:
--   psql -X -v ON_ERROR_STOP=1 -f two-car-advance.sql
-- Afterwards car 101 has completed drives 1101 and 1102 and charges 1201 and
-- 1202; car 202 changes the same way but must stay out of the Hub.
BEGIN;
DO $fixture$
BEGIN
    IF current_database() <> 'recorder' OR current_user <> 'fixture_owner' THEN
        RAISE EXCEPTION 'run this seed only in the disposable fixture database';
    END IF;
END
$fixture$;

INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (1304, 101, 1102, '2026-12-01 12:22:00', -38.026000, -15.004000, 128.0),
    (2304, 202, 2102, '2026-12-01 12:23:00', -38.025000, -15.005000, 228.0);

UPDATE public.drives SET
    end_date = CASE id WHEN 1102 THEN TIMESTAMP '2026-12-01 12:22:00'
                                   ELSE TIMESTAMP '2026-12-01 12:23:00' END,
    end_position_id = CASE id WHEN 1102 THEN 1304 ELSE 2304 END,
    end_km = start_km + 8.0,
    distance = 8.0,
    duration_min = 12
WHERE (id, car_id) IN ((1102, 101), (2102, 202)) AND end_date IS NULL;

INSERT INTO public.charging_processes
    (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
VALUES
    (1202, 101, 1304, '2026-12-01 12:24:00', '2026-12-01 13:24:00', 4.5, 60),
    (2202, 202, 2304, '2026-12-01 12:25:00', '2026-12-01 13:25:00', 5.5, 60);

INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
VALUES
    (1403, 1202, '2026-12-01 12:24:00', 47, 0.0, 5, 188.0),
    (1404, 1202, '2026-12-01 13:24:00', 55, 4.5, 0, 220.0),
    (2403, 2202, '2026-12-01 12:25:00', 42, 0.0, 6, 168.0),
    (2404, 2202, '2026-12-01 13:25:00', 52, 5.5, 0, 208.0);
COMMIT;
