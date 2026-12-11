-- manual_trip: an ordinary drive, then a trip the owner entered by hand: start and end positions only, no speed, power, range or temperature figures.
-- Synthetic data only: no real vehicle, place, address, account or token.
-- Drive 1101 (car 101): 2026-12-01 07:30:00 to 2026-12-01 08:00:00, 31 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1101, 101, '2026-12-01 07:30:00', '2026-12-01 08:00:00', 100.0, 115.0, 15.0, 30, 96, 72, -21, 6.5, 19.5, 380.00, 360.20, 390.00, 370.20);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1101 * 100 + n, 101, 1101, timestamp '2026-12-01 07:30:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 100.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 30) AS n;
INSERT INTO public.addresses (id, display_name, name, inserted_at, updated_at)
VALUES (503, 'Fixture manual stop', 'Manual stop', '2026-12-01', '2026-12-01');
-- Drive 1102: entered by hand, 10:00 to 10:45, two positions.
INSERT INTO public.drives (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, end_address_id)
VALUES (1102, 101, '2026-12-01 10:00:00', '2026-12-01 10:45:00', 115.0, 145.2, 30.2, 45, 503);
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (110200, 101, 1102, '2026-12-01 10:00:00', -38.030000, -14.970000, 115.0),
    (110201, 101, 1102, '2026-12-01 10:45:00', -38.210000, -14.810000, 145.2);
