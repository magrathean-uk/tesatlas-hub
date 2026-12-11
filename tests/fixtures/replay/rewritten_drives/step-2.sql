-- rewritten_drives step 2: drives 1102 and 1103 are merged into 1102 (positions moved, 1103 deleted).
-- Synthetic data only: no real vehicle, place, address, account or token.
UPDATE public.positions SET drive_id = 1102 WHERE drive_id = 1103;
UPDATE public.drives AS kept SET
    end_date = merged.end_date, end_km = merged.end_km,
    distance = merged.end_km - kept.start_km, duration_min = 40,
    end_rated_range_km = merged.end_rated_range_km, end_ideal_range_km = merged.end_ideal_range_km
FROM public.drives AS merged
WHERE kept.id = 1102 AND merged.id = 1103;
UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = 1103;
DELETE FROM public.drives WHERE id = 1103;
