// SPDX-License-Identifier: AGPL-3.0-only

/// `setup begin` and `setup complete`: the command's side, and what the
/// running service does for each (the service's `setup` for a server without
/// a screen). The pending sign-in lives in the service
/// (`auth::credential_sign_in::OwnerSignInSlot`).
///
/// `setup complete` reads the returned address only now, after the service was
/// authenticated: at a prompt with echo off on a terminal, else from standard
/// input. It is never an argument, so the code reaches no shell history or
/// process list. It is checked as the service will read it, then travels on a
/// fresh connection.
#[cfg(unix)]
fn run_owner_setup_step(
    proof: std::os::unix::net::UnixStream,
    data: &Path,
    step: &operator::cli::OwnerSetupStep,
) -> Result<(), Box<dyn std::error::Error>> {
    use operator::cli::OwnerSetupStep;
    let result = match step {
        OwnerSetupStep::Begin => operator::channel::exchange(proof, &OperatorRequest::OwnerSignInBegin, FORWARD_TIMEOUT)?,
        OwnerSetupStep::Complete { vehicle_id, all_vehicles } => {
            let (bytes, stream) = if std::io::stdin().is_terminal() {
                drop(proof);
                let bytes = tesatlas_hub::data_recovery::read_hidden_line(
                    "Address of the page the browser landed on (hidden): ",
                    SETUP_INPUT_MAX_BYTES,
                )
                .map_err(prompt_refusal)?;
                (bytes, operator::channel::connect(data)?)
            } else {
                read_sign_in_line(proof, data, std::io::stdin())?
            };
            let request = OperatorRequest::OwnerSignInComplete {
                input: owner_return_input(&bytes)?,
                vehicle_id: *vehicle_id,
                all_vehicles: *all_vehicles,
            };
            drop(bytes);
            operator::channel::exchange_owned(stream, request, FORWARD_TIMEOUT)?
        }
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

/// Why the prompt gave no address.
#[cfg(unix)]
fn prompt_refusal(error: tesatlas_hub::data_recovery::DataRecoveryError) -> OperatorRefusal {
    use tesatlas_hub::data_recovery::DataRecoveryError;
    // The prompt's texts are fixed and hold nothing that was typed. A failed
    // echo restoration must reach the owner, with the way out it names.
    match error {
        DataRecoveryError::PasswordInput(text) => setup_input_invalid(&format!("the address was not read at the prompt: {text}")),
        _ => setup_input_invalid("the address could not be read at the prompt"),
    }
}

/// Ends the input at its first line feed, so that a pipe which stays open
/// after Enter (`ssh` without `-t`) is not waited for.
#[cfg(unix)]
struct FirstLine<R> {
    input: R,
    ended: bool,
}

#[cfg(unix)]
impl<R: Read> Read for FirstLine<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.ended {
            return Ok(0);
        }
        let count = self.input.read(buffer)?;
        let Some(end) = buffer[..count].iter().position(|byte| *byte == b'\n') else {
            return Ok(count);
        };
        self.ended = true;
        Ok(end + 1)
    }
}

/// [`read_sign_in_input`] for `setup complete`, which reads one line.
#[cfg(unix)]
fn read_sign_in_line(
    proof: std::os::unix::net::UnixStream,
    data: &Path,
    input: impl Read,
) -> Result<(zeroize::Zeroizing<Vec<u8>>, std::os::unix::net::UnixStream), OperatorRefusal> {
    read_sign_in_input(proof, data, FirstLine { input, ended: false }, "setup complete")
}

/// What `setup complete` adds to the report of `setup`.
#[cfg(unix)]
fn name_next_steps(report: &mut serde_json::Value, collection_interval_seconds: u64) {
    let discovery_text = report["discoveryCode"]
        .as_str()
        .and_then(tesatlas_hub::auth::credential_sign_in::owner_sign_in_discovery_message);
    if let Some(text) = discovery_text {
        report["discoveryMessage"] = text.into();
    }
    if collection_interval_seconds == 0 && report.get("collectionIntervalSeconds").is_none() {
        report["collectionState"] = "off".into();
        report["collectionCode"] = "collection_interval_unavailable".into();
        report["collectionMessage"] = format!(
            "The sign-in is stored, but collection is off because interval_seconds is 0: set \
             interval_seconds = {SUPPORTED_COLLECTION_INTERVAL_SECONDS} in the [collector] table of config.toml, then restart \
             the service (Debian: systemctl restart tesatlas-hub.service; Docker: docker compose restart hub)."
        )
        .into();
    }
}

/// The returned address as it is forwarded, refused here when the service
/// would refuse to read it.
#[cfg(unix)]
fn owner_return_input(bytes: &[u8]) -> Result<FleetSignInInput, OperatorRefusal> {
    drop(tesatlas_hub::auth::credential_sign_in::parse_owner_return(bytes).map_err(setup_refusal)?);
    let text = std::str::from_utf8(bytes).map_err(|_| setup_input_invalid("setup complete input is not UTF-8"))?;
    Ok(FleetSignInInput(text.to_owned()))
}

