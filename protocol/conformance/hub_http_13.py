"""Independent hub-http-v1@1.3.0 admission checks. No Hub implementation is imported.

The checks every minor shares are in `hub_http_checks`. This file names the minor they are held to
and adds what 1.3.0 added: the deprecated aliases, the full pages, the corrected readiness body
and the discovery a selected sync profile extends.

Descriptor (a private owner-only JSON file, never printed or logged)::

    {"schema_version": 1, "kind": "hub-http-v1-actual-hub", "profile_id": "hub-http-v1@1.3.0",
     "endpoint": "https://127.0.0.1:PORT", "certificate_path": "/abs/ca-or-leaf.pem",
     "tls_pin": "<optional lowercase sha256 of the DER leaf>",
     "inputs": {"bearer": "...", "vehicle_id": "...", ...}}

The input names, and which case needs which, are `inputs` and `cases[].inputs` in the
profile's `cases.json`. Output carries case identifiers and fixed labels only.

Exit status: 0 when every requested check passed (the offline checks, and with `--config` every native
case), 1 when a check failed, 3 when nothing failed but a requested check did not run.
"""
from functools import partial
import json
from pathlib import Path
import re
import sys

from jsonschema import Draft202012Validator, FormatChecker

try:
    from . import hub_http, hub_http_checks as checks
    from .hub_http_checks import *  # noqa: F401,F403 (the shared surface, under this minor's name)
except ImportError:  # direct execution through conformance/runner.py or this file
    import hub_http  # noqa: F401
    import hub_http_checks as checks
    from hub_http_checks import *  # noqa: F401,F403

ROOT = Path(__file__).resolve().parents[1]
PROFILE_ID = 'hub-http-v1@1.3.0'
DEFAULT_PROFILE = ROOT / 'profiles/hub-http-v1/1.3.0'
ADDED_CASE_IDS = (
    'current-aliases', 'drive-aliases', 'charge-aliases', 'position-aliases', 'charge-sample-aliases',
    'drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page')
REQUIRED_CASE_IDS = checks.REQUIRED_CASE_IDS | set(ADDED_CASE_IDS)
INPUT_KINDS = {**checks.INPUT_KINDS, 'full_page_vehicle_id': 'uuid', 'full_page_drive_id': 'id', 'full_page_charge_id': 'id'}
_LATER = checks.EXECUTION_ORDER.index('later-current')  # the added reads run before anything changes the Hub
JSON_SPACE = re.compile(r'[ \t\n\r]*')  # RFC 8259: the only characters allowed between tokens
EXECUTION_ORDER = (*checks.EXECUTION_ORDER[:_LATER], *ADDED_CASE_IDS, *checks.EXECUTION_ORDER[_LATER:])


def verify_bundle(root=DEFAULT_PROFILE, *, identity=PROFILE_ID, required=checks.REQUIRED_FILES):
    return checks.verify_bundle(root, identity=identity, required=required)


# ---------------------------------------------------------------------------
# Deprecated aliases (C6 R47 to R50, R58)
# ---------------------------------------------------------------------------
ALIAS_DESCRIPTION = 'Deprecated alias of {}; carries the same value.'
HISTORY_ITEMS = ('drive', 'charge', 'position', 'charge_sample')
EXCEPTIONS = {'current': ('active_route_miles_to_arrival',), 'car': ('model',)}  # C6 R50: the two aliases that keep their own value


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(',', ':'), allow_nan=False)


def alias_mismatches(item, pairs, exceptions=()):
    """Labels of the aliases that are missing, or that differ from their replacement, in one served object."""
    problems = []
    for old, new in pairs:
        if old not in item or new not in item:
            problems.append('an alias or its replacement is missing')
        elif canonical(item[old]) != canonical(item[new]) and old not in exceptions:
            problems.append('an alias differs from its replacement')
    return problems


def first_item_bytes(body):
    """The bytes of the first element of the top-level `items` array of one validated page, as the Hub wrote them.

    The members are walked in the JSON text, so spacing, an escaped key or another `items` member further in changes
    nothing. The parsed item is not serialised again, because that could change its length.
    """
    decoder = json.JSONDecoder()
    try:
        text = body.decode('utf-8')
        at = _after_space(text, 0)
        more = text[at] == '{'
        while more:
            key, at = decoder.raw_decode(text, _after_space(text, at + 1))
            at = _after_space(text, _after_space(text, at) + 1)  # past the colon
            if key == 'items' and text[at] == '[':
                start = _after_space(text, at + 1)
                _, end = decoder.raw_decode(text, start)
                return text[start:end].encode('utf-8')
            _, at = decoder.raw_decode(text, at)
            at = _after_space(text, at)
            more = text[at] == ','
    except (ValueError, IndexError):
        raise CheckFailure('a page body holds no first item') from None
    raise CheckFailure('a page body holds no items array')


