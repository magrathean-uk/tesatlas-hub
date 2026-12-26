# Integration architecture

## Responsibility

The integration maps `hub-http-v1@1.3.0` to vehicle devices and read-only sensors. It uses the public Hub API and holds a scoped device credential. It does not read Hub storage or hold Tesla account credentials.

## Requests and refresh

[client.py](../../custom_components/tesatlas_hub/client.py) creates the Home Assistant-managed HTTP session. [current_hub_client.py](../../custom_components/tesatlas_hub/current_hub_client.py) validates public discovery and the saved Hub identity before sending a saved bearer to vehicle or current-state routes. Rotation also probes the Hub identity before sending the credential.

[coordinator.py](../../custom_components/tesatlas_hub/coordinator.py) owns the 30-second refresh schedule. Refreshes do not overlap; current-state reads are bounded to four at a time. Transient retry delays are 30, 60, 120 and 300 seconds. Closing the client prevents new dispatch, cancels outstanding work and drains it. There is no SSE task or event replay traffic.

Requests reject redirects, use a ten-second total timeout and bound responses to one MiB while reading through EOF. The checked profile and [compatibility record](../../compatibility/hub.json) constrain protocol use.

## TLS and credentials

Keep HTTPS enabled. When TLS is selected, normal certificate and hostname validation remain active. An optional SHA-256 leaf-certificate pin is checked on the actual HTTP connection before headers or invitation content are written. A pin does not replace CA trust.

The configuration flow accepts plain HTTP only for a loopback IP address such as `127.0.0.1`. Every other address needs TLS, and so does every host name, even `localhost`, because a name can resolve to another machine. An entry from before this rule keeps working over plain HTTP and logs a warning; its reauthentication sends no new invitation until the entry is reconfigured with TLS and a certificate fingerprint.

Setup consumes pairing ID, secret and device name transiently. The config entry retains the endpoint, Hub and device identities, credential and expiry, but not invitation material. Candidate credentials are validated by an authenticated read before setup or reauthentication completes. The coordinator rotates credentials near expiry and stores the replacement before switching the active client to it.

The Hub alone decides whether a credential is still valid. A rotation that fails is retried after five minutes, and polling continues with the current credential. When the pairing reaches its maximum lifetime, the integration asks for a new invitation and keeps the sensors available until the Hub refuses the credential.

Removing the entry, or replacing its device through reauthentication or reconfiguration, revokes the device that is no longer used, because backups of the configuration can still hold its token. [revocation.py](../../custom_components/tesatlas_hub/revocation.py) does this only after the new credential is saved, over the connection that has just been validated, and only when the Hub has the expected identity and advertises `auth.revoke`. A 401 means that the device is already gone. Any other failure is logged and blocks neither the removal nor the new pairing.

## Entity lifecycle and diagnostics

Vehicle IDs and sensor meanings form stable entity identities. New vehicles receive sensors; removed vehicles remain registered but unavailable. A missing current projection keeps the vehicle's values unknown. Numeric zero is preserved. The last telemetry time is `observed_at_ms`, so its state changes only when new telemetry arrives; a time more than five minutes in the future is shown as unknown.

The sensor platform exposes only fields bound by the current profile. The profile carries no collector health, Fleet cost, backup age or data quality, so there are no such sensors.

[diagnostics.py](../../custom_components/tesatlas_hub/diagnostics.py) redacts credentials, pairing material, endpoint and identity information, coordinates and raw observations. The Home Assistant configuration remains sensitive even when exported diagnostics are redacted.