/// What `setup begin` tells the owner to do with the address.
#[cfg(unix)]
const OWNER_SIGN_IN_INSTRUCTIONS: [&str; 4] = [
    "Stop the other recorder first and keep it stopped: only one recorder may hold this login.",
    "Open authorizeUrl in any browser and sign in to the Tesla account.",
    "Copy the full address of the page the browser lands on. It starts with tesla://auth/callback.",
    "Before expiresAt, run `setup complete` with the same tesatlas-hub command and paste the address at its prompt.",
];

#[cfg(unix)]
impl HubServiceBackend {
    /// `setup begin`: records the sign-in's binding in the vault, in custody
    /// as every sign-in step is, and answers the address. Nothing is sent to
    /// Tesla. A sign-in begun earlier and not completed is abandoned.
    fn begin_owner_setup(&self) -> Result<serde_json::Value, OperatorRefusal> {
        use tesatlas_hub::auth::credential_sign_in as sign_in;
        sign_in::owner_sign_in_precondition(tesatlas_hub::config::collector_mode(&self.config.collector))
            .map_err(|error| OperatorRefusal::new(error.key, sign_in::SignInPreconditionError::TEXT))?;
        with_vault_custody(
            &self.custody,
            &*self.kick,
            || sign_in::open_credential_vault_for_sign_in(
                self.store.clone(),
                std::sync::Arc::clone(&self.admission),
                &self.data_dir,
                open_command_credential_vault,
            ),
            |entry| {
                let binding = sign_in::begin_owner_sign_in(entry)?;
                let report = serde_json::json!({
                    "status": "sign_in_begun",
                    "slot": "owner_api",
                    "authorizeUrl": binding.authorization_url().as_str(),
                    "expiresAt": binding.expires_at_s(),
                    "instructions": OWNER_SIGN_IN_INSTRUCTIONS,
                });
                self.owner_sign_in.publish(entry, binding)?;
                Ok(report)
            },
        )
    }

    /// `setup complete`: finishes the pending sign-in with the returned
    /// address, then does what `setup` does after its exchange.
    fn complete_owner_setup(
        &self,
        input: FleetSignInInput,
        vehicle_id: Option<i64>,
        all_vehicles: bool,
    ) -> Result<serde_json::Value, OperatorRefusal> {
        use tesatlas_hub::auth::credential_sign_in as sign_in;
        sign_in::owner_sign_in_precondition(tesatlas_hub::config::collector_mode(&self.config.collector))
            .map_err(|error| OperatorRefusal::new(error.key, sign_in::SignInPreconditionError::TEXT))?;
        let selection = sign_in::owner_car_selection(vehicle_id, all_vehicles).map_err(setup_refusal)?;
        let returned = sign_in::parse_owner_return(input.0.as_bytes()).map_err(setup_refusal)?;
        drop(input);
        // Before custody: a wrong, missing, used or expired state sends
        // nothing and does not pause collection.
        self.owner_sign_in.check(&returned).map_err(setup_refusal)?;
        let report = owner_setup(
            &self.custody,
            &*self.kick,
            || sign_in::open_credential_vault_for_sign_in(
                self.store.clone(),
                std::sync::Arc::clone(&self.admission),
                &self.data_dir,
                open_command_credential_vault,
            ),
            |entry| run_owner_exchange(|| async {
                #[cfg(feature = "journey-doubles")]
                if let Some(endpoint) = journey_doubles::token_endpoint() {
                    return sign_in::complete_owner_sign_in_with_stub_for_test(entry, &self.owner_sign_in, returned, endpoint).await;
                }
                sign_in::complete_owner_sign_in(entry, &self.owner_sign_in, returned).await
            }),
            |entry| run_owner_exchange(|| sign_in::discover_owner_cars(entry, &self.store, &self.config, selection)),
        )?;
        let mut report = self.record_owner_setup(report)?;
        // Only a service admitted idle changes its interval while it runs, so
        // only there is the file read again.
        let interval_seconds = self
            .admitted_idle
            .then(|| HubConfig::load(&self.config_path).ok())
            .flatten()
            .map_or(self.config.collector.interval_seconds, |current| current.collector.interval_seconds);
        name_next_steps(&mut report, interval_seconds);
        Ok(report)
    }

    /// The Hub's own login is stored: this Hub is set up (finding 2), and a
    /// fresh install that configured a car starts collecting.
    fn record_owner_setup(&self, mut report: serde_json::Value) -> Result<serde_json::Value, OperatorRefusal> {
        let installation = self.store.installation_id().map_err(|error| {
            OperatorRefusal::new("setup_marker_unavailable", error.to_string())
        })?;
        tesatlas_hub::storage::setup_marker::record(&self.data_dir, installation)
            .map_err(|error| OperatorRefusal::new("setup_marker_unavailable", error.to_string()))?;
        if self.admitted_idle && report["vehicleDiscovery"] == "configured" {
            report["collectionIntervalSeconds"] = self.complete_fresh_install()?.into();
        }
        Ok(report)
    }
}
