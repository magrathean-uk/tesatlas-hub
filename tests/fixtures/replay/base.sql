-- Replay corpus base: settings and the two synthetic cars every scenario starts from.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.settings
    (id, inserted_at, updated_at, unit_of_length, unit_of_temperature, preferred_range,
     base_url, grafana_url, language, unit_of_pressure, theme_mode)
VALUES
    (100, '2026-11-01', '2026-11-01', 'km', 'C', 'rated', NULL, NULL, 'en', 'bar', 'system');

INSERT INTO public.car_settings
    (id, suspend_min, suspend_after_idle_min, req_not_unlocked, free_supercharging,
     use_streaming_api, enabled, lfp_battery)
VALUES
    (101, 21, 15, false, false, true, true, false),
    (202, 21, 15, false, false, true, true, true);

INSERT INTO public.cars
    (id, eid, vid, model, efficiency, inserted_at, updated_at,
     vin, name, trim_badging, settings_id, exterior_color,
     spoiler_type, wheel_type, display_priority, marketing_name)
VALUES
    (101, 10101, 20101, '3', 0.153, '2026-11-01', '2026-11-01',
     'TEST0000X00000101', 'Replay 101', 'LR', 101, 'white', 'none', 'fixture-wheel', 1, 'Fixture 3'),
    (202, 10202, 20202, 'Y', 0.161, '2026-11-01', '2026-11-01',
     'TEST0000X00000202', 'Replay 202', 'P', 202, 'grey', 'none', 'fixture-wheel', 2, 'Fixture Y');
