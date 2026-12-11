-- two_cars: cars 101 and 202 drive and charge at overlapping times; each has an open drive.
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
-- Charging process 1201 (car 101): 2026-12-01 08:05:00 to 2026-12-01 09:05:00, 7 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1201, 101, 110130, NULL, NULL, '2026-12-01 08:05:00', '2026-12-01 09:05:00', 8.00, 8.64, 40, 51, 60, 200.00, 248.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-12-01 08:05:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.333, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 8.00, 195.0 + n * 8.00, 6.0
FROM generate_series(0, 6) AS n;
-- Drive 1102 (car 101): 2026-12-01 12:10:00, still open, 7 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1102, 101, '2026-12-01 12:10:00', NULL, 115.0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 380.00, NULL, 390.00, NULL);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-12-01 12:10:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 6) AS n;
-- Drive 2101 (car 202): 2026-12-01 07:31:00 to 2026-12-01 07:59:00, 29 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (2101, 202, '2026-12-01 07:31:00', '2026-12-01 07:59:00', 200.0, 214.0, 14.0, 28, 96, 72, -21, 6.5, 19.5, 380.00, 361.52, 390.00, 371.52);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 2101 * 100 + n, 202, 2101, timestamp '2026-12-01 07:31:00' + n * interval '1 minute',
       -38.200 - n * 0.001, -15.200 + n * 0.001, 120 + n, 64, 18, 200.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 28) AS n;
-- Charging process 2201 (car 202): 2026-12-01 08:06:00 to 2026-12-01 09:06:00, 7 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (2201, 202, 210128, NULL, NULL, '2026-12-01 08:06:00', '2026-12-01 09:06:00', 9.00, 9.72, 40, 52, 60, 200.00, 254.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 2201 * 100 + n, 2201, timestamp '2026-12-01 08:06:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.500, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 9.00, 195.0 + n * 9.00, 6.0
FROM generate_series(0, 6) AS n;
-- Drive 2102 (car 202): 2026-12-01 12:11:00, still open, 7 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (2102, 202, '2026-12-01 12:11:00', NULL, 214.0, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 380.00, NULL, 390.00, NULL);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 2102 * 100 + n, 202, 2102, timestamp '2026-12-01 12:11:00' + n * interval '1 minute',
       -38.200 - n * 0.001, -15.200 + n * 0.001, 120 + n, 64, 18, 214.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 6) AS n;
INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
    (3101, 101, 'asleep', '2026-11-30 23:00:00', '2026-12-01 07:25:00'),
    (3102, 101, 'online', '2026-12-01 07:25:00', NULL);
INSERT INTO public.updates (id, car_id, start_date, end_date, version) VALUES
    (4101, 101, '2026-11-28 02:00:00', '2026-11-28 02:40:00', '2026.44.25.1 fixture');
INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
    (3201, 202, 'offline', '2026-11-30 22:00:00', '2026-12-01 07:20:00'),
    (3202, 202, 'online', '2026-12-01 07:20:00', NULL);
INSERT INTO public.updates (id, car_id, start_date, end_date, version) VALUES
    (4201, 202, '2026-11-29 03:00:00', '2026-11-29 03:35:00', '2026.44.25.1 fixture');
