-- Optional scale data: 1,040 complete drives and 124,800 positions per synthetic car
-- (125,849 rows with the two-car baseline), generated in the database, so this
-- file stays tiny. Run after two-car.sql as the fixture owner:
--   psql -X -v ON_ERROR_STOP=1 -f scale.sql
-- With `-v sparse=yes` it keeps 79 of the drives per car (9,480 positions): every
-- twentieth, the ones around drive 500 and the last twenty. The IDs, the dates and the
-- length of the history stay the same, and an import takes a tenth of the time.
\if :{?sparse}
\else
\set sparse no
\endif
BEGIN;
DO $fixture$
BEGIN
    IF current_database() <> 'recorder' OR current_user <> 'fixture_owner' THEN
        RAISE EXCEPTION 'run this seed only in the disposable fixture database';
    END IF;
END
$fixture$;

WITH synthetic_drives AS (
    SELECT car_id, journey, car_id * 10000 + journey AS drive_id,
           timestamp '2024-12-01 08:00:00' + journey * interval '12 hours' AS start_date,
           journey * 20.0 AS start_km
    FROM (VALUES (101), (202)) AS car(car_id)
    CROSS JOIN generate_series(1, 1040) AS journey(journey)
    WHERE :'sparse' = 'no' OR journey % 20 = 0 OR journey BETWEEN 496 AND 504 OR journey > 1020
)
INSERT INTO public.drives (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min)
SELECT drive_id, car_id, start_date, start_date + interval '1190 seconds',
       start_km, start_km + 12, 12, 20
FROM synthetic_drives;

INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
SELECT drive.id * 120 + point.number, drive.car_id, drive.id,
       drive.start_date + point.number * interval '10 seconds',
       -38.012 + point.number * 0.00001, -15.003 - point.number * 0.00001,
       drive.start_km + point.number * 12.0 / 119
FROM public.drives AS drive
CROSS JOIN generate_series(0, 119) AS point(number)
WHERE drive.id >= 1010001;

UPDATE public.drives
SET start_position_id = id * 120, end_position_id = id * 120 + 119
WHERE drives.id >= 1010001;
COMMIT;
