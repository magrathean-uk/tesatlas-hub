-- open_drive: a closed drive, then drive 1102 still open with ten minutes of positions.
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
-- Drive 1102 (car 101): 2026-12-01 12:00:00, still open, 11 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1102, 101, '2026-12-01 12:00:00', NULL, 115.0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 380.00, NULL, 390.00, NULL);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-12-01 12:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 10) AS n;
