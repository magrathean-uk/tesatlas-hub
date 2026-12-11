-- rewritten_drives step 1: an elevation backfill rewrites positions and the ascent and descent of ended drives; drive 1102 is recalculated.
-- Synthetic data only: no real vehicle, place, address, account or token.
UPDATE public.positions SET elevation = 200 + (id % 100) * 3 WHERE car_id = 101;
UPDATE public.drives SET ascent = 30 + (id % 10), descent = 12 + (id % 10) WHERE car_id = 101 AND end_date IS NOT NULL;
UPDATE public.drives SET end_km = end_km + 0.4, distance = distance + 0.4, speed_max = 101 WHERE id = 1102;
