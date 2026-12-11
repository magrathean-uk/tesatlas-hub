-- open_drive step 1: drive 1102 closes at 12:20 and charging process 1201 opens at 12:25.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-12-01 12:00:00' + n * interval '1 minute',
       -38.000 - n * 0.001, -15.000 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6
FROM generate_series(11, 20) AS n;
UPDATE public.drives SET end_date = '2026-12-01 12:20:00', end_km = 125.0, distance = 10.0, duration_min = 20,
    end_rated_range_km = 366.80, end_ideal_range_km = 376.80
WHERE id = 1102;
-- Charging process 1201 (car 101): 2026-12-01 12:25:00, still open, 3 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1201, 101, 110220, NULL, NULL, '2026-12-01 12:25:00', NULL, NULL, NULL, 40, NULL, NULL, NULL, NULL, NULL, NULL);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-12-01 12:25:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.500, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 9.00, 195.0 + n * 9.00, 6.0
FROM generate_series(0, 2) AS n;
