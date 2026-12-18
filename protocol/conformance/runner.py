from __future__ import annotations

import argparse
import json
import math
import os
import signal
import subprocess
import sys
from pathlib import Path
from threading import TIMEOUT_MAX
from typing import Any

try:
    from . import hub_sync, hub_sync_noop
except ImportError:
    import hub_sync
    import hub_sync_noop


ROOT = Path(__file__).resolve().parents[1]
HUB_SYNC_PROFILE = hub_sync.PROFILE_ID
HUB_HTTP_12_PROFILE = "hub-http-v1@1.2.0"
HUB_HTTP_13_PROFILE = "hub-http-v1@1.3.0"


class ConformanceError(Exception):
    pass


def run_actual_hub(command: list[str], timeout_seconds: float) -> int:
    """Bound the complete owned acceptance process, including its descendants."""
    process = subprocess.Popen(command, start_new_session=os.name == "posix")
    try:
        return process.wait(timeout=timeout_seconds)
    except subprocess.TimeoutExpired as error:
        raise ConformanceError("actual-Hub acceptance exceeded its total process deadline") from error
    finally:
        # A reaped leader can still leave members of its owned process group.
        if os.name == "posix" or process.poll() is None:
            if os.name == "posix":
                try:
                    os.killpg(process.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
            elif process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=0.5)
            except subprocess.TimeoutExpired:
                pass
            finally:
                if os.name == "posix":
                    try:
                        os.killpg(process.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                elif process.poll() is None:
                    process.kill()
                process.wait()


def run() -> int:
    parser = argparse.ArgumentParser(description="Run Teslatlas conformance cases")
    parser.add_argument("--profile", action="append", help="protocol profile; repeatable")
    parser.add_argument("--adapter", help="refused: conformance runs use no adapter executable")
    parser.add_argument("--config", action="append", help="private actual-Hub connection descriptor (hub-http-v1@1.2.0 or hub-http-v1@1.3.0)")
    parser.add_argument(
        "--timeout-seconds",
        type=float,
        default=10.0,
        help="maximum seconds for the complete actual-Hub process",
    )
    parser.add_argument("--json", action="store_true", help="emit one machine-readable summary")
    args = parser.parse_args()
    if not math.isfinite(args.timeout_seconds) or args.timeout_seconds <= 0:
        raise ConformanceError("timeout-seconds must be finite and positive")
    if args.timeout_seconds > TIMEOUT_MAX:
        raise ConformanceError("timeout-seconds exceeds the platform wait limit")

    native_profile = next((item for item in (HUB_HTTP_13_PROFILE, HUB_HTTP_12_PROFILE) if args.profile and item in args.profile), None)
    if args.config is not None:
        if len(args.config) != 1 or not args.config[0].strip():
            raise ConformanceError("--config requires one non-empty descriptor path")
        if native_profile is None:
            raise ConformanceError("--config requires a native HTTP profile")
    if native_profile is not None:
        # Offline profile checks always run; native cases only when a private actual-Hub
        # descriptor is supplied. The whole run is one owned process group with one deadline,
        # and the child keeps 20 percent of it back so it can report cases it had no time for.
        if args.profile != [native_profile]:
            raise ConformanceError(f"{native_profile} must run separately from other profiles")
        if args.adapter is not None:
            raise ConformanceError(f"{native_profile} uses no adapter executable; supply a private --config descriptor for native cases")
        module = "hub_http_13.py" if native_profile == HUB_HTTP_13_PROFILE else "hub_http_12.py"
        command = [sys.executable, str(ROOT / "conformance" / module), "--timeout-seconds", repr(args.timeout_seconds * 0.8)]
        if args.config is not None:
            command += ["--config", args.config[0]]
        if args.json:
            command += ["--json"]
        return run_actual_hub(command, args.timeout_seconds)

    if args.adapter is not None:
        raise ConformanceError("conformance runs use no adapter executable")
    selected = args.profile or [HUB_SYNC_PROFILE]
    suites = {HUB_SYNC_PROFILE: hub_sync, hub_sync_noop.PROFILE_ID: hub_sync_noop}
    unknown = [item for item in selected if item not in suites]
    if unknown:
        raise ConformanceError(f"unknown profile: {', '.join(unknown)}")

    runs = 0
    passed = 0
    failures: list[dict[str, Any]] = []
    cases = ((name, result) for name in dict.fromkeys(selected)
             for result in suites[name].run_fixture_cases())
    for name, result in cases:
        runs += 1
        if result["passed"]:
            passed += 1
            if not args.json:
                print(f"PASS {name} {result['case_id']}")
        else:
            failures.append(
                {
                    "profile": name,
                    "case_id": result["case_id"],
                    "fixture_ids": result["fixture_ids"],
                    "errors": result["errors"],
                    "expected_errors": result["expected_errors"],
                }
            )
            if not args.json:
                print(f"FAIL {name} {result['case_id']}: {result['errors']}")

    summary = {
        "profiles": selected,
        "runs": runs,
        "passed": passed,
        "failed": runs - passed,
        "failures": failures,
    }
    if args.json:
        print(json.dumps(summary, sort_keys=True, separators=(",", ":"), allow_nan=False))
    else:
        print(f"profiles={len(selected)} runs={runs} passed={passed} failed={summary['failed']}")
    return 0 if summary["failed"] == 0 else 1


def main() -> int:
    try:
        return run()
    except (ConformanceError, hub_sync.ContractError, OSError, subprocess.SubprocessError) as error:
        print(json.dumps({"error": str(error)}, separators=(",", ":")))
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
