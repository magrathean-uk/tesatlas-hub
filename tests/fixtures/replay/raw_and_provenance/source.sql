-- raw_and_provenance: addresses with geocoder raw JSON, a geofence, the v4.5 terrain queue and an unrelated raw table plus a private schema the reader may not read. No raw value may reach the Hub.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.addresses
    (id, display_name, latitude, longitude, name, house_number, road, neighbourhood, city, county,
     postcode, state, state_district, country, raw, inserted_at, updated_at, osm_id, osm_type)
VALUES
    (501, '1 Fixture Way, Replay Town', -38.000000, -15.000000, 'Fixture Home', '1', 'Fixture Way', NULL,
     'Replay Town', NULL, 'RP1 1AA', NULL, NULL, 'Fixtureland',
     '{"sentinel": "replay-raw-sentinel-address", "licence": "synthetic", "importance": 0.11}'::jsonb,
     '2026-11-01', '2026-11-01', 9000000001, 'way'),
    (502, '9 Corpus Road, Replay Town', -38.030000, -14.970000, NULL, '9', 'Corpus Road', 'Middle',
     'Replay Town', 'Replay County', 'RP1 9ZZ', 'Replay State', NULL, 'Fixtureland',
     '{"sentinel": "replay-raw-sentinel-address", "extratags": {"note": "synthetic"}}'::jsonb,
     '2026-11-01', '2026-11-02', 9000000002, 'node');
INSERT INTO public.geofences
    (id, name, latitude, longitude, radius, billing_type, cost_per_unit, session_fee, inserted_at, updated_at)
VALUES (601, 'Fixture Home', -38.000000, -15.000000, 50, 'per_kwh', 0.2500, 0.50, '2026-11-01', '2026-11-01');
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
-- Drive 1102 (car 101): 2026-12-01 17:30:00 to 2026-12-01 18:00:00, 31 positions a minute apart.
INSERT INTO public.drives
    (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min, speed_max, power_max,
     power_min, outside_temp_avg, inside_temp_avg, start_rated_range_km, end_rated_range_km,
     start_ideal_range_km, end_ideal_range_km)
VALUES (1102, 101, '2026-12-01 17:30:00', '2026-12-01 18:00:00', 115.0, 130.0, 15.0, 30, 96, 72, -21, 6.5, 19.5, 380.00, 360.20, 390.00, 370.20);
INSERT INTO public.positions
    (id, car_id, drive_id, date, latitude, longitude, elevation, speed, power, odometer, battery_level,
     usable_battery_level, rated_battery_range_km, ideal_battery_range_km, outside_temp, inside_temp)
SELECT 1102 * 100 + n, 101, 1102, timestamp '2026-12-01 17:30:00' + n * interval '1 minute',
       -38.030 - n * 0.001, -14.970 + n * 0.001, 120 + n, 64, 18, 115.0 + n * 0.5, 80 - n / 6,
       79 - n / 6, 380.0 - n * 0.66, 390.0 - n * 0.66, 6.5, 19.5
FROM generate_series(0, 30) AS n;
-- Charging process 1201 (car 101): 2026-12-01 18:10:00 to 2026-12-01 20:10:00, 13 samples 10 minutes apart.
INSERT INTO public.charging_processes
    (id, car_id, position_id, address_id, geofence_id, start_date, end_date, charge_energy_added,
     charge_energy_used, start_battery_level, end_battery_level, duration_min, start_rated_range_km,
     end_rated_range_km, outside_temp_avg, cost)
VALUES (1201, 101, 110230, 501, 601, '2026-12-01 18:10:00', '2026-12-01 20:10:00', 16.00, 17.28, 40, 61, 120, 200.00, 296.00, 6.0, 4.50);
INSERT INTO public.charges
    (id, charging_process_id, date, battery_level, usable_battery_level, charge_energy_added, charger_power,
     charger_voltage, charger_actual_current, charger_phases, charger_pilot_current, conn_charge_cable,
     fast_charger_present, fast_charger_brand, fast_charger_type, ideal_battery_range_km,
     rated_battery_range_km, outside_temp)
SELECT 1201 * 100 + n, 1201, timestamp '2026-12-01 18:10:00' + n * interval '10 minutes', 40 + n, 39 + n,
       n * 1.333, 11, 230, 16, 3, 16, 'IEC', false, NULL,
       '<invalid>', 200.0 + n * 8.00, 195.0 + n * 8.00, 6.0
FROM generate_series(0, 12) AS n;
UPDATE public.drives SET start_address_id = 501, end_address_id = 502, start_geofence_id = 601 WHERE id = 1101;
UPDATE public.drives SET start_address_id = 502, end_address_id = 501, end_geofence_id = 601 WHERE id = 1102;

-- The v4.5 terrain elevation queue (not read by the Hub) and a table the Hub knows nothing about.
CREATE TABLE public.terrain_elevation_queue (
    id bigint PRIMARY KEY, position_id integer NOT NULL, inserted_at timestamp(0) without time zone NOT NULL);
INSERT INTO public.terrain_elevation_queue VALUES (1, 110100, '2026-12-01 08:00:00'), (2, 110230, '2026-12-01 18:00:00');
CREATE TABLE public.raw_vehicle_payloads (id integer PRIMARY KEY, car_id smallint NOT NULL, payload jsonb NOT NULL);
INSERT INTO public.raw_vehicle_payloads VALUES (1, 101, '{"sentinel": "replay-raw-sentinel-table"}');
CREATE SCHEMA private;
CREATE TABLE private.tokens (id integer PRIMARY KEY, fixture_value text NOT NULL);
INSERT INTO private.tokens VALUES (1, 'replay-raw-sentinel-private');
