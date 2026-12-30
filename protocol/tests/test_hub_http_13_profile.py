"""Independent hub-http-v1@1.3.0 contract tests; no Hub implementation is imported.

The profile directory is the base minor (hub-http-v1@1.2.0) plus the changes of C6 R47 to R49, R58, R61, R62, R66 and R75. Every expected list is
written out literally here, so the builder cannot agree with itself. The native cases run against an in-memory client that follows the contract,
and against variants of it that each break one rule.
"""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from jsonschema import Draft202012Validator  # noqa: E402

from conformance import hub_http_13 as conf  # noqa: E402

PROFILE = ROOT / 'profiles/hub-http-v1/1.3.0'
BASE = ROOT / 'profiles/hub-http-v1/1.2.0'
GENERATOR = ROOT / 'tools/build_hub_http_profile_13.py'
PROFILE_ID = 'hub-http-v1@1.3.0'
# The checksum list of the published 1.2.0 profile, which this minor never edits.
BASE_SHA256SUMS_DIGEST = '7aa26deeaa9052bc77e0a6f58b89422fa21ef0ec2fd53cec1adab0361db5f7e1'
I64_MAX = 2 ** 63 - 1

HISTORY_RENAMES = {  # C6 R58 (a)
    'drive': [
        ('start_date_ms', 'started_at_ms'), ('end_date_ms', 'ended_at_ms'), ('start_ideal_range_km', 'start_ideal_battery_range_km'),
        ('end_ideal_range_km', 'end_ideal_battery_range_km'), ('start_rated_range_km', 'start_battery_range_km'),
        ('end_rated_range_km', 'end_battery_range_km'), ('start_geofence', 'start_geofence_name'), ('end_geofence', 'end_geofence_name'),
        ('speed_max', 'speed_max_kmh'), ('power_max', 'power_max_kw'), ('power_min', 'power_min_kw'), ('outside_temp_avg', 'outside_temp_avg_c'),
        ('inside_temp_avg', 'inside_temp_avg_c'), ('ascent', 'ascent_m'), ('descent', 'descent_m')],
    'charge': [
        ('start_date_ms', 'started_at_ms'), ('end_date_ms', 'ended_at_ms'), ('start_ideal_range_km', 'start_ideal_battery_range_km'),
        ('end_ideal_range_km', 'end_ideal_battery_range_km'), ('start_rated_range_km', 'start_battery_range_km'),
        ('end_rated_range_km', 'end_battery_range_km'), ('geofence', 'geofence_name'), ('billing_type', 'tariff_type'),
        ('cost_per_unit', 'tariff_rate'), ('session_fee', 'tariff_session_fee'), ('charge_energy_added', 'charge_energy_added_kwh'),
        ('outside_temp_avg', 'outside_temp_avg_c')],
    'position': [('date_ms', 'timestamp_ms'), ('speed', 'speed_kmh'), ('odometer', 'odometer_km'), ('rated_battery_range_km', 'battery_range_km')],
    'charge_sample': [('ideal_range_km', 'ideal_battery_range_km'), ('rated_range_km', 'battery_range_km')]}
NEW_CASES = ['current-aliases', 'drive-aliases', 'charge-aliases', 'position-aliases', 'charge-sample-aliases',
             'drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page']
BASE_CASE_COUNT = 50


def load(name, root=PROFILE):
    return json.loads((Path(root) / name).read_text(encoding='utf-8'))


def reseal(root):
    root = Path(root)
    lines = [hashlib.sha256(path.read_bytes()).hexdigest() + '  ' + path.relative_to(root).as_posix() + '\n'
             for path in sorted(item for item in root.rglob('*') if item.is_file() and item.name != 'SHA256SUMS')]
    (root / 'SHA256SUMS').write_text(''.join(lines))


class BuilderTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location('build_hub_http_profile_13', GENERATOR)
        cls.builder = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.builder)

    def test_c6_profile_builder_round_trip(self):
        # The builder reads the 1.2.0 tree, writes the 1.3.0 tree, and the committed tree is byte for byte what it writes.
        result = subprocess.run([sys.executable, str(GENERATOR), '--check'], capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        digest = hashlib.sha256((PROFILE / 'SHA256SUMS').read_bytes()).hexdigest()
        self.assertEqual(result.stdout.decode().strip(), PROFILE_ID + ' sha256=' + digest)
        files = self.builder.bundle()
        on_disk = {path.relative_to(PROFILE).as_posix() for path in PROFILE.rglob('*') if path.is_file() and path.name != 'SHA256SUMS'}
        self.assertEqual(set(files), on_disk)
        for name, data in files.items():
            self.assertEqual((PROFILE / name).read_bytes(), data, name)
        listed = {line.split('  ', 1)[1]: line.split('  ', 1)[0] for line in (PROFILE / 'SHA256SUMS').read_text().splitlines()}
        self.assertEqual(set(listed), on_disk)
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((PROFILE / name).read_bytes()).hexdigest(), digest, name)

    def test_the_builder_reads_the_base_and_never_writes_it(self):
        sums = (BASE / 'SHA256SUMS').read_bytes()
        self.assertEqual(hashlib.sha256(sums).hexdigest(), BASE_SHA256SUMS_DIGEST)
        for line in sums.decode().splitlines():
            digest, name = line.split('  ', 1)
            self.assertEqual(hashlib.sha256((BASE / name).read_bytes()).hexdigest(), digest, name)
        self.assertEqual(self.builder.BASE, BASE)
        self.assertEqual(self.builder.ROOT, PROFILE)

    def test_the_builder_check_detects_a_stale_edited_or_extra_file(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name) / '1.3.0'
        shutil.copytree(PROFILE, root)
        original = self.builder.ROOT
        self.addCleanup(setattr, self.builder, 'ROOT', original)
        self.builder.ROOT = root
        argv = sys.argv
        self.addCleanup(setattr, sys, 'argv', argv)
        sys.argv = ['build', '--check']
        self.builder.main()  # an exact copy passes
        (root / 'cases.json').write_text((root / 'cases.json').read_text().replace('"drive-aliases"', '"drive-aliases-x"'))
        with self.assertRaises(SystemExit):
            self.builder.main()
        shutil.rmtree(root)
        shutil.copytree(PROFILE, root)
        (root / 'extra.json').write_text('{}\n')
        with self.assertRaises(SystemExit):
            self.builder.main()


