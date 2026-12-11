-- deleted_drive step 1: drive 1102 and its positions are deleted.
-- Synthetic data only: no real vehicle, place, address, account or token.
UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = 1102;
DELETE FROM public.positions WHERE drive_id = 1102;
DELETE FROM public.drives WHERE id = 1102;
