# Workspace security

This workspace is a local development arrangement. Its scripts run commands chosen by a trusted local developer and are not an isolation boundary for untrusted code. Product repositories define their own security boundaries and reporting policies.

Keep credentials, authentication material, vehicle locations, database copies and unredacted diagnostics out of Git and public reports; real data stays in the private lab. TeslaMate remains the refresh owner. No vehicle commands. No public ingress operated by Magrathean.

Report suspected vulnerabilities privately through the affected product's policy, or the [published Magrathean UK security policy](https://github.com/magrathean-uk/.github/blob/main/SECURITY.md) (email <contact@magrathean.uk>, subject `SECURITY: <repository or product>`). Do not open a public issue. Use redacted evidence and synthetic data.