class ReadinessTests(unittest.TestCase):
    """C6 ST-S54 (a): nothing of the collection minor, and every readiness entry equals the base."""

    def test_existing_credential_store_outage_is_a_readiness_response(self):
        profile = conf.Profile()
        body = b'{"status":"not_ready","reason":"credential_store_error"}'
        headers = {'Content-Type': 'application/json', 'Cache-Control': 'no-store'}
        self.assertEqual(conf.validate_raw(profile, 'ready', 503, headers, body), [])
        self.assertEqual(conf.validate_raw(profile, 'ready', 503, {}, b''), [])
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, headers, b''))
        self.assertTrue(conf.validate_raw(profile, 'ready', 200, headers, body))
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, headers, body.replace(b'error', b'unknown')))
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, {}, body))
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, headers, b'{"status":"ready"}'))

    def test_readiness_correction_is_reproducible_and_bound_to_the_frozen_profile(self):
        subprocess.run([sys.executable, str(ROOT / 'tools/build_hub_http_readiness.py'), '--check'],
                       capture_output=True, check=True)
        parent = conf.verify_bundle()
        corrected = conf.readiness_contract(parent)
        Draft202012Validator.check_schema(corrected)
        original = load('resources.schema.json')['$defs']['ready']
        reasons = original['oneOf'][1]['properties']['reason']['enum']
        self.assertNotIn('credential_store_error', reasons)
        reasons.append('credential_store_error')
        self.assertEqual(original['oneOf'], corrected['oneOf'])
        root = conf.READINESS_ROOT
        responses = load('openapi.json', root)['paths']['/readyz']['get']['responses']
        for index, status in enumerate(('200', '503')):
            self.assertEqual(responses[status]['content']['application/json']['schema'],
                             {'$ref': f'ready.schema.json#/oneOf/{index}'})
        self.assertTrue(responses['503']['x-empty-body-allowed'])
        example = load('examples/credential-store-error.json', root)
        self.assertTrue(Draft202012Validator(corrected['oneOf'][1]).is_valid(example))
        self.assertFalse(Draft202012Validator(corrected['oneOf'][0]).is_valid(example))
        self.assertEqual(len(load('cases.json', root)), 13)
        self.assertEqual(len({case['id'] for case in load('cases.json', root)}), 13)
        with self.assertRaises(conf.ContractError):
            conf.readiness_contract(dict(parent, profile_sha256='0' * 64))
        with tempfile.TemporaryDirectory() as temp:
            bad = Path(temp) / 'correction'
            shutil.copytree(root, bad)
            with (bad / 'ready.schema.json').open('a') as target:
                target.write(' ')
            with self.assertRaises(conf.ContractError):
                conf.readiness_contract(parent, bad)

    def test_correction_keeps_server_strictness_and_forward_compatible_readers(self):
        profile = conf.Profile()
        headers = {'Content-Type': 'application/json', 'Cache-Control': 'no-store'}
        body = b'{"status":"not_ready","reason":"credential_store_error","other":true}'
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, headers, body, strict=True))
        self.assertEqual(conf.validate_raw(profile, 'ready', 503, headers, body, strict=False), [])

    def test_recorder_freshness_is_accepted_only_on_current(self):
        from conformance import hub_http_12

        headers = {'content-type': 'application/json', 'cache-control': 'no-store'}
        fields = {'recorderLastWroteMs': 1_700_000_000_000, 'recorderStale': True,
                  'recorderStatusReason': 'recorder_stale'}
        for validator, root in [(hub_http_12, BASE), (conf, PROFILE)]:
            profile = validator.Profile(root)
            for kind in ('ready', 'current'):
                with self.subTest(profile=root.name, resource=kind):
                    old = load(f'examples/{kind}.json', root)
                    self.assertEqual(validator.validate_raw(profile, kind, 200, headers, json.dumps(old).encode()), [])
                    extended = {**old, **fields}
                    if kind == 'ready':
                        self.assertTrue(validator.validate_raw(profile, kind, 200, headers, json.dumps(extended).encode()))
                        continue
                    # Older clients validate the known fields of this same frozen schema.
                    legacy_schema = profile.reference_validator(profile.body_reference(kind), False)
                    self.assertTrue(legacy_schema.is_valid(extended))
                    self.assertEqual(validator.validate_raw(profile, kind, 200, headers, json.dumps(extended).encode()), [])
                    extended['recorderStatusReason'] = 'no_new_data'
                    self.assertEqual(validator.validate_raw(profile, kind, 200, headers, json.dumps(extended).encode()), [])
                    extended['recorderStale'] = False
                    self.assertEqual(validator.validate_raw(profile, kind, 200, headers, json.dumps(extended).encode()),
                                     ['invalid recorder freshness'])


class OfflineTests(unittest.TestCase):
    def test_offline_checks_pass_and_include_the_alias_check(self):
        results = conf.check_offline()
        self.assertEqual([item['status'] for item in results], ['passed'] * len(results), results)
        self.assertIn('offline/aliases', [item['case_id'] for item in results])
        self.assertIn('offline/readiness-1.3.1', [item['case_id'] for item in results])

    def test_the_alias_check_reports_each_defect(self):
        def check(change):
            temp = tempfile.TemporaryDirectory()
            self.addCleanup(temp.cleanup)
            root = Path(temp.name) / '1.3.0'
            shutil.copytree(PROFILE, root)
            for name, edit in change.items():
                document = json.loads((root / name).read_text())
                edit(document)
                (root / name).write_text(json.dumps(document, indent=2, sort_keys=True) + '\n')
            reseal(root)
            return {item['case_id']: item['status'] for item in conf.check_offline(root)}['offline/aliases']

        def resources(change):
            return {'resources.schema.json': lambda d: change(d['$defs'])}
        self.assertEqual(check({}), 'passed')
        self.assertEqual(check(resources(lambda defs: defs['drive']['properties']['ascent'].pop('deprecated'))), 'failed')
        self.assertEqual(check(resources(lambda defs: defs['drive']['properties']['ascent'].__setitem__('description', 'Deprecated.'))), 'failed')
        self.assertEqual(check(resources(lambda defs: defs['drive']['properties'].__setitem__('ascent_m', {'type': 'string'}))), 'failed')
        self.assertEqual(check(resources(lambda defs: defs['drive']['required'].remove('ascent_m'))), 'failed')
        self.assertEqual(check({'cases.json': lambda d: d['cases'][-5]['aliases'].pop()}), 'failed')
        self.assertEqual(check({'cases.json': lambda d: next(c for c in d['cases'] if c['id'] == 'current-aliases')['aliases'].pop()}), 'failed')
        self.assertEqual(check({'cases.json': lambda d: next(c for c in d['cases'] if c['id'] == 'current-aliases')['exceptions'].pop()}), 'failed')
        self.assertEqual(check({'examples/drive.json': lambda d: d.__setitem__('ascent_m', 7)}), 'failed')
        self.assertEqual(check({'examples/current.json': lambda d: d.__setitem__('speed_kmh', 7)}), 'failed')


