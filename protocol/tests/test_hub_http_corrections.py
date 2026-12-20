# SPDX-License-Identifier: Apache-2.0
"""Offline conformance checks for the HTTP correction supplements."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import unittest

from jsonschema import Draft202012Validator
from openapi_spec_validator import validate as validate_openapi
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[1]
PROFILES = ROOT / 'profiles/hub-http-v1'
P130, P131, P140 = PROFILES / '1.3.0', PROFILES / '1.3.1', PROFILES / '1.4.0'
P132, P141 = PROFILES / '1.3.2', PROFILES / '1.4.1'

# SHA-256 of every pre-existing SHA256SUMS file, written out literally.
FROZEN = {
    '1.2.0': '7aa26deeaa9052bc77e0a6f58b89422fa21ef0ec2fd53cec1adab0361db5f7e1',
    '1.3.0': '28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221',
    '1.3.1': 'd7a0d695a7286f9497e512d0e4dbea0894d094c64abae36e4a21c9e445d53766',
    '1.4.0': '1ecd37c1bc00f17aae00fcda0325b318153cfa61cd91cdbc5e519457b86cd0c2',
}
REASONS = [
    'catalogue_unavailable', 'lifecycle_quarantined', 'published_content_unservable',
    'collector_absent', 'collector_stale', 'collector_auth_terminal', 'credential_store_error',
]


def load(path):
    return json.loads(path.read_bytes())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


# ------------------------------------------------------------------ validation

def validator(ref_schema, *documents):
    registry = Registry().with_resources([(d['$id'], Resource.from_contents(d)) for d in documents])
    return Draft202012Validator(ref_schema, registry=registry).is_valid


def ref(document, pointer):
    return {'$ref': document['$id'] + '#' + pointer}


def apply_mutations(document, mutations):
    document = copy.deepcopy(document)
    for mutation in mutations:
        parts = mutation['path'].lstrip('/').split('/')
        target = document
        for part in parts[:-1]:
            target = target[int(part)] if isinstance(target, list) else target[part]
        if mutation['op'] == 'set':
            target[parts[-1]] = mutation['value']
        elif mutation['op'] == 'delete':
            del target[parts[-1]]
        else:
            raise AssertionError(mutation)
    return document


def generator():
    spec = importlib.util.spec_from_file_location('build_hub_http_corrections',
                                                  ROOT / 'tools/build_hub_http_corrections.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# ------------------------------------------------------------------ tests

class PublishedBytesTests(unittest.TestCase):
    def test_existing_profiles_keep_every_digest_byte(self):
        for version, expected in FROZEN.items():
            directory = PROFILES / version
            self.assertEqual(sha(directory / 'SHA256SUMS'), expected, version)
            for line in (directory / 'SHA256SUMS').read_text('ascii').splitlines():
                digest, name = line.split('  ', 1)
                self.assertEqual(sha(directory / name), digest, f'{version}/{name}')

    def test_openapi_references_resolve_from_the_bundle(self):
        for target in (P132, P141):
            with self.subTest(version=target.name):
                path = target / "openapi.json"
                validate_openapi(load(path), base_uri=path.as_uri())

    def test_generator_output_equals_the_checked_in_files(self):
        module = generator()
        for target, files in zip((P132, P141), module.build()):
            actual = {p.relative_to(target).as_posix(): p.read_bytes() for p in target.rglob('*') if p.is_file()}
            self.assertEqual(actual, files, target.name)

    def test_checksums_cover_every_file_and_match(self):
        for directory in (P132, P141):
            listed = {}
            for line in (directory / 'SHA256SUMS').read_text('ascii').splitlines():
                digest, name = line.split('  ', 1)
                listed[name] = digest
            files = sorted(p.relative_to(directory).as_posix() for p in directory.rglob('*')
                           if p.is_file() and p.name != 'SHA256SUMS')
            self.assertEqual(sorted(listed), files)
            self.assertEqual(sorted(listed), list(listed), 'SHA256SUMS is sorted')
            for name, digest in listed.items():
                self.assertEqual(sha(directory / name), digest, name)

    def test_generator_refuses_a_changed_base(self):
        module = generator()
        with self.assertRaises(ValueError):
            module.pinned(P130, '0' * 64)

    def test_supplements_never_reuse_a_base_file_name_with_other_bytes_in_the_base(self):
        # The corrected files are new files in new directories; the bases are untouched.
        self.assertNotEqual(sha(P132 / 'auth.schema.json'), sha(P130 / 'auth.schema.json'))
        self.assertNotEqual(sha(P132 / 'cases.json'), sha(P131 / 'cases.json'))


class IdentityTests(unittest.TestCase):
    def test_132_is_self_describing_and_pins_its_bases(self):
        profile = load(P132 / 'profile.json')
        self.assertEqual(profile['profile_id'], 'hub-http-v1@1.3.2')
        self.assertEqual(profile['wire_profile_id'], 'hub-http-v1@1.3.0')
        self.assertEqual(profile['base_profile_sha256'], FROZEN['1.3.0'])
        self.assertEqual(profile['supplements']['hub-http-v1@1.3.1']['sha256sums_sha256'], FROZEN['1.3.1'])
        self.assertEqual(profile['license'], 'Apache-2.0')
        self.assertIn('None', profile['negotiation'])
        self.assertEqual(set(profile['corrections']), {'claim_request', 'sync_scoping', 'readiness'})

    def test_141_is_self_describing_and_pins_its_bases(self):
        profile = load(P141 / 'profile.json')
        self.assertEqual(profile['profile_id'], 'hub-http-v1@1.4.1')
        self.assertEqual(profile['wire_profile_id'], 'hub-http-v1@1.4.0')
        self.assertEqual(profile['base_profile_sha256'], FROZEN['1.4.0'])
        self.assertEqual(profile['supplements']['hub-http-v1@1.3.0']['sha256sums_sha256'], FROZEN['1.3.0'])
        self.assertEqual(profile['supplements']['hub-http-v1@1.3.2']['sha256sums_sha256'], sha(P132 / 'SHA256SUMS'))
        self.assertEqual(set(profile['corrections']), {'drives_page'})


class ClaimRequestTests(unittest.TestCase):
    def setUp(self):
        self.new = load(P132 / 'auth.schema.json')
        self.old = load(P130 / 'auth.schema.json')
        self.accepts = validator(ref(self.new, '/$defs/claim_request'), self.new)
        self.old_accepts = validator(ref(self.old, '/$defs/claim_request'), self.old)

    def test_additional_metadata_is_ignored_not_rejected(self):
        example = load(P132 / 'examples/claim-request-additive.json')
        limit = load(P132 / 'profile.json')['corrections']['claim_request']['max_request_bytes']
        self.assertEqual(limit, 4096)
        self.assertLessEqual(len(json.dumps(example).encode('utf-8')), limit)
        self.assertTrue(self.accepts(example))
        self.assertGreater(len(example), 2)
        self.assertFalse(self.old_accepts(example), '1.3.0 was stricter than the Hub')
        self.assertIs(self.new['$defs']['claim_request']['additionalProperties'], True)
        for value in (None, 1, 'x', [1], {'a': 1}):
            self.assertTrue(self.accepts({'secret': 's', 'device_name': 'n', 'extra': value}))

    def test_the_two_read_members_stay_strict(self):
        good = {'secret': 's', 'device_name': 'Synthetic phone', 'extra': 1}
        self.assertTrue(self.accepts(good))
        bad = [
            {'device_name': 'n', 'extra': 1},
            {'secret': 's', 'extra': 1},
            dict(good, secret=1),
            dict(good, secret=None),
            dict(good, device_name=''),
            dict(good, device_name=7),
            dict(good, device_name='x' * 129),
            dict(good, device_name='a\u0000b'),
            dict(good, device_name='a\u007fb'),
            dict(good, device_name='a\u009fb'),
            dict(good, secret='s' * 65537),
            [],
            'secret',
        ]
        for index, instance in enumerate(bad):
            self.assertFalse(self.accepts(instance), index)

    def test_only_additional_properties_and_description_differ_from_1_3_0(self):
        new = copy.deepcopy(self.new['$defs']['claim_request'])
        old = copy.deepcopy(self.old['$defs']['claim_request'])
        del new['additionalProperties'], new['description'], old['additionalProperties']
        self.assertEqual(new, old)
        self.assertIn('ignored', self.new['$defs']['claim_request']['description'])


class SyncScopingTests(unittest.TestCase):
    @staticmethod
    def classify(headers):
        """Independent statement of the selector rule."""
        if 'x-teslatlas-sync-profile' not in headers:
            return 'legacy'
        if (headers['x-teslatlas-sync-profile'] in ('hub-sync-v1@1.3.0', 'hub-sync-v1@1.4.0')
                and headers.get('x-teslatlas-supported-schemas') == '2.1,2.2'):
            return 'current'
        return 'unsupported'

    def setUp(self):
        self.schema = load(P132 / 'sync-scoping.schema.json')
        self.case_ok = validator(ref(self.schema, '/$defs/case'), self.schema)
        self.cases = load(P132 / 'sync-scoping-cases.json')

    def test_every_case_matches_the_selector_and_the_signature_rule(self):
        self.assertGreaterEqual(len(self.cases), 8)
        for case in self.cases:
            consistent = self.case_ok(case) and self.classify(case['request_headers']) == case['selection']
            self.assertEqual(consistent, case['valid'], case['id'])
        self.assertEqual({c['selection'] for c in self.cases}, {'legacy', 'current', 'unsupported'})
        self.assertGreaterEqual(sum(not c['valid'] for c in self.cases), 4)

    def test_negative_cases_fail_for_the_stated_reason(self):
        by_id = {c['id']: c for c in self.cases}
        wrong_signature = ['negative-current-with-header-signature', 'negative-legacy-with-embedded-signature',
                           'negative-unsupported-signed']
        for name in wrong_signature:
            self.assertFalse(self.case_ok(by_id[name]), name)
        wrong_selector = by_id['negative-legacy-selector-present']
        self.assertTrue(self.case_ok(wrong_selector))
        self.assertNotEqual(self.classify(wrong_selector['request_headers']), wrong_selector['selection'])

    def test_schema_rejects_malformed_cases(self):
        base = self.cases[0]
        for mutation in ({'selection': 'old'}, {'manifest_signature': 'trailer'}, {'valid': 'yes'},
                         {'request_headers': {'x': 1}}):
            self.assertFalse(self.case_ok(dict(base, **mutation)), mutation)
        broken = dict(base)
        del broken['id']
        self.assertFalse(self.case_ok(broken))

    def test_document_scopes_the_old_instructions_to_legacy(self):
        doc = load(P132 / 'sync-scoping.json')
        self.assertEqual(doc['profile_id'], 'hub-http-v1@1.3.2')
        self.assertIn('no x-teslatlas-sync-profile header', doc['selector']['legacy'])
        self.assertIn('x-teslatlas-manifest-signature', doc['legacy_only']['manifest_signature'])
        self.assertIn('Full snapshots only', doc['legacy_only']['schema_2_2_delivery'])
        self.assertIn('no x-teslatlas-manifest-signature header', doc['current']['manifest_signature'])
        self.assertIn('hub-sync-v1 profile', doc['current']['delivery'])
        self.assertIn('does not read x-teslatlas-sync-profile', doc['not_profile_selected']['rule'])
        # The 1.3.0 file is untouched and still carries the unscoped text.
        old = load(P130 / 'sync-regression.json')
        self.assertIn('Full snapshots only', old['schema_2_2']['delivery'])
        self.assertNotIn('legacy', old['schema_2_2']['delivery'].lower())


class ReadinessTests(unittest.TestCase):
    def setUp(self):
        self.schema = load(P132 / 'ready.schema.json')
        self.ready = validator(ref(self.schema, '/$defs/ready_200'), self.schema)
        self.not_ready = validator(ref(self.schema, '/$defs/not_ready_503'), self.schema)
        self.cases = load(P132 / 'cases.json')

    def judge(self, case):
        """Independent statement of the readiness wire rule."""
        body = None if case.get('empty') else case.get('json')
        type_ = case.get('content_type')
        if case['status'] == 200:
            return not case.get('empty') and type_ == 'application/json' and self.ready(body)
        if case['status'] == 503:
            if case.get('empty'):
                return type_ is None
            return type_ == 'application/json' and self.not_ready(body)
        return False

    def test_cases_agree_with_the_wire_rule(self):
        for case in self.cases:
            self.assertEqual(self.judge(case), case['valid'], case['id'])
        ids = {c['id'] for c in self.cases}
        self.assertIn('timeout-503-empty', ids)
        self.assertIn('empty-503-with-content-type', ids)

    def test_reasons_equal_the_1_3_1_reasons_and_cases_cover_each(self):
        self.assertEqual(self.schema['$defs']['not_ready_503']['properties']['reason']['enum'], REASONS)
        old = load(P131 / 'ready.schema.json')
        self.assertEqual(old['oneOf'][1]['properties']['reason']['enum'], REASONS)
        covered = {c['json']['reason'] for c in self.cases if c['valid'] and 'reason' in c.get('json', {})}
        self.assertEqual(covered, set(REASONS))

    def test_distinct_bodies_each_reject_the_other(self):
        self.assertTrue(self.ready({'status': 'ready'}))
        self.assertFalse(self.ready({'status': 'not_ready', 'reason': 'collector_stale'}))
        self.assertFalse(self.ready({'status': 'ready', 'reason': 'collector_stale'}))
        self.assertFalse(self.ready({}))
        self.assertTrue(self.not_ready({'status': 'not_ready', 'reason': 'collector_stale'}))
        self.assertFalse(self.not_ready({'status': 'ready'}))
        self.assertFalse(self.not_ready({'status': 'not_ready'}))
        self.assertFalse(self.not_ready({'status': 'not_ready', 'reason': 'other'}))
        for name in ('ready-200', 'not-ready-503'):
            example = load(P132 / f'examples/{name}.json')
            self.assertTrue(self.ready(example) if name == 'ready-200' else self.not_ready(example))
            self.assertFalse(self.not_ready(example) if name == 'ready-200' else self.ready(example))

    def test_still_compatible_with_every_1_3_1_case(self):
        for old in load(P131 / 'cases.json'):
            case = {'status': old['status'], 'valid': old['valid']}
            if 'json' in old:
                case.update(json=old['json'], content_type='application/json')
            else:
                case['empty'] = True
            self.assertEqual(self.judge(case), old['valid'], old['id'])

    def test_openapi_uses_one_schema_per_status_and_only_503_may_be_empty(self):
        responses = load(P132 / 'openapi.json')['paths']['/readyz']['get']['responses']
        self.assertEqual(sorted(responses), ['200', '503'])
        ok = responses['200']['content']['application/json']['schema']['$ref']
        bad = responses['503']['content']['application/json']['schema']['$ref']
        self.assertEqual(ok, 'ready.schema.json#/$defs/ready_200')
        self.assertEqual(bad, 'ready.schema.json#/$defs/not_ready_503')
        self.assertNotEqual(ok, bad)
        self.assertNotIn('x-empty-body-allowed', responses['200'])
        self.assertIs(responses['503']['x-empty-body-allowed'], True)
        self.assertIs(responses['503']['x-empty-body-has-content-type'], False)
        for pointer in (ok, bad):
            self.assertIn(pointer.split('#')[1].rsplit('/', 1)[1], self.schema['$defs'])
        self.assertNotIn('oneOf', self.schema)


class DrivesPageTests(unittest.TestCase):
    def setUp(self):
        self.page = load(P141 / 'drives-page.schema.json')
        self.coverage = load(P140 / 'drive-elevation-coverage.schema.json')
        self.resources = load(P130 / 'resources.schema.json')
        self.accepts = validator(ref(self.page, '/$defs/drives_page_1_4_0'), self.page, self.coverage, self.resources)
        self.accepts_130 = validator(ref(self.resources, '/$defs/drives'), self.resources)
        self.example = load(P141 / 'examples/drives-page.json')
        self.cases = load(P141 / 'cases.json')

    def test_example_covers_every_item_and_each_state(self):
        items = self.example['items']
        self.assertEqual([i['elevation_coverage'] for i in items], ['complete', 'partial', 'unknown'])
        self.assertEqual([(i['ascent'], i['descent']) for i in items], [(20, 5), (7, 3), (None, None)])
        for item in items:
            self.assertEqual((item['ascent'], item['descent']), (item['ascent_m'], item['descent_m']))
        self.assertTrue(self.accepts(self.example))

    def test_every_case_matches_its_declared_outcome(self):
        cases = self.cases['cases']
        self.assertGreaterEqual(sum(not c['valid'] for c in cases), 6)
        for case in cases:
            base = load(P141 / case['base'])
            page = apply_mutations(base, case.get('mutations', []))
            self.assertEqual(self.accepts(page), case['valid'], case['id'])

    def test_a_1_3_0_page_is_rejected_when_negotiated_but_still_valid_unnegotiated(self):
        plain = copy.deepcopy(self.example)
        for item in plain['items']:
            del item['elevation_coverage']
        self.assertFalse(self.accepts(plain))
        self.assertTrue(self.accepts_130(plain))
        self.assertTrue(self.accepts_130(self.example), 'additive member tolerated by the 1.3.0 page')

    def test_one_uncovered_item_anywhere_fails_the_page(self):
        for index in range(3):
            page = copy.deepcopy(self.example)
            del page['items'][index]['elevation_coverage']
            self.assertFalse(self.accepts(page), index)

    def test_page_size_limit_is_the_1_3_0_limit(self):
        item = self.example['items'][0]
        self.assertTrue(self.accepts({'items': [item] * 500, 'next_cursor': None}))
        self.assertFalse(self.accepts({'items': [item] * 501, 'next_cursor': None}))
        self.assertEqual(self.cases['max_items'], 500)
        for cursor in ('', 'c' * 4097, 7):
            self.assertFalse(self.accepts({'items': [], 'next_cursor': cursor}), cursor)

    @staticmethod
    def selected_page(request_headers):
        values = request_headers.get('x-teslatlas-http-profile', [])
        return '1.4.1' if values == ['hub-http-v1@1.4.0'] else '1.3.0'

    def test_negotiation_cases_follow_the_single_exact_header_rule(self):
        negotiation = self.cases['negotiation']
        self.assertEqual({n['page'] for n in negotiation}, {'1.3.0', '1.4.1'})
        for case in negotiation:
            self.assertEqual(self.selected_page(case['request_headers']), case['page'], case['id'])

    def test_openapi_selects_the_page_by_header_and_keeps_route_parameters(self):
        api = load(P141 / 'openapi.json')
        self.assertEqual(list(api['paths']), ['/v1/vehicles/{vehicle_id}/drives'])
        operation = api['paths']['/v1/vehicles/{vehicle_id}/drives']['get']
        schema = operation['responses']['200']['content']['application/json']['schema']
        self.assertEqual(schema, {'$ref': 'drives-page.schema.json#/$defs/drives_page_1_4_0'})
        header = [p for p in operation['parameters'] if p['name'] == 'x-teslatlas-http-profile']
        self.assertEqual(len(header), 1)
        self.assertEqual((header[0]['in'], header[0]['required'], header[0]['schema']['const']),
                         ('header', True, 'hub-http-v1@1.4.0'))
        names = {p['name'] for p in operation['parameters']}
        self.assertTrue({'vehicle_id', 'from_ms', 'to_ms', 'limit', 'cursor'} <= names)

    def test_1_4_0_item_schema_and_cases_are_not_replaced(self):
        self.assertEqual(self.coverage['$defs']['drive_1_4_0']['required'], ['elevation_coverage'])
        self.assertEqual(load(P141 / 'profile.json')['wire_profile_id'], 'hub-http-v1@1.4.0')


if __name__ == '__main__':
    unittest.main()
