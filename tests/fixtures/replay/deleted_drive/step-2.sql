-- deleted_drive step 2: charging process 1201 and its samples are deleted.
-- Synthetic data only: no real vehicle, place, address, account or token.
DELETE FROM public.charges WHERE charging_process_id = 1201;
DELETE FROM public.charging_processes WHERE id = 1201;