# ---------------------------------------------------------------------------
# The new native cases against an in-memory client
# ---------------------------------------------------------------------------
VEHICLE = '11111111-1111-4111-8111-111111111111'
FIRST_TIME = 1_788_566_000_000
CAP_ITEMS = 40  # the number of items that fit in the byte cap of the in-memory Hub: every item is padded to the same size, so 40 fit and a 41st would not
EARLY_ITEMS = 20  # a Hub that cuts its pages at half the cap
ITEM_BYTES = (conf.MAX_BYTES - 700) // CAP_ITEMS
TOTAL = 130


def compact(value):
    return json.dumps(value, separators=(',', ':'))


def padded(kind, value):
    """The item grown through one free text member to exactly ITEM_BYTES compact bytes, so the byte cap cuts a page at a known item count."""
    member = {'drives': ('start_address',), 'charges': ('address',), 'drive_positions': ('elevation_provenance', 'dataset'), 'charge_samples': ('charge_cable',)}[kind]
    if len(member) == 2:
        value[member[0]] = {'source': 'vehicle', 'dataset': '', 'dataset_version': None, 'tile': None}
        target = value[member[0]]
    else:
        target = value
    target[member[-1]] = ''
    target[member[-1]] = 'x' * (ITEM_BYTES - len(compact(value).encode()))
    return value


def item_for(kind, number):
    """One synthetic item of a page route; every alias holds its replacement's value."""
    if kind == 'drives':
        value = json.loads((PROFILE / 'examples/drive.json').read_text())
        start = FIRST_TIME - number * 1000
        value.update(id=number, started_at_ms=start, start_date_ms=start, ended_at_ms=start + 100, end_date_ms=start + 100)
    elif kind == 'charges':
        value = json.loads((PROFILE / 'examples/charges.json').read_text())['items'][0]
        start = FIRST_TIME - number * 1000
        value.update(id=number, started_at_ms=start, start_date_ms=start, ended_at_ms=start + 100, end_date_ms=start + 100)
    elif kind == 'drive_positions':
        value = json.loads((PROFILE / 'examples/positions.json').read_text())['items'][0]
        value.update(id=number, drive_id=7, timestamp_ms=FIRST_TIME + number, date_ms=FIRST_TIME + number)
    else:
        value = json.loads((PROFILE / 'examples/charge-samples.json').read_text())['items'][0]
        value.update(id=number, charge_id=9, timestamp_ms=FIRST_TIME + number)
    return padded(kind, value)


