-- manual_trip step 1: the owner corrects the trip: a later end, a longer distance and a midpoint.
-- Synthetic data only: no real vehicle, place, address, account or token.
INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
    (110202, 101, 1102, '2026-12-01 10:22:00', -38.120000, -14.890000, 130.0);
UPDATE public.positions SET date = '2026-12-01 10:50:00', odometer = 146.2 WHERE id = 110201;
UPDATE public.drives SET end_date = '2026-12-01 10:50:00', end_km = 146.2, distance = 31.2, duration_min = 50 WHERE id = 1102;
