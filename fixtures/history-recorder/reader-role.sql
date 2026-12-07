-- A SELECT-only PostgreSQL role for Tesatlas Hub.
-- Run as the database owner, after the recorder's own schema exists, in the
-- database that holds it. This fixture's database is called `recorder`; use
-- the name of yours in the CONNECT line. Set the password afterwards at a hidden
-- prompt (\password tesatlas_reader) or with ALTER ROLE; never put it in a script.
--
-- The role reads only the twelve history tables Tesatlas Hub imports. It cannot
-- write, and it has no access to the recorder's credential tables or any
-- private schema.
CREATE ROLE tesatlas_reader LOGIN;
GRANT CONNECT ON DATABASE recorder TO tesatlas_reader;
GRANT USAGE ON SCHEMA public TO tesatlas_reader;
GRANT SELECT ON
    public.schema_migrations, public.settings, public.car_settings, public.cars,
    public.addresses, public.geofences, public.states, public.drives, public.positions,
    public.charging_processes, public.charges, public.updates
TO tesatlas_reader;