class StubClient:
    """What a Hub of this profile answers to the new cases, in memory; `fault` selects one defect and `spell` rewrites the JSON text of a page."""

    KINDS = {'drives': (1, 'drives'), 'charges': (2, 'charges'), 'drive_positions': (3, 'drive_positions'), 'charge_samples': (4, 'charge_samples')}

    def __init__(self, profile, fault=None, total=TOTAL, spell=None):
        self.profile, self.fault, self.total, self.spell = profile, fault, total, spell
        self.requests = 0

    def response(self, status, document):
        text = json.dumps(document, separators=(',', ':'))
        if self.spell is not None and 'items' in document:
            text = self.spell(text)
        body = text.encode()
        headers = {'content-type': 'application/json', 'cache-control': 'no-store', 'etag': '"' + hashlib.sha256(body).hexdigest() + '"'}
        return conf.Response(status, headers, body)

    def cursor(self, kind, last):
        payload = bytes([1, self.KINDS[kind][0]]) + bytes.fromhex(VEHICLE.replace('-', ''))
        scope = {'drive_positions': 7, 'charge_samples': 9}.get(kind, 0)
        key_a = last['started_at_ms'] if kind in ('drives', 'charges') else last['timestamp_ms']
        import struct
        payload += struct.pack('>qqqqq', scope, 0, I64_MAX, key_a, last['id'])
        return 'tqp1.' + payload.hex() + '.' + '0' * 64

    def exchange(self, method, path, *, bearer=None, body=None, headers=None):
        self.requests += 1
        route, _, query = path.partition('?')
        options = dict(part.split('=', 1) for part in query.split('&') if part)
        segments = route.strip('/').split('/')
        if segments[-1] == 'current':
            return self.response(200, self.current())
        if len(segments) == 4:
            kind = segments[3]
        elif len(segments) == 6:
            kind = 'drive_positions' if segments[3] == 'drives' else 'charge_samples'
        elif len(segments) == 5:  # one drive or one charge
            kind = segments[3]
            value = item_for(kind, int(segments[4]))
            if self.fault == 'alias':
                value[HISTORY_RENAMES['drive' if kind == 'drives' else 'charge'][12 if kind == 'drives' else 0][0]] = 'wrong'
            if self.fault == 'missing':
                value.pop('started_at_ms')
            return self.response(200, value)
        else:
            raise AssertionError(path)
        limit = int(options.get('limit', self.profile.routes[kind]['limit']['default']))
        after = 0
        if 'cursor' in options:
            from conformance.hub_http_13 import decode_cursor
            after = decode_cursor(options['cursor'])['key_b']
        cut = min(limit, (EARLY_ITEMS if self.fault == 'early' else CAP_ITEMS) if limit > 60 else limit)
        numbers = [number for number in range(after + 1, self.total + 1)][:cut]
        if self.fault == 'skip' and limit > 60 and after:
            numbers = numbers[1:]
        if self.fault == 'repeat' and limit > 60 and after:
            numbers = [after] + numbers[:-1]
        items = [item_for(kind, number) for number in numbers]
        if self.fault == 'alias' and kind in ('drive_positions', 'charge_samples') and items:
            items[0]['speed_kmh' if kind == 'drive_positions' else 'battery_range_km'] = -1
        last = numbers[-1] if numbers else after
        more = bool(items) and last < self.total
        if kind in ('drive_positions', 'charge_samples') and limit > 60 and self.fault == 'no_cursor':
            more = False
        return self.response(200, {'items': items, 'next_cursor': self.cursor(kind, items[-1]) if more else None})

    def current(self):
        document = json.loads((PROFILE / 'examples/current.json').read_text())
        document['vehicle_id'] = VEHICLE
        if self.fault == 'current':
            document['speed'] = 5
        if self.fault == 'current_car':
            document['car']['source_vid'] = 5
        if self.fault == 'current_settings':
            document['car']['settings']['enabled'] = not document['car']['settings']['collection_enabled']
        if self.fault == 'miles_exception':  # the one alias that keeps its own value may differ, but must be present
            document['active_route_miles_to_arrival'] = 99.5
        if self.fault == 'model_exception':
            document['car']['model'] = 'stored text'
        if self.fault == 'missing_alias':
            del document['car']['settings']['battery_lfp']
        if self.fault == 'model_missing':
            del document['car']['model']
        if self.fault == 'no_car':
            document['car'] = None
        return document


def native_run(fault=None, total=TOTAL, inputs=None, spell=None):
    profile = conf.Profile(PROFILE)
    given = {'bearer': 'a' * 64, 'vehicle_id': VEHICLE, 'drive_id': 7, 'charge_id': 9, 'full_page_vehicle_id': VEHICLE,
             'full_page_drive_id': 7, 'full_page_charge_id': 9}
    given.update(inputs or {})
    run = conf.NativeRun(profile, {'inputs': given, 'endpoint': 'https://127.0.0.1:1', 'certificate_path': '/x', 'tls_pin': None}, client=StubClient(profile, fault, total, spell))
    run.advertised = None
    for case_id in NEW_CASES + ['current-success']:
        run.execute(case_id)
    return {case_id: result['status'] for case_id, result in run.results.items()}, run


