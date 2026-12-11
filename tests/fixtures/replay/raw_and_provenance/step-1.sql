-- raw_and_provenance step 1: the geocoder refreshes the raw JSON and renames an address.
-- Synthetic data only: no real vehicle, place, address, account or token.
UPDATE public.addresses SET raw = raw || '{"refreshed": "replay-raw-sentinel-address"}'::jsonb, updated_at = '2026-12-02';
UPDATE public.addresses SET display_name = '9 Corpus Road, Replay City', city = 'Replay City' WHERE id = 502;
