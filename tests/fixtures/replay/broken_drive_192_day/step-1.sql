-- broken_drive_192_day step 1: the recorder repairs drive 1101: it ends on 23 May and its December positions become drive 1105.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.drives (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min)
VALUES (1105, 101, '2026-12-01 08:06:00', '2026-12-01 08:09:00', 9803.0, 9804.5, 1.5, 3);
UPDATE public.positions SET drive_id = 1105 WHERE drive_id = 1101 AND date >= '2026-12-01';
UPDATE public.drives SET end_date = '2026-05-23 08:05:00', end_km = 1002.5, distance = 2.5, duration_min = 5,
    end_rated_range_km = 398.00 WHERE id = 1101;