FULL_PAGE_CASES = ('drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page')
# Valid spellings of the start of a page that a compact serialiser does not write. Each stands for `{"items":[`.
SPELLINGS = {
    'a space before the bracket': '{"items": [',
    'a space after the bracket': '{"items":[ ',
    'a space before the colon': '{"items" :[',
    'line breaks and tabs': '\r\n{\n\t"items"\t:\n\t[\r\n\t\t',
    'an escaped key': '{"\\u0069tems":[',
}


def spelled(start):
    def spell(text):
        if not text.startswith('{"items":['):
            raise AssertionError('the page no longer starts with its items')
        return start + text[len('{"items":['):]
    return spell


class FirstItemTests(unittest.TestCase):
    """The first item is measured as the Hub wrote it, wherever valid JSON puts it."""

    def test_the_first_item_keeps_its_own_spelling(self):
        # Serialising the parsed item again would change the decimal, the escape, the spacing and the length of the non-ASCII text.
        item = '{ "id": 1.50e0, "name": "Zürich \\u00e9 🚗", "nested": {"items": [[1], {"a": "]}"}]} }'
        for name, start in SPELLINGS.items():
            for end in (']}', ' ]}', ' , {"id":2} ] , "next_cursor" : null }\n'):
                with self.subTest(start=name, end=end):
                    self.assertEqual(conf.first_item_bytes((start + item + end).encode()), item.encode())

    def test_only_the_top_level_items_member_counts(self):
        body = '{"note":"\\"items\\":[9]","other":{"items":[8]},"list":[{"items":[7]}],"next_cursor":null , "items":[6,5]}'
        self.assertEqual(conf.first_item_bytes(body.encode()), b'6')

    def test_a_body_without_a_first_item_fails(self):
        for body, message in (('{}', 'no first item'), ('[]', 'no items array'), ('{"other":{"items":[1]}}', 'no items array'),
                              ('{"items":{"items":[1]}}', 'no items array'), ('{"items":[]}', 'no first item'), ('{"items": [ ]}', 'no first item'),
                              ('{"items":[', 'no first item'), ('{"items"', 'no first item'), ('', 'no first item')):
            with self.subTest(body=body), self.assertRaisesRegex(conf.CheckFailure, message):
                conf.first_item_bytes(body.encode())


