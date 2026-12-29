"""Emit an empty PostgreSQL schema using Tesatlas's pinned reader contract."""
import hashlib
from pathlib import Path
import re
import sys

contract_root = Path(sys.argv[1]) / "src/import/source_db"
schema = (contract_root / "schema.rs").read_text()
schema_tests = (contract_root / "schema/tests.rs").read_text()
tables = {
    "CARS": "cars",
    "CAR_SETTINGS": "car_settings",
    "SETTINGS": "settings",
    "DRIVES": "drives",
    "POSITIONS": "positions",
    "CHARGING_PROCESSES": "charging_processes",
    "CHARGES": "charges",
    "ADDRESS": "addresses",
    "GEOFENCE": "geofences",
    "STATES": "states",
    "UPDATES": "updates",
}
column_patterns = (
    re.compile(r'pinned_source_column!\(\s*"([^"]+)",\s*\w+,\s*(true|false),\s*"([^"]+)"'),
    re.compile(
        r'PinnedSourceColumn \{\s*name: "([^"]+)",\s*value_type: ValueType::\w+,'
        r'\s*nullable: (true|false),\s*format_type: "([^"]+)"'
    ),
)

enums = schema.split("const PINNED_ENUM_LABELS:", 1)[1].split("];", 1)[0]
for name, labels in re.findall(r'\("([^"]+)", &\[(.*?)\]\)', enums):
    quoted = ", ".join("'" + label + "'" for label in re.findall(r'"([^"]+)"', labels))
    print(f"CREATE TYPE public.{name} AS ENUM ({quoted});")

for constant, table in tables.items():
    body = re.search(rf"const {constant}_SOURCE_COLUMNS[^=]+= &\[(.*?)\n\];", schema, re.S)
    if body is None:
        raise ValueError(f"missing pinned columns for {table}")
    columns = [column for pattern in column_patterns for column in pattern.findall(body[1])]
    if len(columns) != len(set(name for name, _, _ in columns)) or not columns:
        raise ValueError(f"unsupported pinned column declarations in {table}")
    fields = [
        f'    "{name}" {sql_type}' + (
            " PRIMARY KEY" if name == "id" else " NOT NULL" if nullable == "false" else ""
        )
        for name, nullable, sql_type in columns
    ]
    if table == "car_settings":
        fields.append('    CHECK ("usable_kwh_new" > 0)')
    print(f'CREATE TABLE public."{table}" (\n' + ",\n".join(fields) + "\n);")

migrations = schema_tests.split("const PINNED_MIGRATION_VERSIONS:", 1)[1].split("];", 1)[0]
versions = [int(version.replace("_", "")) for version in re.findall(r"\b(?:\d{14}|\d{2}(?:_\d{3}){4})\b", migrations)]
version_bytes = "".join(f"{version:014}\n" for version in versions).encode()
if len(versions) != 109 or hashlib.sha256(version_bytes).hexdigest() != (
    "0861c6d541fdc92df5f5a7fd7351e4bda0dd26b6ae1cef0415b03af6c72d4fbe"
):
    raise ValueError("fixture migrations do not match the reviewed PostgreSQL schema")
print("CREATE TABLE public.schema_migrations (version bigint PRIMARY KEY);")
values = ",\n".join(f"    ({version})" for version in versions)
print("INSERT INTO public.schema_migrations VALUES\n" + values + ";")
