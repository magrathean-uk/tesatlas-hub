-- two_cars step 1: both open drives close and both cars charge again.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
SELECT drive.id * 100 + n, drive.car_id, drive.id, drive.start_date + n * interval '1 minute',
       -38.0 - n * 0.001, -15.0 + n * 0.001, drive.start_km + n * 0.5
FROM public.drives AS drive CROSS JOIN generate_series(7, 12) AS n
WHERE drive.id IN (1102, 2102);
UPDATE public.drives SET end_date = start_date + interval '12 minutes', end_km = start_km + 6.0,
    distance = 6.0, duration_min = 12
WHERE id IN (1102, 2102);
-- Charging process 1202 (car 101): 2026-12-01 12:30:00 to 2026-12-01 13:30:00, 7 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1202, 101, 110212, NULL, NULL, '2026-12-01 12:30:00', '2026-12-01 13:30:00', 5.00, 5.40, 40, 47, 60, 200.00, 230.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1202 * 100 + n, 1202, timestamp '2026-12-01 12:30:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 0.833, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 5.00, 195.0 + n * 5.00, 6.0
FROM generate_series(0, 6) AS n;
-- Charging process 2202 (car 202): 2026-12-01 12:31:00 to 2026-12-01 13:31:00, 7 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (2202, 202, 210212, NULL, NULL, '2026-12-01 12:31:00', '2026-12-01 13:31:00', 6.00, 6.48, 40, 48, 60, 200.00, 236.00, 6.0, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 2202 * 100 + n, 2202, timestamp '2026-12-01 12:31:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.000, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 6.00, 195.0 + n * 6.00, 6.0
FROM generate_series(0, 6) AS n;
