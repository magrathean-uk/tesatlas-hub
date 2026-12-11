-- normal_day: one car, an ordinary day of four drives, a DC and a home charge.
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
-- Drive 1102 (car 101): 2026-12-01 12:00:00 to 2026-12-01 12:20:00, 21 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1102, 101, '2026-12-01 12:00:00', '2026-12-01 12:20:00', 115.0, 125.0, 10.0, 20, 96, 72, -21, 6.5, 19.5, 380.00, 366.80, 390.00, 376.80);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-12-01 12:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 20) AS n;
-- Drive 1103 (car 101): 2026-12-01 17:30:00 to 2026-12-01 18:05:00, 36 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1103, 101, '2026-12-01 17:30:00', '2026-12-01 18:05:00', 125.0, 142.5, 17.5, 35, 96, 72, -21, 6.5, 19.5, 380.00, 356.90, 390.00, 366.90);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1103 * 100 + n, 101, 1103, timestamp '2026-12-01 17:30:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 125.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 35) AS n;
-- Drive 1104 (car 101): 2026-12-01 20:00:00 to 2026-12-01 20:10:00, 11 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1104, 101, '2026-12-01 20:00:00', '2026-12-01 20:10:00', 142.5, 147.5, 5.0, 10, 96, 72, -21, 6.5, 19.5, 380.00, 373.40, 390.00, 383.40);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1104 * 100 + n, 101, 1104, timestamp '2026-12-01 20:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 142.5 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 10) AS n;
-- Charging process 1201 (car 101): 2026-12-01 12:25:00 to 2026-12-01 12:55:00, 7 samples 5 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1201, 101, 110220, NULL, NULL, '2026-12-01 12:25:00', '2026-12-01 12:55:00', 21.00, 22.68, 40, 68, 30, 200.00, 326.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-12-01 12:25:00' + n * interval '5 minutes', 40 + n, 39 + n,
       n * 3.500, 120, 400, 300, NULL, 300, 'GB/T', true, 'Fixture DC',
       'Fixture CCS', 200.0 + n * 21.00, 195.0 + n * 21.00, 6.0
FROM generate_series(0, 6) AS n;
-- Charging process 1202 (car 101): 2026-12-01 21:00:00 to 2026-12-01 23:30:00, 16 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1202, 101, 110410, NULL, NULL, '2026-12-01 21:00:00', '2026-12-01 23:30:00', 30.00, 32.40, 40, 80, 150, 200.00, 380.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1202 * 100 + n, 1202, timestamp '2026-12-01 21:00:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 2.000, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 12.00, 195.0 + n * 12.00, 6.0
FROM generate_series(0, 15) AS n;
INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
    (3101, 101, 'asleep', '2026-11-30 23:00:00', '2026-12-01 07:25:00'),
    (3102, 101, 'online', '2026-12-01 07:25:00', NULL);
INSERT INTO public.updates (id, car_id, start_date, end_date, version) VALUES
    (4101, 101, '2026-11-28 02:00:00', '2026-11-28 02:40:00', '2026.44.25.1 fixture');
