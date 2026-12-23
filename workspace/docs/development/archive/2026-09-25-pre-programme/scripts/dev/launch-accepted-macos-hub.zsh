#!/bin/zsh

set -eu
set -o pipefail

readonly script_name="${0:t}"

fail() {
  print -u2 -- "Teslatlas Hub launch refused: $*"
  exit 1
}

usage() {
  print -- "Usage: $script_name [--check]"
  print -- "Launch the exact manifest-selected current-Mac Hub with its scoped development runtime."
}

case "${1:-}" in
  "") ;;
  --check) check_only=1 ;;
  -h|--help) usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac

readonly script_path="${0:A}"
readonly workspace_root="${script_path:h:h:h}"
readonly manifest="$workspace_root/docs/development/MACOS_RUNTIME_MANIFEST.json"
readonly current_uid="$(/usr/bin/id -u)"

[[ -f "$manifest" && ! -L "$manifest" ]] || fail "runtime manifest is missing or is a symbolic link: $manifest"
[[ "$(/usr/bin/stat -f '%u' "$manifest")" == "$current_uid" ]] || fail "runtime manifest is not owned by the current user: $manifest"

manifest_value() {
  local key="$1"
  local value
  value="$(/usr/bin/plutil -extract "$key" raw -o - "$manifest" 2>/dev/null)" || \
    fail "runtime manifest is missing required key: $key"
  [[ -n "$value" ]] || fail "runtime manifest has an empty required key: $key"
  print -r -- "$value"
}

readonly accepted_state="$(manifest_value state)"
readonly candidate_source_commit="$(manifest_value hub_candidate.source_commit)"
readonly candidate_root="$(manifest_value hub_candidate.path)"
readonly backend_candidate_root="$(manifest_value hub_runtime.candidate_root)"
readonly app_path="$(manifest_value hub_candidate.app_path)"
readonly app_executable="$(manifest_value hub_candidate.app_executable_path)"
readonly expected_app_sha256="$(manifest_value hub_candidate.app_executable_sha256)"
readonly binary_path="$(manifest_value hub_runtime.binary_path)"
readonly expected_binary_sha256="$(manifest_value hub_candidate.hub_binary_sha256)"
readonly runtime_root="$(manifest_value hub_runtime.runtime_root)"
readonly config_path="$(manifest_value hub_runtime.config_path)"
readonly state_directory="$(manifest_value hub_runtime.state_directory)"
readonly log_directory="$(manifest_value hub_runtime.log_directory)"
readonly service_label="$(manifest_value hub_runtime.label)"
readonly bind="$(manifest_value hub_runtime.bind)"
readonly mode="$(manifest_value hub_runtime.mode)"
readonly configured_launcher="$(manifest_value launch_followup.launcher_path)"

[[ "$accepted_state" == "MACOS_WORKING_PRODUCT_ACCEPTED" || "$accepted_state" == "INDEPENDENT_REVIEW_IN_PROGRESS" ]] || fail "manifest state does not authorize launch: $accepted_state"
[[ "$configured_launcher" == "$script_path" ]] || fail "manifest points at a different launcher: $configured_launcher"
[[ "$app_path" == "$candidate_root/artifacts/Teslatlas Hub.app" ]] || fail "app path is outside the selected candidate"
[[ "$app_executable" == "$app_path/Contents/MacOS/Teslatlas Hub" ]] || fail "app executable path does not match the selected app"
[[ "$binary_path" == "$backend_candidate_root/artifacts/teslatlas-hub" ]] || fail "Hub binary path is outside the selected backend candidate"
[[ "$config_path" == "$runtime_root/runtime/hub-fixture/config.toml" ]] || fail "configuration path is outside the retained runtime"
[[ "$state_directory" == "$runtime_root/runtime/app-state" ]] || fail "state directory is outside the retained runtime"
[[ "$log_directory" == "$runtime_root/runtime/app-logs" ]] || fail "log directory is outside the retained runtime"
[[ "$bind" == "127.0.0.1:21444" ]] || fail "retained Hub bind changed unexpectedly: $bind"
[[ "$mode" == "edge" ]] || fail "retained Hub mode changed unexpectedly: $mode"
[[ "$service_label" == com.teslatlas.hub.development.* && "$service_label" != "com.teslatlas.hub" ]] || \
  fail "development service label is unsafe: $service_label"

