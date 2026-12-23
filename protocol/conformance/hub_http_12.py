"""Independent hub-http-v1@1.2.0 admission checks. No Hub implementation is imported.

The checks themselves are in `hub_http_checks`; this file names the minor they are held to.

Descriptor (a private owner-only JSON file, never printed or logged)::

    {"schema_version": 1, "kind": "hub-http-v1-actual-hub", "profile_id": "hub-http-v1@1.2.0",
     "endpoint": "https://127.0.0.1:PORT", "certificate_path": "/abs/ca-or-leaf.pem",
     "tls_pin": "<optional lowercase sha256 of the DER leaf>",
     "inputs": {"bearer": "...", "vehicle_id": "...", ...}}

The input names, and which case needs which, are `inputs` and `cases[].inputs` in the
profile's `cases.json`. Output carries case identifiers and fixed labels only.

Exit status: 0 when every requested check passed (the offline checks, and with `--config` every native
case), 1 when a check failed, 3 when nothing failed but a requested check did not run.
"""
from functools import partial
from pathlib import Path
import sys

try:
    from . import hub_http, hub_http_checks as checks
    from .hub_http_checks import *  # noqa: F401,F403 (the shared surface, under this minor's name)
except ImportError:  # direct execution through conformance/runner.py or this file
    import hub_http  # noqa: F401
    import hub_http_checks as checks
    from hub_http_checks import *  # noqa: F401,F403

ROOT = Path(__file__).resolve().parents[1]
PROFILE_ID = 'hub-http-v1@1.2.0'
DEFAULT_PROFILE = ROOT / 'profiles/hub-http-v1/1.2.0'
REQUIRED_CASE_IDS = checks.REQUIRED_CASE_IDS
INPUT_KINDS = checks.INPUT_KINDS
EXECUTION_ORDER = checks.EXECUTION_ORDER
OFFLINE_CHECKS = checks.OFFLINE_CHECKS
NativeRun = checks.NativeRun


class Profile(checks.Profile):
    """The loaded 1.2.0 profile directory."""
    profile_id = PROFILE_ID
    previous_profile = 'hub-http-v1@1.1.0'
    default_root = DEFAULT_PROFILE
    offline_checks = OFFLINE_CHECKS
    native_run = NativeRun


def verify_bundle(root=DEFAULT_PROFILE):
    return checks.verify_bundle(root, identity=PROFILE_ID)


as_profile = partial(checks.as_profile, Profile)
validate_raw = partial(checks.validate_raw, Profile)
check_offline = partial(checks.check_offline, Profile)
run_native = partial(checks.run_native, Profile)
summarize = partial(checks.summarize, PROFILE_ID)
run = partial(checks.run, Profile)
main = partial(checks.main, Profile)


if __name__ == '__main__':
    sys.exit(main())