class NativeCaseTests(unittest.TestCase):
    def test_a_hub_that_follows_the_contract_passes_every_new_case_and_the_current_alias_check(self):
        statuses, run = native_run()
        self.assertEqual(statuses, {case_id: 'passed' for case_id in NEW_CASES + ['current-success']}, run.results)

    def test_a_fixture_that_fits_in_one_page_is_not_run_never_passed(self):
        statuses, run = native_run(total=30)
        for case_id in ('drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page'):
            self.assertEqual(statuses[case_id], 'not_run', case_id)
            self.assertTrue(run.results[case_id]['missing'][0].startswith('data: '))
        for case_id in ('drive-aliases', 'position-aliases'):
            self.assertEqual(statuses[case_id], 'passed')

    def test_every_defect_of_an_alias_is_reported(self):
        statuses, _ = native_run('alias')
        self.assertEqual(statuses['drive-aliases'], 'failed')
        self.assertEqual(statuses['charge-aliases'], 'failed')
        self.assertEqual(statuses['position-aliases'], 'failed')
        self.assertEqual(statuses['charge-sample-aliases'], 'failed')
        statuses, _ = native_run('missing')
        self.assertEqual(statuses['drive-aliases'], 'failed')
        self.assertEqual(statuses['charge-aliases'], 'failed')

    def test_an_alias_that_differs_on_the_current_body_fails_the_current_alias_case_only(self):
        for fault in ('current', 'current_car', 'current_settings'):
            statuses, run = native_run(fault)
            self.assertEqual(statuses['current-aliases'], 'failed', fault)
            self.assertIn('current aliases', run.results['current-aliases']['detail'], fault)
            self.assertEqual(statuses['current-success'], 'passed', fault)  # the base case is the 1.2.0 one: the body is valid, only an alias is wrong
        for fault in ('missing_alias', 'model_missing'):
            statuses, _ = native_run(fault)
            self.assertEqual(statuses['current-aliases'], 'failed', fault)

    def test_the_two_exceptions_may_differ_from_their_replacements_but_must_be_present(self):
        for fault in ('miles_exception', 'model_exception'):
            statuses, run = native_run(fault)
            self.assertEqual(statuses['current-aliases'], 'passed', (fault, run.results['current-aliases']))
        statuses, _ = native_run('model_missing')
        self.assertEqual(statuses['current-aliases'], 'failed')

    def test_a_current_body_without_a_car_is_not_run_never_passed(self):
        statuses, run = native_run('no_car')
        self.assertEqual(statuses['current-aliases'], 'not_run')
        self.assertTrue(run.results['current-aliases']['missing'][0].startswith('data: '))

    def test_a_page_that_skips_repeats_or_loses_its_cursor_at_the_byte_cap_fails_each_full_page_case(self):
        for fault in ('skip', 'repeat'):
            statuses, run = native_run(fault)
            for case_id in ('drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page'):
                self.assertEqual(statuses[case_id], 'failed', (fault, case_id, run.results[case_id]))
        statuses, _ = native_run('no_cursor')
        self.assertEqual(statuses['positions-full-page'], 'not_run')
        self.assertEqual(statuses['charge-samples-full-page'], 'not_run')

    def test_a_hub_that_cuts_its_pages_before_the_byte_cap_fails_each_full_page_case(self):
        statuses, run = native_run('early')
        for case_id in ('drives-full-page', 'charges-full-page', 'positions-full-page', 'charge-samples-full-page'):
            self.assertEqual(statuses[case_id], 'failed', (case_id, run.results[case_id]))
            self.assertIn('before the byte cap', run.results[case_id]['detail'], case_id)
        # The same pages cut by the cap itself pass: the first page leaves no room for the next item.
        statuses, _ = native_run()
        self.assertEqual({statuses[case_id] for case_id in ('drives-full-page', 'positions-full-page')}, {'passed'})

    def test_the_byte_cap_is_exact_whatever_the_spacing(self):
        # Trailing spaces, which are valid JSON, bring a page of 20 items to the size that leaves room for exactly one more item, then to one byte more.
        room = conf.MAX_BYTES - 1 - ITEM_BYTES
        start = spelled(SPELLINGS['a space before the bracket'])
        for size, status in ((room, 'failed'), (room + 1, 'passed')):
            statuses, run = native_run('early', spell=lambda text: start(text).ljust(size))
            for case_id in FULL_PAGE_CASES:
                self.assertEqual(statuses[case_id], status, (size - room, case_id, run.results[case_id]))
                if status == 'failed':
                    self.assertIn('before the byte cap', run.results[case_id]['detail'], case_id)

    def test_the_new_cases_are_in_the_execution_order_and_have_methods(self):
        for case_id in NEW_CASES:
            self.assertIn(case_id, conf.EXECUTION_ORDER)
            self.assertTrue(hasattr(conf.NativeRun, 'case_' + case_id.replace('-', '_')), case_id)
        self.assertEqual(set(conf.EXECUTION_ORDER), {case['id'] for case in load('cases.json')['cases']})
        self.assertEqual(len(conf.EXECUTION_ORDER), BASE_CASE_COUNT + 9)


class RunnerTests(unittest.TestCase):
    def test_the_runner_runs_this_profile_by_name_and_refuses_to_mix_it(self):
        result = subprocess.run([str(ROOT / 'conformance/run'), '--profile', PROFILE_ID, '--json'], capture_output=True, timeout=120)
        summary = json.loads(result.stdout.decode().splitlines()[-1])
        self.assertEqual(summary['profile_id'], PROFILE_ID)
        self.assertEqual((summary['failed'], summary['runs']), (0, 13 + BASE_CASE_COUNT + 9))
        mixed = subprocess.run([str(ROOT / 'conformance/run'), '--profile', PROFILE_ID, '--profile', 'hub-sync-v1@1.3.0'], capture_output=True, timeout=120)
        self.assertEqual(mixed.returncode, 2)
        self.assertIn('must run separately', mixed.stdout.decode())

    def test_the_base_profile_still_runs_by_name(self):
        result = subprocess.run([str(ROOT / 'conformance/run'), '--profile', 'hub-http-v1@1.2.0', '--json'], capture_output=True, timeout=120)
        summary = json.loads(result.stdout.decode().splitlines()[-1])
        self.assertEqual((summary['profile_id'], summary['failed']), ('hub-http-v1@1.2.0', 0))


if __name__ == '__main__':
    unittest.main()