require_owned_nonsymlink() {
  local kind="$1"
  local path="$2"
  [[ "$path" == /* ]] || fail "$kind path is not absolute: $path"
  [[ -e "$path" && ! -L "$path" ]] || fail "$kind is missing or is a symbolic link: $path"
  [[ "$(/usr/bin/stat -f '%u' "$path")" == "$current_uid" ]] || fail "$kind is not owned by the current user: $path"
}

require_owned_nonsymlink "selected app" "$app_path"
[[ -d "$app_path" ]] || fail "selected app is not a directory: $app_path"
require_owned_nonsymlink "selected app executable" "$app_executable"
[[ -x "$app_executable" && -f "$app_executable" ]] || fail "selected app executable is not a regular executable: $app_executable"
require_owned_nonsymlink "Hub binary" "$binary_path"
[[ -x "$binary_path" && -f "$binary_path" ]] || fail "Hub binary is not a regular executable: $binary_path"
require_owned_nonsymlink "Hub configuration" "$config_path"
[[ -f "$config_path" ]] || fail "Hub configuration is not a regular file: $config_path"
require_owned_nonsymlink "Hub state directory" "$state_directory"
[[ -d "$state_directory" ]] || fail "Hub state path is not a directory: $state_directory"
require_owned_nonsymlink "Hub log directory" "$log_directory"
[[ -d "$log_directory" ]] || fail "Hub log path is not a directory: $log_directory"

[[ "$(/usr/bin/stat -f '%OLp' "$config_path")" == "600" ]] || fail "Hub configuration must have mode 0600: $config_path"
[[ "$(/usr/bin/stat -f '%OLp' "$state_directory")" == "700" ]] || fail "Hub state directory must have mode 0700: $state_directory"
[[ "$(/usr/bin/stat -f '%OLp' "$log_directory")" == "700" ]] || fail "Hub log directory must have mode 0700: $log_directory"

readonly actual_binary_sha256="$(/usr/bin/shasum -a 256 "$binary_path" | /usr/bin/awk '{print $1}')"
readonly actual_app_sha256="$(/usr/bin/shasum -a 256 "$app_executable" | /usr/bin/awk '{print $1}')"
[[ "$actual_binary_sha256" == "$expected_binary_sha256" ]] || fail "Hub binary hash does not match the selected manifest"
[[ "$actual_app_sha256" == "$expected_app_sha256" ]] || fail "app executable hash does not match the selected manifest"

readonly bundled_source_commit="$(/usr/bin/plutil -extract TeslatlasHubSourceCommit raw -o - "$app_path/Contents/Info.plist" 2>/dev/null)" || \
  fail "selected app does not declare its source commit"
[[ "$bundled_source_commit" == "$candidate_source_commit" ]] || fail "app source commit does not match the selected candidate manifest"

if [[ "${check_only:-0}" == "1" ]]; then
  print -- "Validated selected Teslatlas Hub launcher inputs for $service_label on $bind."
  exit 0
fi

typeset -a running_pids
collect_running_pids() {
  local pid
  running_pids=()
  while IFS= read -r pid; do
    [[ -n "$pid" ]] && running_pids+=("$pid")
  done < <(/bin/ps -axo pid=,comm= | /usr/bin/awk '/\/Teslatlas Hub$/ {print $1}')
}

collect_running_pids
if (( ${#running_pids[@]} > 1 )); then
  fail "multiple Teslatlas Hub control-app processes are running; quit them before relaunching"
fi

typeset -a required_environment
required_environment=(
  "TESLATLAS_HUB_DEVELOPMENT=1"
  "TESLATLAS_HUB_DEVELOPMENT_BINARY=$binary_path"
  "TESLATLAS_HUB_DEVELOPMENT_CONFIG=$config_path"
  "TESLATLAS_HUB_DEVELOPMENT_STATE_DIRECTORY=$state_directory"
  "TESLATLAS_HUB_DEVELOPMENT_LOG_DIRECTORY=$log_directory"
  "TESLATLAS_HUB_DEVELOPMENT_MODE=$mode"
)

environment_contains_entry() {
  [[ " $1 " == *" $2 "* ]]
}

if (( ${#running_pids[@]} == 1 )); then
  readonly running_pid="${running_pids[1]}"
  readonly running_command="$(/bin/ps -p "$running_pid" -o comm=)"
  [[ "$running_command" == "$app_executable" ]] || \
    fail "a different Teslatlas Hub control app is running (PID $running_pid); quit it before using this launcher"
  readonly running_environment="$(/bin/ps eww -p "$running_pid" -o command=)"
  for required in "${required_environment[@]}"; do
    environment_contains_entry "$running_environment" "$required" || \
      fail "the selected app is already running with a different controller (PID $running_pid); quit it before using this launcher"
  done
  print -- "Selected Teslatlas Hub app is already running with the correct controller (PID $running_pid, $service_label on $bind)."
  exit 0
fi

typeset -a open_environment
for required in "${required_environment[@]}"; do
  open_environment+=(--env "$required")
done

/usr/bin/open -n -F "${open_environment[@]}" "$app_path" || fail "macOS could not launch the selected app"

integer attempt=0
while (( attempt < 50 )); do
  sleep 0.2
  collect_running_pids
  if (( ${#running_pids[@]} == 1 )); then
    readonly launched_pid="${running_pids[1]}"
    readonly launched_command="$(/bin/ps -p "$launched_pid" -o comm=)"
    [[ "$launched_command" == "$app_executable" ]] || fail "macOS launched a different Teslatlas Hub app (PID $launched_pid)"
    readonly launched_environment="$(/bin/ps eww -p "$launched_pid" -o command=)"
    for required in "${required_environment[@]}"; do
      environment_contains_entry "$launched_environment" "$required" || fail "launched app is missing its scoped development controller environment"
    done
    print -- "Launched selected Teslatlas Hub app (PID $launched_pid, $service_label on $bind)."
    exit 0
  fi
  (( attempt += 1 ))
done

fail "selected app did not remain running within 10 seconds"
