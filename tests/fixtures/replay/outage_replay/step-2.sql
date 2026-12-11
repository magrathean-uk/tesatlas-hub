-- outage_replay step 2: recording goes on as normal.
-- Synthetic data only: no real vehicle, place, address, account or token.
-- Drive 1104 (car 101): 2026-12-01 20:00:00 to 2026-12-01 20:15:00, 16 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1104, 101, '2026-12-01 20:00:00', '2026-12-01 20:15:00', 140.0, 147.5, 7.5, 15, 96, 72, -21, 6.5, 19.5, 380.00, 370.10, 390.00, 380.10);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1104 * 100 + n, 101, 1104, timestamp '2026-12-01 20:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 140.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 15) AS n;
