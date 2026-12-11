-- outage_replay step 1: the outage is replayed: newer ids with dates before the newest rows.
-- Synthetic data only: no real vehicle, place, address, account or token.
-- Drive 1103 (car 101): 2026-12-01 12:00:00 to 2026-12-01 12:25:00, 26 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1103, 101, '2026-12-01 12:00:00', '2026-12-01 12:25:00', 115.0, 127.5, 12.5, 25, 96, 72, -21, 6.5, 19.5, 380.00, 363.50, 390.00, 373.50);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1103 * 100 + n, 101, 1103, timestamp '2026-12-01 12:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 25) AS n;
-- Charging process 1202 (car 101): 2026-12-01 12:30:00 to 2026-12-01 13:10:00, 5 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1202, 101, 110325, NULL, NULL, '2026-12-01 12:30:00', '2026-12-01 13:10:00', 7.00, 7.56, 40, 49, 40, 200.00, 242.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1202 * 100 + n, 1202, timestamp '2026-12-01 12:30:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.750, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 10.50, 195.0 + n * 10.50, 6.0
FROM generate_series(0, 4) AS n;
