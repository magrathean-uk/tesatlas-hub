-- broken_drive_192_day: drive 1101 started on 23 May 2026 and was only closed on 1 December, 192 days later (too long for duration_min); ordinary drives and a charge lie inside its span.
-- Synthetic data only: no real vehicle, place, address, account or token.
-- Drive 1101: six positions on 23 May, four on 1 December.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, start_rated_range_km, end_rated_range_km)
VALUES (1101, 101, '2026-05-23 08:00:00', '2026-12-01 08:09:00', 1000.0, 9804.5, 8804.5, NULL, 90, 60, -15, 400.00, 310.00);
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, speed, battery_level)
SELECT 1101 * 100 + n, 101, 1101, timestamp '2026-05-23 08:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 1000.0 + n * 0.5, 50, 90
FROM generate_series(0, 5) AS n;
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, speed, battery_level)
SELECT 1101 * 100 + 6 + n, 101, 1101, timestamp '2026-12-01 08:06:00' + n * interval '1 minute',
       -38.100 - n * 0.001, -15.100 + n * 0.001, 9803.0 + n * 0.5, 40, 61
FROM generate_series(0, 3) AS n;
-- Drive 1102 (car 101): 2026-08-10 09:00:00 to 2026-08-10 09:20:00, 21 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1102, 101, '2026-08-10 09:00:00', '2026-08-10 09:20:00', 4000.0, 4010.0, 10.0, 20, 96, 72, -21, 6.5, 19.5, 380.00, 366.80, 390.00, 376.80);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-08-10 09:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 4000.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 20) AS n;
-- Drive 1103 (car 101): 2026-11-15 14:00:00 to 2026-11-15 14:25:00, 26 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1103, 101, '2026-11-15 14:00:00', '2026-11-15 14:25:00', 9500.0, 9512.5, 12.5, 25, 96, 72, -21, 6.5, 19.5, 380.00, 363.50, 390.00, 373.50);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1103 * 100 + n, 101, 1103, timestamp '2026-11-15 14:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 9500.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 25) AS n;
-- Charging process 1201 (car 101): 2026-11-15 14:40:00 to 2026-11-15 15:40:00, 7 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1201, 101, 110325, NULL, NULL, '2026-11-15 14:40:00', '2026-11-15 15:40:00', 10.00, 10.80, 40, 53, 60, 200.00, 260.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-11-15 14:40:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.667, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 10.00, 195.0 + n * 10.00, 6.0
FROM generate_series(0, 6) AS n;
-- Drive 1104 (car 101): 2026-12-01 12:00:00 to 2026-12-01 12:15:00, 16 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1104, 101, '2026-12-01 12:00:00', '2026-12-01 12:15:00', 9804.5, 9812.0, 7.5, 15, 96, 72, -21, 6.5, 19.5, 380.00, 370.10, 390.00, 380.10);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1104 * 100 + n, 101, 1104, timestamp '2026-12-01 12:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 9804.5 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 15) AS n;