def _after_space(text, at):
    return JSON_SPACE.match(text, at).end()


def current_alias_problems(profile, value):
    """Every alias of a served `current` body (top level, car and settings) equals its replacement, but the two named exceptions."""
    aliases = profile.profile['deprecated_aliases']
    problems = alias_mismatches(value, aliases['current'].items(), ('active_route_miles_to_arrival',))
    car = value.get('car')
    if car is not None:
        problems += alias_mismatches(car, aliases['car'].items(), ('model',))
        problems += alias_mismatches(car.get('settings', {}), aliases['settings'].items())
    return problems


# ---------------------------------------------------------------------------
# Readiness (the 1.3.1 correction)
# ---------------------------------------------------------------------------
READINESS_ID = 'hub-http-v1@1.3.1'
READINESS_ROOT = DEFAULT_PROFILE.with_name('1.3.1')
READINESS_DIGEST = 'd7a0d695a7286f9497e512d0e4dbea0894d094c64abae36e4a21c9e445d53766'


def readiness_contract(parent, root=READINESS_ROOT):
    """The correction supplements the frozen default and the opt-in drives profile."""
    correction = verify_bundle(root, identity=READINESS_ID, required={'profile.json', 'ready.schema.json', 'cases.json', 'openapi.json'})
    if (correction['profile_sha256'] != READINESS_DIGEST
            or correction['wire_profile_id'] != PROFILE_ID
            or correction['base_profile_sha256'] != parent['profile_sha256']):
        raise ContractError('unexpected readiness profile or parent')
    return read_json(root / correction['body_schema'])


def _check_readiness(profile):
    document = readiness_contract(profile.info)
    Draft202012Validator.check_schema(document)
    for case in read_json(READINESS_ROOT / 'cases.json'):
        headers = {'Content-Type': 'application/json', 'Cache-Control': 'no-store'} if 'json' in case else {}
        raw = json.dumps(case['json']).encode() if 'json' in case else b''
        if (not validate_raw(profile, 'ready', case['status'], headers, raw)) != case['valid']:
            raise CheckFailure('unexpected readiness result for ' + case['id'])


# ---------------------------------------------------------------------------
# Offline alias check
# ---------------------------------------------------------------------------
def _check_aliases(profile):
    """C6 R51 (a), R58 (e): every alias is a deprecated property naming its replacement, which has the same schema and requiredness."""
    resources = profile.document('resources.schema.json')['$defs']
    declared = profile.profile['deprecated_aliases']
    car = resources['current']['properties']['car']['anyOf'][0]
    definitions = {'current': resources['current'], 'car': car, 'settings': car['properties']['settings'],
                   **{item: resources[item] for item in HISTORY_ITEMS}}
    if set(declared) - {'exceptions', 'rule'} != set(definitions):
        raise CheckFailure('the declared alias tables differ from the schema definitions')
    for name, definition in definitions.items():
        found = {old for old, schema in definition['properties'].items() if schema.get('deprecated') is True}
        if found != set(declared[name]):
            raise CheckFailure('deprecated properties of ' + name + ' differ from the declared aliases')
        for old, new in declared[name].items():
            schema = definition['properties'][old]
            if new not in definition['properties'] or (old in definition['required']) != (new in definition['required']):
                raise CheckFailure('alias ' + name + '.' + old + ' and its replacement differ in requiredness')
            plain = {key: value for key, value in schema.items() if key not in ('deprecated', 'description')}
            if plain != definition['properties'][new] and (name, old) != ('car', 'model'):
                raise CheckFailure('alias ' + name + '.' + old + ' and its replacement differ in schema')
            text = schema.get('description', '')
            if new not in text or (old not in EXCEPTIONS.get(name, ()) and text != ALIAS_DESCRIPTION.format(new)):
                raise CheckFailure('alias ' + name + '.' + old + ' does not name its replacement')
    cases = {case['id']: case for case in profile.document('cases.json')['cases']}
    for case_id, item in (('drive-aliases', 'drive'), ('charge-aliases', 'charge'), ('position-aliases', 'position'), ('charge-sample-aliases', 'charge_sample')):
        pairs = [(pair['alias'], pair['replacement']) for pair in cases[case_id]['aliases']]
        if sorted(pairs) != sorted(declared[item].items()):
            raise CheckFailure('case ' + case_id + ' does not list the declared aliases')
    current_case = cases['current-aliases']
    listed = {}
    for pair in current_case['aliases']:
        listed.setdefault(pair['scope'], []).append((pair['alias'], pair['replacement']))
    if {scope: sorted(pairs) for scope, pairs in listed.items()} != {scope: sorted(declared[scope].items()) for scope in ('current', 'car', 'settings')}:
        raise CheckFailure('case current-aliases does not list the declared aliases')
    if sorted(current_case['exceptions']) != sorted(declared['exceptions']):
        raise CheckFailure('case current-aliases does not name the declared exceptions')
    for name, item in (('drive', 'drive'), ('drives', 'drive'), ('charge', 'charge'), ('charges', 'charge'), ('positions', 'position'),
                       ('charge-samples', 'charge_sample')):
        value = read_json(profile.root / 'examples' / (name + '.json'))
        for entry in value.get('items', [value]):
            if alias_mismatches(entry, declared[item].items()):
                raise CheckFailure('example ' + name + ' holds an alias that differs from its replacement')
    if current_alias_problems(profile, read_json(profile.root / 'examples/current.json')):
        raise CheckFailure('the current example holds an alias that differs from its replacement')


