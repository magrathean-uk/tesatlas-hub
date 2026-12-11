-- open_drive step 2: charging process 1201 closes at 13:25.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_type, ideal_battery_range_km, rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-12-01 12:25:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.5, 11, 230, 16, 3, 16, 'IEC', false, '<invalid>', 200.0 + n * 9.0, 195.0 + n * 9.0, 6.0
FROM generate_series(3, 6) AS n;
UPDATE public.charging_processes SET end_date = '2026-12-01 13:25:00', charge_energy_added = 9.00,
    charge_energy_used = 9.72, end_battery_level = 52, duration_min = 60, end_rated_range_km = 254.00,
    outside_temp_avg = 6.0
WHERE id = 1201;
