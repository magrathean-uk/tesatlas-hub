"""Offline structural checks for receiver-v1@1.0.0 senders.

Pass a decoded envelope with unique object keys. Never transmit the
normalised copy. Semantic checks on individual readings remain the
receiver's responsibility.
"""

import json
from pathlib import Path
import re

from jsonschema import Draft202012Validator, ValidationError


HERE = Path(__file__).resolve().parent
PROFILE = HERE.parent / "profiles/receiver-v1/1.0.0"
ENVELOPE = Draft202012Validator(json.loads((PROFILE / "receiver-envelope.schema.json").read_text()))
PAYLOAD = Draft202012Validator(json.loads((HERE / "receiver-payload.schema.json").read_text()))


def _normalise(text):
    return re.sub(r"[^a-zA-Z0-9]", "", text).lower()


def _rename(payload, canonical, *aliases):
    for alias in aliases:
        if alias in payload:
            if canonical in payload:
                raise ValidationError(f"multiple spellings of {canonical}")
            payload[canonical] = payload.pop(alias)


def validate_envelope(envelope):
    """Raise jsonschema.ValidationError for a failed structural check."""
    ENVELOPE.validate(envelope)
    # JSON Schema counts 1.0 as an integer. The receiver accepts only integer tokens.
    for field in ("version", "received_at_ms", "timestamp_ms"):
        if type(envelope[field]) is not int:
            raise ValidationError(f"{field} is not written as an integer")
    if envelope["timestamp_ms"] > envelope["received_at_ms"] + 300_000:
        raise ValidationError("event clock exceeds receiver allowance")

    kind = _normalise(envelope["tx_type"])
    payload = envelope["payload"].copy()
    if kind == "connectivity":
        _rename(payload, "connectionId", "connection_id", "ConnectionId")
        _rename(payload, "createdAt", "created_at", "CreatedAt")
        _rename(payload, "status", "Status")
        if isinstance(payload.get("status"), str):
            payload["status"] = _normalise(payload["status"])
    elif kind in ("v", "data", "vehicledata"):
        _rename(payload, "createdAt", "created_at")
        _rename(payload, "isResend", "is_resend")
        if payload.get("vin") is not None and payload["vin"] != envelope["vin"]:
            raise ValidationError("vehicle identity differs from the envelope")

    PAYLOAD.validate({"tx_type": kind, "payload": payload})
    if kind in ("v", "data", "vehicledata"):
        fields = payload["data"]
        names = fields if isinstance(fields, dict) else (item["key"] for item in fields)
        if len({_normalise(name) for name in names}) != len(fields):
            raise ValidationError("duplicate normalised vehicle field")