OFFLINE_CHECKS = (*checks.OFFLINE_CHECKS, ('readiness-1.3.1', _check_readiness), ('aliases', _check_aliases))


# ---------------------------------------------------------------------------
# Native cases that 1.3.0 added
# ---------------------------------------------------------------------------
class NativeRun(checks.NativeRun):
    execution_order = EXECUTION_ORDER

    # -- aliases and full pages (C6 R51 (a), R58, ST-S48) -------------------------
    def case_current_aliases(self):
        """Every alias of the current body (top level, car and settings) equals its replacement, but the two named exceptions, which must be present."""
        _, value = self.call('current', 'current', 'GET', '/v1/vehicles/' + self.inputs['vehicle_id'] + '/current', status=200, bearer=self.inputs['bearer'])
        car = value.get('car')
        self.require_data('a vehicle whose current body carries a car with its settings', isinstance(car, dict) and isinstance(car.get('settings'), dict))
        scopes = {'current': value, 'car': car, 'settings': car['settings']}
        exceptions = {'current': EXCEPTIONS['current'], 'car': EXCEPTIONS['car'], 'settings': ()}
        for pair in self.by_id['current-aliases']['aliases']:
            problems = alias_mismatches(scopes[pair['scope']], [(pair['alias'], pair['replacement'])], exceptions[pair['scope']])
            if problems:
                raise CheckFailure('current aliases: ' + pair['scope'] + ': ' + problems[0])

    def alias_case(self, case_id, step, items):
        pairs = [(pair['alias'], pair['replacement']) for pair in self.by_id[case_id]['aliases']]
        self.require_data(step + ' for the supplied identifiers', items)
        for item in items:
            problems = alias_mismatches(item, pairs)
            if problems:
                raise CheckFailure(step + ': ' + problems[0])

    def case_drive_aliases(self):
        _, value = self.call('drive', 'drive', 'GET', self.path('drive', drive=self.inputs['drive_id']), status=200, bearer=self.inputs['bearer'])
        self.alias_case('drive-aliases', 'drive', [value])

    def case_charge_aliases(self):
        _, value = self.call('charge', 'charge', 'GET', self.path('charge', charge=self.inputs['charge_id']), status=200, bearer=self.inputs['bearer'])
        self.alias_case('charge-aliases', 'charge', [value])

    def case_position_aliases(self):
        _, value = self.page('position aliases', 'drive_positions', limit=3)
        self.alias_case('position-aliases', 'position', value['items'])

    def case_charge_sample_aliases(self):
        _, value = self.page('sample aliases', 'charge_samples', limit=3)
        self.alias_case('charge-sample-aliases', 'charge sample', value['items'])

    def full_page(self, step, kind, **owner):
        """The first page at the largest limit ends at the byte cap with a complete last item and a cursor, and the cursor continues with the next item."""
        maximum = self.profile.routes[kind]['limit']['max']
        first_response, first = self.page(step + ' first page', kind, limit=maximum, **owner)  # the byte cap and every item's completeness are checked by validate_raw
        if first['next_cursor'] is None or len(first['items']) >= maximum:
            raise NotRun('data: ' + step + ' with more items than fit in one page of 1 MiB')
        second_response, second = self.page(step + ' second page', kind, limit=maximum, cursor=first['next_cursor'], **owner)
        self.require_data(step + ' second page', second['items'])
        # The first page ends at the byte cap: the next item, which the second page starts with, would not have fitted after it (a separator and its bytes).
        if len(first_response.body) + 1 + len(first_item_bytes(second_response.body)) <= MAX_BYTES:
            raise CheckFailure(step + ': the first page ends before the byte cap')
        problems = check_sequence(self.profile, kind, [first, second])
        if problems:
            raise CheckFailure(step + ': ' + problems[0])
        expected = [item['id'] for item in first['items']] + [item['id'] for item in second['items'][:50]]
        small, found, query = max(1, len(first['items']) // 4), [], {}
        while len(found) < len(expected):  # the same items read in smaller pages: nothing is skipped or served twice at the byte cap
            _, value = self.page(step + ' smaller pages', kind, limit=small, **query, **owner)
            found += [item['id'] for item in value['items']]
            if value['next_cursor'] is None:
                break
            query = {'cursor': value['next_cursor']}
        if found[:len(expected)] != expected:
            raise CheckFailure(step + ': the page at the byte cap skips or repeats an item')

    def case_drives_full_page(self):
        self.full_page('drives', 'drives', vehicle=self.inputs['full_page_vehicle_id'])

    def case_charges_full_page(self):
        self.full_page('charges', 'charges', vehicle=self.inputs['full_page_vehicle_id'])

    def case_positions_full_page(self):
        self.full_page('positions', 'drive_positions', vehicle=self.inputs['full_page_vehicle_id'], drive=self.inputs['full_page_drive_id'])

    def case_charge_samples_full_page(self):
        self.full_page('charge samples', 'charge_samples', vehicle=self.inputs['full_page_vehicle_id'], charge=self.inputs['full_page_charge_id'])


# ---------------------------------------------------------------------------
# Profile and entry points
# ---------------------------------------------------------------------------
class Profile(checks.Profile):
    """The loaded 1.3.0 profile directory."""
    profile_id = PROFILE_ID
    previous_profile = 'hub-http-v1@1.2.0'
    default_root = DEFAULT_PROFILE
    required_case_ids = REQUIRED_CASE_IDS
    input_kinds = INPUT_KINDS
    bodyless_ready_omits_content_type = True
    offline_checks = OFFLINE_CHECKS
    native_run = NativeRun

    def readiness_validator(self, strict):
        key = ('readiness', strict)
        if key not in self._validators:
            document = readiness_contract(self.info or verify_bundle(self.root))
            if strict:
                document = strict_variant(document)
            self._validators[key] = Draft202012Validator(document, format_checker=FormatChecker())
        return self._validators[key]


as_profile = partial(checks.as_profile, Profile)
validate_raw = partial(checks.validate_raw, Profile)
check_offline = partial(checks.check_offline, Profile)
run_native = partial(checks.run_native, Profile)
summarize = partial(checks.summarize, PROFILE_ID)
run = partial(checks.run, Profile)
main = partial(checks.main, Profile)


def check_sync_discovery(profile, unselected, selected, *, sync_headers, serves_live_overlay):
    """Compare two discoveries of the same Hub with the same HTTP options.

    Pass each x-teslatlas-sync-profile field value separately, including duplicates.
    The selected Sync 1.6 and 1.7 extensions append a specific list to HTTP 1.3.
    Check the original document independently. No extension relaxes its token
    grammar or changes any of its fields.
    """
    profile = as_profile(profile)
    validator = profile.reference_validator(profile.body_reference('discovery'))
    problems = schema_problems(validator, unselected)
    problems += check_discovery(unselected, profile_id=PROFILE_ID, tokens=profile.profile['capabilities'])
    if problems:
        return problems
    if not isinstance(selected, dict) or not isinstance(selected.get('capabilities'), list):
        return ['selected discovery lacks a capability list']
    base = unselected['capabilities']
    actual = selected['capabilities']
    if len(actual) > profile.profile['capability_grammar']['max_items']:
        return ['selected discovery exceeds the capability limit']
    extension = []
    if 'sync.packs' in base and len(sync_headers) == 1:
        if sync_headers[0] == 'hub-sync-v1@1.6.0':
            extension = ['sync.pack_bundle']
        elif sync_headers[0] == 'hub-sync-v1@1.7.0':
            extension = ['sync.pack_bundle', 'sync.live_wait']
            if serves_live_overlay:
                extension.append('sync.live')
    if actual != base + extension:
        return ['selected discovery capabilities differ from the negotiated list']
    # Compare JSON types too (in Python True == 1). The plain document has
    # already passed both the schema and the capability-advertisement rules.
    plain = {**selected, 'capabilities': base}
    if json.dumps(plain, sort_keys=True) != json.dumps(unselected, sort_keys=True):
        return ['selected discovery changed the HTTP document']
    return []


if __name__ == '__main__':
    sys.exit(main())
