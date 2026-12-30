"""Independent hub-http-v1@1.2.0 contract tests; no Hub implementation is imported.

Part one checks the generated profile directory against the G2-0a specification, with every
expected list written out literally here so the generator cannot agree with itself. Part two runs
the native conformance cases against an in-memory fake Hub that follows the contract, and against
variants of it that each break one rule.
"""
import contextlib
import copy
import hashlib
import hmac
import http.client
import importlib.util
import io
import json
import os
from pathlib import Path
import re
import shutil
import socket
import socketserver
import ssl
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata
import unittest
from unittest import mock
import urllib.parse
import uuid

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from conformance import hub_http_12 as conf  # noqa: E402

PROFILE = ROOT / 'profiles/hub-http-v1/1.2.0'
GENERATOR = ROOT / 'tools/build_hub_http_profile_12.py'
PROFILE_ID = 'hub-http-v1@1.2.0'
I64_MAX = 2 ** 63 - 1
I64_MIN = -(2 ** 63)

CAPABILITIES = ['query.vehicles', 'query.current', 'query.drives', 'query.charges', 'query.charge.samples', 'query.positions',
                'query.enrichment', 'sync.packs', 'auth.revoke']
PAGE_LIMITS = {'drives': (100, 1, 500), 'drive_positions': (1000, 1, 2048), 'charges': (100, 1, 500), 'charge_samples': (1000, 1, 2048)}
PAGE_ORDER = {'drives': (['start_date_ms', 'id'], 'descending'), 'drive_positions': (['date_ms', 'id'], 'ascending'),
              'charges': (['start_date_ms', 'id'], 'descending'), 'charge_samples': (['timestamp_ms', 'id'], 'ascending')}
# The 503 shape of every route (the handler time budget makes an empty 503 possible on all of them), written out literally.
SHAPES_503 = {
    'discovery': 'empty_or_error', 'health': 'empty', 'ready': 'empty_or_ready', 'vehicles': 'empty', 'current': 'empty', 'drives': 'empty_or_error',
    'claim': 'empty', 'rotate': 'empty', 'drive': 'empty_or_error', 'drive_positions': 'empty_or_error', 'charges': 'empty_or_error',
    'charge': 'empty_or_error', 'charge_samples': 'empty_or_error', 'revoke': 'empty'}
CASE_IDS = [
    'discovery-success', 'health-success', 'ready-success', 'vehicles-success', 'current-success', 'drives-success', 'claim-success',
    'rotate-success', 'invalid_limit', 'invalid_time_range', 'invalid_query', 'invalid_cursor', 'drive-conditional', 'pairing-replay',
    'missing-bearer', 'bad-bearer', 'rotated-bearer-grace-valid', 'rotation-lost-response-retry', 'cursor-time-binding', 'later-current',
    'scenario-page-2', 'scenario-page-3', 'current-empty', 'current-unknown', 'rotated-bearer-valid',
    'drive-success', 'drive-unknown', 'positions-success', 'positions-empty', 'positions-keyset-three-pages', 'charges-success',
    'charges-empty', 'charge-success', 'charge-unknown', 'malformed-identifier-404', 'charge-samples-success', 'page-conditional', 'cursor-kind-binding',
    'cursor-vehicle-binding', 'cursor-scope-binding', 'cursor-window-binding', 'page-byte-cap', 'ungranted-vehicle-404',
    'ungranted-vehicles-list', 'ungranted-pack-404', 'revoke-then-401', 'revoke-again-401', 'rotation-grace-same-successor',
    'rotation-after-grace-401', 'discovery-profile']
SENTENCE = 'A retry of rotate with the prior bearer during the grace window returns the same successor; it never issues a different token.'


def load(name):
    return json.loads((PROFILE / name).read_text(encoding='utf-8'))


def example(name):
    return load('examples/' + name + '.json')


def run_script(*arguments, **options):
    return subprocess.run([sys.executable, *map(str, arguments)], capture_output=True, **options)


def reseal(root):
    """Rewrite SHA256SUMS of a scratch copy so a deliberate edit reaches the check under test."""
    root = Path(root)
    lines = []
    for path in sorted(item for item in root.rglob('*') if item.is_file() and item.name != 'SHA256SUMS'):
        lines.append(hashlib.sha256(path.read_bytes()).hexdigest() + '  ' + path.relative_to(root).as_posix() + '\n')
    (root / 'SHA256SUMS').write_text(''.join(lines))


class Scratch(unittest.TestCase):
    def scratch_profile(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name) / '1.2.0'
        shutil.copytree(PROFILE, root)
        return root

    def edit(self, root, name, change):
        document = json.loads((root / name).read_text())
        change(document)
        (root / name).write_text(json.dumps(document, indent=2, sort_keys=True) + '\n')
        reseal(root)


# ---------------------------------------------------------------------------
# Generator and bundle integrity
# ---------------------------------------------------------------------------
class GeneratorTests(Scratch):
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location('build_hub_http_profile_12', GENERATOR)
        cls.generator = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.generator)

    def test_generator_check_is_byte_identical_and_prints_the_digest_line(self):
        result = run_script(GENERATOR, '--check')
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        digest = hashlib.sha256((PROFILE / 'SHA256SUMS').read_bytes()).hexdigest()
        self.assertEqual(result.stdout.decode().strip(), PROFILE_ID + ' sha256=' + digest)

    def test_json_text_writes_del_and_the_c1_controls_as_escapes_and_leaves_other_text_raw(self):
        value = {'a': 'x\x00\x1f\x7f\x80\x85\x9f\u00a0\u00e9\u2028\U0001f697'}
        raw = self.generator.json_text(value)
        self.assertEqual(raw, b'{\n  "a": "x\\u0000\\u001f\\u007f\\u0080\\u0085\\u009f\xc2\xa0\xc3\xa9\xe2\x80\xa8\xf0\x9f\x9a\x97"\n}\n')
        self.assertEqual(json.loads(raw), value)  # the escape and the character are the same JSON string
        self.assertEqual(self.generator.json_text({'b': 1, 'a': [1.5]}), json.dumps({'b': 1, 'a': [1.5]}, ensure_ascii=False, sort_keys=True, indent=2).encode() + b'\n')

    def run_main(self, root, *arguments):
        output = io.StringIO()
        with mock.patch.object(self.generator, 'ROOT', root), mock.patch.object(sys, 'argv', ['build', *arguments]), contextlib.redirect_stdout(output):
            self.generator.main()
        return output.getvalue()

    def test_check_detects_stale_missing_and_unexpected_files(self):
        root = self.scratch_profile()
        self.assertIn('sha256=', self.run_main(root, '--check'))
        (root / 'cases.json').write_bytes((root / 'cases.json').read_bytes() + b' ')
        with self.assertRaisesRegex(SystemExit, 'cases.json'):
            self.run_main(root, '--check')
        shutil.rmtree(root)
        shutil.copytree(PROFILE, root)
        (root / 'examples/health.json').unlink()
        with self.assertRaisesRegex(SystemExit, 'examples/health.json'):
            self.run_main(root, '--check')
        shutil.rmtree(root)
        shutil.copytree(PROFILE, root)
        (root / 'stray.json').write_text('{}')
        with self.assertRaisesRegex(SystemExit, 'unexpected stray.json'):
            self.run_main(root, '--check')


class BundleClosureTests(Scratch):

    def test_verify_bundle_accepts_the_profile_and_binds_the_digest(self):
        info = conf.verify_bundle(PROFILE)
        self.assertEqual(info['profile_id'], PROFILE_ID)
        self.assertEqual(info['profile_sha256'], hashlib.sha256((PROFILE / 'SHA256SUMS').read_bytes()).hexdigest())

    def test_verify_bundle_rejects_every_kind_of_drift(self):
        cases = {
            'extra file': lambda root: (root / 'extra.json').write_text('{}'),
            'extra example': lambda root: (root / 'examples/extra.json').write_text('{}'),
            'missing file': lambda root: (root / 'examples/health.json').unlink(),
            'altered file': lambda root: (root / 'cases.json').write_bytes((root / 'cases.json').read_bytes() + b'\n'),
            'symbolic link': lambda root: (root / 'link.json').symlink_to(root / 'profile.json'),
            'nested manifest': lambda root: (root / 'examples/SHA256SUMS').write_text(''),
            'traversal entry': lambda root: (root / 'SHA256SUMS').write_text((root / 'SHA256SUMS').read_text() + '0' * 64 + '  ../outside.json\n'),
            'duplicate entry': lambda root: (root / 'SHA256SUMS').write_text((root / 'SHA256SUMS').read_text() + (root / 'SHA256SUMS').read_text().splitlines()[0] + '\n'),
            'missing final newline': lambda root: (root / 'SHA256SUMS').write_text((root / 'SHA256SUMS').read_text().rstrip('\n')),
            'upper-case digest': lambda root: (root / 'SHA256SUMS').write_text((root / 'SHA256SUMS').read_text().upper().replace('  ', '  ', 1)),
        }
        for label, mutate in cases.items():
            with self.subTest(label):
                root = self.scratch_profile()
                mutate(root)
                with self.assertRaises(conf.ContractError):
                    conf.verify_bundle(root)

    def test_strict_json_rejects_duplicates_nan_non_utf8_bom_and_trailing_data(self):
        for raw in (b'{"a":1,"a":2}', b'{"a":NaN}', b'{"a":Infinity}', b'{"a":1e999}', b'\xff\xfe{}', b'\xef\xbb\xbf{}', b'{} {}', b'{', b''):
            with self.subTest(raw=raw):
                with self.assertRaises(conf.ContractError):
                    conf.strict_json(raw)
        self.assertEqual(conf.strict_json(b'{"a":[1,2.5,"x"]}'), {'a': [1, 2.5, 'x']})
        self.assertEqual(conf.strict_json(b'{"a":5.0}'), {'a': 5})


# ---------------------------------------------------------------------------
# Profile content, literally from the specification
# ---------------------------------------------------------------------------
class ProfileContentTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = load('profile.json')
        cls.routes = {route['kind']: route for route in cls.profile['routes']}

    def test_the_claim_route_lists_413_as_extractor_text_and_says_how_the_limit_is_met(self):
        route = self.routes['claim']
        self.assertEqual(route['statuses'], [200, 400, 401, 404, 413, 415, 422, 503])
        self.assertEqual(route['responses']['413'], 'text')
        # the 413 belongs to a JSON body: the extractor checks the Content-Type first (application/json or any application/*+json), so another type is 415 whatever the size
        self.assertIn('A request body of a JSON media type (application/json or application/*+json) over 4096 bytes is answered 413', route['request_limit'])
        self.assertIn('before the claim is attempted', route['request_limit'])
        self.assertIn('Content-Type is missing or is not a JSON media type (application/json or application/*+json) is 415 whatever its size', route['request_limit'])
        self.assertNotIn('is not application/json', route['request_limit'])
        # a claim is never retried automatically, and a refusal before the claim was attempted leaves the invitation usable
        for phrase in ('Never retry a claim automatically after an empty 503, a timeout or a lost response', 'single use', 'may already have consumed it',
                       'A 400, 413, 415 or 422 answer means the claim was not attempted'):
            self.assertIn(phrase, route['retry'])
        self.assertEqual(self.profile['max_claim_request_bytes'], 4096)
        operation = load('openapi.json')['paths']['/v1/pairings/{pairing_id}/claim']['post']
        self.assertEqual(operation['requestBody']['x-max-request-bytes'], 4096)
        response = operation['responses']['413']
        self.assertEqual(response['content'], {'text/plain': {'schema': {'type': 'string', 'maxLength': 65536}}})
        self.assertIn('4096 byte limit', response['description'])
        self.assertIn('claim is not attempted', response['description'])
        self.assertIn('of a JSON media type (application/json or application/*+json)', response['description'])
        self.assertIn('Content-Type is missing or is not a JSON media type (application/json or application/*+json), whatever the size of the body',
                      operation['responses']['415']['description'])
        self.assertNotIn('is not application/json', operation['responses']['415']['description'])
        for phrase in ('device_name', 'empty, over 128 UTF-8 bytes or with a control character', 'the invitation is not consumed', 'bounded text/plain'):
            self.assertIn(phrase, operation['responses']['422']['description'])
        for phrase in ('Never retry a claim automatically', 'single use', 'handler time budget'):
            self.assertIn(phrase, operation['responses']['503']['description'])
        profile = conf.Profile(PROFILE)
        text = {'content-type': 'text/plain; charset=utf-8'}
        self.assertEqual(conf.validate_raw(profile, 'claim', 413, text, b'Failed to buffer the request body: length limit exceeded'), [])
        self.assertEqual(conf.validate_raw(profile, 'claim', 413, {'content-type': 'application/json'}, b'{}'), ['expected extractor text error'])
        self.assertEqual(conf.validate_raw(profile, 'claim', 413, text, b''), ['expected extractor text error'])
        for kind in set(self.routes) - {'claim'}:  # only the claim route reads a body through an extractor
            self.assertNotIn(413, self.routes[kind]['statuses'], kind)

    def test_path_identifiers_are_signed_64_bit_and_probe_to_the_not_found_json(self):
        identifiers = self.profile['path_identifiers']
        self.assertIn('signed 64-bit integer >= 1', identifiers['drive_id'])
        self.assertIn('signed 64-bit integer >= 1', identifiers['charge_id'])
        self.assertIn('404', identifiers['invalid'])
        self.assertIn('never 400', identifiers['invalid'])
        document = load('openapi.json')
        # a segment that percent-decodes to invalid UTF-8 (the framework of the Hub answers 400 text/plain before the handler, so before the bearer check)
        undecodable = identifiers['undecodable']
        for phrase in ('%FF', 'not valid UTF-8', 'after the bearer check', 'never 400 and never a framework text/plain body',
                       'a request without a valid bearer is 401 whatever its path segments'):
            self.assertIn(phrase, undecodable['rule'])
        self.assertTrue(undecodable['after_bearer_check'])
        self.assertEqual(undecodable['answers'], {
            'current': 'empty 404', 'json_routes': '404 JSON vehicle_not_found for a malformed vehicle_id, drive_not_found or charge_not_found for a malformed drive_id or charge_id',
            'sync_manifest': 'empty 404', 'sync_noop': 'empty 404', 'pack': 'empty 404',
            'other_sync_routes': 'changes-since, signing-keys and prepared-artefacts answer as access.sync_routes.routes[].malformed_vehicle_id says'})
        self.assertIn('is 401 whatever its vehicle_id, drive_id, charge_id or object_name', self.profile['unauthorized']['path_segments'])
        self.assertIn('invalid UTF-8', self.profile['unauthorized']['path_segments'])
        # the nil UUID is well formed and no vehicle can have it: an unknown vehicle, never 503
        nil = identifiers['nil_vehicle_id']
        self.assertEqual(nil['value'], '00000000-0000-0000-0000-000000000000')
        self.assertIn('unknown vehicle', nil['rule'])
        # not an absolute: a 503 for another reason (the handler time budget, the authentication store) can still happen to any request
        self.assertIn('its value never causes a 503', nil['rule'])
        self.assertIn('handler time budget', nil['rule'])
        self.assertNotIn('never 503.', nil['rule'])
        self.assertEqual(nil['answers'], {'current': 'empty 404', 'json_routes': '404 JSON vehicle_not_found', 'sync_manifest': '404 JSON vehicle_not_found',
                                          'sync_noop': '404 JSON vehicle_not_found'})
        for path in ('/v1/vehicles/{vehicle_id}/current', '/v1/vehicles/{vehicle_id}/drives/{drive_id}'):
            vehicle = next(item for item in document['paths'][path]['get']['parameters'] if item['name'] == 'vehicle_id')
            for phrase in ('percent-decodes to invalid UTF-8', 'the nil UUID', 'unknown vehicle', 'never 400', 'Any value that does not parse as a UUID',
                           'lowercase hyphenated form', 'the only form this profile specifies', 'upper case, no hyphens, braces or urn:uuid:', 'must not rely on'):
                self.assertIn(phrase, vehicle['description'])
            self.assertNotIn('Any other value', vehicle['description'])  # the pattern admits only the lowercase hyphenated form; the Hub's parser admits more
        description = next(item for item in document['paths']['/v1/vehicles/{vehicle_id}/drives/{drive_id}']['get']['parameters'] if item['name'] == 'drive_id')['description']
        for phrase in ('percent-decodes to invalid UTF-8', 'in plain decimal form', 'the only form this profile specifies', 'a plus sign or leading zeros',
                       'Any value that does not parse as a signed 64-bit decimal integer >= 1 (non-numeric, zero, negative or out of range)', 'never 400'):
            self.assertIn(phrase, description)
        self.assertNotIn('Any other value', description)
        self.assertNotIn('Any value that does not parse as a decimal integer >= 1', description)  # 9223372036854775808 is a decimal integer >= 1: out of range must be named
        for parameter in ('drive_id', 'charge_id'):  # every OpenAPI path that takes one says it
            carrying = [(path, found) for path, item in document['paths'].items() for operation in item.values() for found in operation.get('parameters', [])
                        if found['name'] == parameter]
            self.assertTrue(carrying, parameter)
            for path, found in carrying:
                self.assertIn('(non-numeric, zero, negative or out of range)', found['description'], path)
        # the cases probe a decimal integer >= 1 that is out of range, so the parameter text has to cover it (R5-text-N2)
        self.assertEqual(conf.UNKNOWN_IDENTIFIERS, ('abc', '0', '-1', '9223372036854775808', '%FF'))
        self.assertGreater(int('9223372036854775808'), I64_MAX)
        # only the specified spellings are promised: the Hub's parsers accept more, and a client must not rely on the others being refused
        for phrase in ('lowercase hyphenated form of a vehicle_id', 'plain decimal form of a drive_id or charge_id', 'upper case, without hyphens, in braces or as urn:uuid:',
                       'an integer with a plus sign or leading zeros', 'does not rely on the others being refused'):
            self.assertIn(phrase, identifiers['spellings'])
        for path, name in (('/v1/vehicles/{vehicle_id}/drives/{drive_id}', 'drive_id'), ('/v1/vehicles/{vehicle_id}/charges/{charge_id}/samples', 'charge_id')):
            parameter = next(item for item in document['paths'][path]['get']['parameters'] if item['name'] == name)
            self.assertEqual(parameter['schema'], {'type': 'integer', 'format': 'int64', 'minimum': 1, 'maximum': I64_MAX})

    def test_a_malformed_query_value_is_invalid_query_and_the_other_codes_are_for_well_formed_values(self):
        malformed = self.profile['pages']['malformed_query_values']
        self.assertEqual((malformed['status'], malformed['error_code']), (400, 'invalid_query'))
        rule = malformed['rule']
        for phrase in ('does not parse as a decimal integer', 'limit 0 to 4294967295', 'from_ms and to_ms signed 64-bit', 'limit=abc', 'limit=-1',
                       'from_ms=1.5', 'to_ms=9223372036854775808', 'invalid_limit and invalid_time_range apply only to well-formed values'):
            self.assertIn(phrase, rule)
        # the cases hold a Hub to every value the text names
        self.assertEqual(conf.MALFORMED_VALUES, (('limit', 'abc'), ('limit', '-1'), ('from_ms', '1.5'), ('to_ms', '9223372036854775808')))
        description = {case['id']: case for case in load('cases.json')['cases']}['invalid_query']['description']
        for name, value in conf.MALFORMED_VALUES:
            self.assertIn(name + '=' + value, description)


# ---------------------------------------------------------------------------
# Schemas, OpenAPI and examples
# ---------------------------------------------------------------------------
class SchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = conf.Profile(PROFILE)
        cls.resources = load('resources.schema.json')['$defs']
        cls.examples = load('profile.json')['examples']

    def validator(self, reference, strict=False):
        return self.profile.reference_validator(reference, strict)

    # -- negative tests ---------------------------------------------------------
    def test_an_undocumented_field_fails_server_strict_but_passes_tolerant(self):
        closed = {'rotation-grace', 'sync-schema-2-2-noop-unavailable'}
        for name, reference in self.examples.items():
            value = example(name)
            value['undocumented_field'] = 1
            with self.subTest(example=name):
                self.assertEqual(self.validator(reference).is_valid(value), name not in closed)
                self.assertFalse(self.validator(reference, True).is_valid(value))

    def test_an_undocumented_nested_field_fails_server_strict_but_passes_tolerant(self):
        for name, path in (('drives', ['items', 0]), ('drives', ['items', 0, 'end_address_provenance']), ('positions', ['items', 0, 'elevation_provenance']),
                           ('charges', ['items', 0, 'address_provenance']), ('charge-samples', ['items', 1]), ('vehicles', ['vehicles', 0]),
                           ('discovery', ['attributions', 0]), ('error-drive-not-found', ['error']), ('current', ['car']), ('current', ['car', 'settings'])):
            value = example(name)
            target = value
            for step in path:
                target = target[step]
            self.assertIsInstance(target, dict, (name, path))
            target['undocumented_field'] = 'x'
            with self.subTest(example=name, path=path):
                self.assertEqual(list(self.validator(self.examples[name]).iter_errors(value)), [])
                self.assertFalse(self.validator(self.examples[name], True).is_valid(value))

    def test_strict_variant_closes_only_objects_that_declare_properties(self):
        original = {'type': 'object', 'properties': {'a': {'type': 'object', 'properties': {'b': {'type': 'integer'}}},
                                                     'items': {'type': 'array', 'maxItems': 2, 'items': {'type': 'object', 'properties': {'c': {}}}},
                                                     'free': {'type': 'object'}}}
        strict = conf.strict_variant(original)
        self.assertIs(strict['additionalProperties'], False)
        self.assertIs(strict['properties']['a']['additionalProperties'], False)
        self.assertIs(strict['properties']['items']['items']['additionalProperties'], False)
        self.assertNotIn('additionalProperties', strict['properties']['free'])
        self.assertNotIn('additionalProperties', original)

    # -- the car of /current sits under anyOf (nullable): strictness and bounds must reach it ------------------------------
    def test_a_current_example_with_a_car_is_closed_in_the_car_and_its_settings_under_server_strict(self):
        reference = self.examples['current']
        base = example('current')
        self.assertIsInstance(base['car'], dict)  # the example carries a car, so the nested objects are exercised
        self.assertIsInstance(base['car']['settings'], dict)
        for strict in (False, True):
            self.assertTrue(self.validator(reference, strict).is_valid(base))
        for label, where in (('car', lambda value: value['car']), ('car.settings', lambda value: value['car']['settings']), ('current', lambda value: value)):
            value = example('current')
            where(value)['undocumented_field'] = 1
            with self.subTest(label):
                self.assertTrue(self.validator(reference).is_valid(value), 'tolerant validation ignores an unknown field')
                self.assertFalse(self.validator(reference, True).is_valid(value), 'server-strict validation rejects it')
        for label, remove in (('car', lambda value: value['car'].pop('name')), ('car.settings', lambda value: value['car']['settings'].pop('suspend_min'))):
            value = example('current')
            remove(value)
            with self.subTest('required ' + label):
                self.assertFalse(self.validator(reference).is_valid(value))
        value = example('current')
        value['car'] = None  # a car may be absent
        self.assertTrue(self.validator(reference, True).is_valid(value))

    def test_walk_schema_reaches_an_array_that_only_a_nullable_wrapper_holds(self):
        def nullable(schema):
            return {'anyOf': [schema, {'type': 'null'}]}

        unbounded = nullable({'type': 'array', 'items': {}})
        self.assertEqual(conf.unbounded_arrays(list(conf.walk_schema(unbounded))), ['/anyOf/0'])
        self.assertEqual(conf.unbounded_arrays(list(conf.walk_schema(nullable({'type': 'array', 'maxItems': 3, 'items': {}})))), [])
        nested = {'type': 'object', 'properties': {'list': nullable({'type': 'array', 'items': {'type': 'string'}})}}
        self.assertEqual(conf.unbounded_arrays(list(conf.walk_schema(nested))), ['/properties/list/anyOf/0'])
        # the other list keywords are traversed too
        for keyword in ('allOf', 'oneOf'):
            self.assertEqual(conf.unbounded_arrays(list(conf.walk_schema({keyword: [{'type': 'array', 'items': {}}]}))), ['/' + keyword + '/0'])
        # and the strict variant closes an object that sits only under anyOf
        closed = conf.strict_variant(nullable({'type': 'object', 'properties': {'a': {}}}))
        self.assertIs(closed['anyOf'][0]['additionalProperties'], False)

    def test_the_max_items_check_reaches_an_unbounded_array_under_anyOf_in_a_schema_file(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name) / '1.2.0'
        shutil.copytree(PROFILE, root)
        document = json.loads((root / 'discovery.schema.json').read_text())
        document['properties']['sourceUrl'] = {'anyOf': [{'type': 'array', 'items': {'type': 'string'}}, {'type': 'null'}]}
        (root / 'discovery.schema.json').write_text(json.dumps(document, indent=2, sort_keys=True) + '\n')
        reseal(root)
        result = {item['case_id']: item for item in conf.check_offline(root)}['offline/max-items']
        self.assertEqual(result['status'], 'failed')
        self.assertEqual(result['detail'], 'array schema without maxItems at discovery.schema.json/properties/sourceUrl/anyOf/0')

    def test_the_max_items_check_reaches_inline_arrays_in_openapi_parameters_and_responses(self):
        def injected(change):
            temp = tempfile.TemporaryDirectory()
            self.addCleanup(temp.cleanup)
            root = Path(temp.name) / '1.2.0'
            shutil.copytree(PROFILE, root)
            document = json.loads((root / 'openapi.json').read_text())
            change(document)
            (root / 'openapi.json').write_text(json.dumps(document, indent=2, sort_keys=True) + '\n')
            reseal(root)
            return {item['case_id']: item for item in conf.check_offline(root)}['offline/max-items']

        def parameter(document):
            item = next(value for value in document['paths']['/v1/vehicles/{vehicle_id}/drives']['get']['parameters'] if value['name'] == 'cursor')
            item['schema'] = {'type': 'array', 'items': {'type': 'string'}}

        def response(document):
            document['paths']['/v1/vehicles']['get']['responses']['200']['content']['application/json']['schema'] = {
                'type': 'array', 'items': {'$ref': 'resources.schema.json#/$defs/vehicles'}}

        def header(document):
            document['paths']['/v1/vehicles/{vehicle_id}/drives']['get']['responses']['200']['headers']['ETag']['schema'] = {'type': 'array', 'items': {'type': 'string'}}

        def request_body(document):
            document['paths']['/v1/pairings/{pairing_id}/claim']['post']['requestBody']['content']['application/json']['schema'] = {
                'type': 'array', 'items': {'type': 'string'}}

        def component(document):
            document.setdefault('components', {}).setdefault('schemas', {})['Unbounded'] = {'type': 'array', 'items': {'type': 'string'}}

        control = injected(lambda document: None)
        self.assertEqual(control['status'], 'passed')
        # the pointer names the parameter, the header and the part of the operation, so a failure says where the array is
        for label, change, pointer in (('parameter', parameter, '/paths//v1/vehicles/{vehicle_id}/drives/get/parameters/cursor'),
                                       ('response', response, '/paths//v1/vehicles/get/200/media'),
                                       ('header', header, '/paths//v1/vehicles/{vehicle_id}/drives/get/200/headers/ETag'),
                                       ('request body', request_body, '/paths//v1/pairings/{pairing_id}/claim/post/requestBody/media'),
                                       ('component', component, '/components/schemas/Unbounded')):
            with self.subTest(label):
                result = injected(change)
                self.assertEqual(result['status'], 'failed')
                self.assertEqual(result['detail'], 'array schema without maxItems at ' + pointer)

    def test_an_array_is_recognised_by_its_type_its_items_or_its_prefix_items_and_its_bound_must_be_an_integer(self):
        def flagged(node):
            return conf.unbounded_arrays(list(conf.walk_schema(node)))

        # an array schema that does not say `type: array` is still an array when it has items or prefixItems
        for node in ({'items': {}}, {'prefixItems': [{}]}, {'type': ['array', 'null']}, {'type': 'array'}):
            with self.subTest(node):
                self.assertEqual(flagged(node), ['/'])
        for bound in (True, '3', 3.5, None, [3]):  # only an integer is a bound; a boolean is not one
            with self.subTest(bound):
                self.assertEqual(flagged({'type': 'array', 'maxItems': bound, 'items': {}}), ['/'])
        self.assertEqual(flagged({'type': 'array', 'maxItems': 0, 'items': {}}), [])
        self.assertEqual(flagged({'type': 'object', 'properties': {'items': {'type': 'string'}, 'prefixItems': {'type': 'string'}}}), [])  # property names, not arrays

# ---------------------------------------------------------------------------
# Discovery invariants and capabilities
# ---------------------------------------------------------------------------
class DiscoveryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = conf.Profile(PROFILE)
        cls.validator = cls.profile.validator('discovery.schema.json')

    def test_semantic_discovery_check(self):
        self.assertEqual(conf.check_discovery(example('discovery'), profile_id=PROFILE_ID), [])
        self.assertEqual(conf.check_discovery(example('discovery-unsigned'), profile_id=PROFILE_ID), [])
        problems = {
            'api version': dict(example('discovery'), api_versions=['1.1']),
            'protocol': dict(example('discovery'), protocol='other'),
            'major': dict(example('discovery'), protocol_major=2),
            'current missing': dict(example('discovery'), capabilities=['query.vehicles']),
            'partial cursor-key set': dict(example('discovery'), capabilities=['query.vehicles', 'query.current', 'query.drives']),
            'enrichment without attributions': dict(example('discovery'), attributions=[]),
            'other profile': dict(example('discovery'), profile='hub-http-v1@1.0.0'),
            'duplicates': dict(example('discovery'), capabilities=['query.vehicles', 'query.current', 'query.current']),
            'not an object': []}
        for label, value in problems.items():
            with self.subTest(label):
                self.assertTrue(conf.check_discovery(value, profile_id=PROFILE_ID))

    def test_a_token_outside_the_profile_is_flagged_when_the_set_is_given(self):
        tokens = load('profile.json')['capabilities']
        extra = dict(example('discovery'), capabilities=example('discovery')['capabilities'] + ['query.metadata', 'commands.send'])
        self.assertEqual(conf.check_discovery(extra, profile_id=PROFILE_ID), [])  # without the set a client-side check stays tolerant
        self.assertEqual(conf.check_discovery(extra, profile_id=PROFILE_ID, tokens=tokens), ['discovery advertises a token outside the profile'])
        self.assertEqual(conf.check_discovery(example('discovery'), profile_id=PROFILE_ID, tokens=tokens), [])
        self.assertEqual(conf.check_discovery(example('discovery-unsigned'), profile_id=PROFILE_ID, tokens=tokens), [])
        self.assertEqual(tokens, CAPABILITIES)

    def test_capability_grammar(self):
        self.assertEqual(conf.capability_problems(CAPABILITIES), [])
        self.assertEqual(conf.capability_problems(['a' * 64]), [])
        self.assertEqual(conf.capability_problems(['query.' + 'a' * 58]), [])
        for tokens in (['A'], [''], ['a' * 65], ['query_drives'], ['query-drives'], ['query drives'], ['x', 'x'], ['t%d' % index for index in range(17)], 'query.vehicles', [1]):
            with self.subTest(tokens=tokens):
                self.assertTrue(conf.capability_problems(tokens))
        self.assertEqual(conf.capability_problems(['t%d' % index for index in range(16)]), [])
        for token in load('profile.json')['capabilities']:
            self.assertIsNotNone(re.fullmatch(r'[a-z0-9.]{1,64}', token))
        self.assertEqual(len(set(CAPABILITIES)), len(CAPABILITIES))
        self.assertLessEqual(len(CAPABILITIES), 16)


# ---------------------------------------------------------------------------
# Cursors
# ---------------------------------------------------------------------------
KEY = bytes(range(32))
DOMAIN = b'teslatlas-hub/public-query-cursor/v1\x00'


def cursor_text(kind, vehicle, scope, from_ms, to_ms, key_a, key_b, *, key=KEY, version=1):
    payload = bytes([version, kind]) + uuid.UUID(vehicle).bytes + struct.pack('>qqqqq', scope, from_ms, to_ms, key_a, key_b)
    return 'tqp1.' + payload.hex() + '.' + hmac.new(key, DOMAIN + payload, hashlib.sha256).hexdigest()


class CursorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = conf.Profile(PROFILE)
        cls.tqp1 = cls.profile.validator('cursor.schema.json', 'tqp1')
        cls.tqd1 = cls.profile.validator('cursor.schema.json', 'tqd1')
        cls.any = cls.profile.validator('cursor.schema.json')

    def test_decode_rejects_other_kinds_and_versions(self):
        vehicle = str(uuid.uuid4())
        for kind in (1, 2, 3, 4):
            self.assertEqual(conf.decode_cursor(cursor_text(kind, vehicle, 7, 1, 2, 3, 4)), {
                'kind': kind, 'vehicle_id': vehicle, 'scope_id': 7, 'from_ms': 1, 'to_ms': 2, 'key_a': 3, 'key_b': 4})
        for kind in (0, 5, 255):
            with self.subTest(kind=kind):
                with self.assertRaises(conf.ContractError):
                    conf.decode_cursor(cursor_text(kind, vehicle, 0, 0, I64_MAX, 1, 1))
        with self.assertRaises(conf.ContractError):
            conf.decode_cursor(cursor_text(1, vehicle, 0, 0, I64_MAX, 1, 1, version=2))
        with self.assertRaises(conf.ContractError):
            conf.decode_cursor('tqd1.' + '0' * 98 + '.' + '0' * 64)
        with self.assertRaises(conf.ContractError):
            conf.decode_cursor(None)

    def test_a_cursor_of_one_kind_does_not_describe_a_page_of_another(self):
        drives, charges = example('drives'), example('charges')
        self.assertEqual(conf.check_page(self.profile, 'drives', drives, vehicle_id=drives['items'][0]['vehicle_id']), [])
        self.assertEqual(conf.check_page(self.profile, 'charges', charges, vehicle_id=charges['items'][0]['vehicle_id']), [])
        swapped = dict(charges, next_cursor=drives['next_cursor'])
        self.assertIn('next_cursor does not describe this page', conf.check_page(self.profile, 'charges', swapped, vehicle_id=charges['items'][0]['vehicle_id']))
        positions = example('positions')
        scope = positions['items'][0]['drive_id']
        self.assertEqual(conf.check_page(self.profile, 'drive_positions', positions, scope_id=scope), [])
        self.assertTrue(conf.check_page(self.profile, 'drive_positions', positions, scope_id=scope + 1))
        self.assertTrue(conf.check_page(self.profile, 'drive_positions', positions, scope_id=scope, from_ms=1))
        self.assertTrue(conf.check_page(self.profile, 'drive_positions', positions, scope_id=scope, to_ms=I64_MAX - 1))
        self.assertTrue(conf.check_page(self.profile, 'drive_positions', dict(positions, next_cursor='not-a-cursor'), scope_id=scope))
        self.assertTrue(conf.check_page(self.profile, 'drives', dict(drives, items=[]), vehicle_id=drives['items'][0]['vehicle_id']))

    def test_page_order_window_and_continuity_checks(self):
        drives = example('drives')
        vehicle = drives['items'][0]['vehicle_id']
        reversed_page = dict(drives, items=list(reversed(drives['items'])))
        self.assertIn('items are not strictly ordered', conf.check_page(self.profile, 'drives', reversed_page, vehicle_id=vehicle))
        self.assertIn('item lies outside the requested window', conf.check_page(self.profile, 'drives', drives, vehicle_id=vehicle, from_ms=I64_MAX - 1))
        self.assertIn('page exceeds the requested limit', conf.check_page(self.profile, 'drives', drives, vehicle_id=vehicle, limit=1))
        self.assertIn('item belongs to another vehicle', conf.check_page(self.profile, 'drives', drives, vehicle_id=str(uuid.uuid4())))
        first, second = {'items': drives['items'][:1]}, {'items': drives['items'][1:]}
        self.assertEqual(conf.check_sequence(self.profile, 'drives', [first, second]), [])
        self.assertEqual(conf.check_sequence(self.profile, 'drives', [first, first]), ['an item appears on two pages'])
        self.assertEqual(conf.check_sequence(self.profile, 'drives', [second, first]), ['pages are not continuous in order'])


# ---------------------------------------------------------------------------
# Rotation, revocation and errors
# ---------------------------------------------------------------------------
class RotationTests(Scratch):

    def test_the_rotation_sentence_is_the_only_retry_rule(self):
        rotation = load('profile.json')['pairing']['rotation']
        self.assertEqual(rotation['lost_response_retry'], SENTENCE)
        root = self.scratch_profile()
        self.edit(root, 'profile.json', lambda document: document['pairing']['rotation'].update(lost_response_retry='A retry issues a new bearer.'))
        results = {item['case_id']: item for item in conf.check_offline(root)}
        self.assertEqual(results['offline/rotation-and-errors']['status'], 'failed')

    def test_validate_raw_enforces_headers_and_bodies(self):
        profile = conf.Profile(PROFILE)
        body = json.dumps(example('drives')).encode()
        good = {'content-type': 'application/json', 'etag': '"' + hashlib.sha256(body).hexdigest() + '"', 'cache-control': 'no-store'}
        self.assertEqual(conf.validate_raw(profile, 'drives', 200, good, body), [])
        self.assertEqual(conf.validate_raw(profile, 'drives', 304, {'etag': good['etag'], 'cache-control': 'no-store'}, b''), [])
        for label, headers in {'no etag': {k: v for k, v in good.items() if k != 'etag'}, 'weak etag': dict(good, etag='W/' + good['etag']),
                               'wrong etag': dict(good, etag='"' + '0' * 64 + '"'), 'cacheable': dict(good, **{'cache-control': 'max-age=60'}),
                               'wrong type': dict(good, **{'content-type': 'text/plain'})}.items():
            with self.subTest(label):
                self.assertTrue(conf.validate_raw(profile, 'drives', 200, headers, body))
        self.assertEqual(conf.validate_raw(profile, 'vehicles', 401, {'www-authenticate': 'Bearer'}, b''), [])
        self.assertTrue(conf.validate_raw(profile, 'vehicles', 401, {}, b''))
        self.assertTrue(conf.validate_raw(profile, 'vehicles', 401, {'www-authenticate': 'Bearer'}, b'x'))
        self.assertEqual(conf.validate_raw(profile, 'revoke', 204, {}, b''), [])
        self.assertTrue(conf.validate_raw(profile, 'revoke', 204, {}, b'{}'))
        self.assertEqual(conf.validate_raw(profile, 'revoke', 400, {}, b'anything'), [])
        self.assertTrue(conf.validate_raw(profile, 'revoke', 200, {}, b''))
        self.assertTrue(conf.validate_raw(profile, 'drive', 304, {}, b''))
        self.assertTrue(conf.validate_raw(profile, 'drives', 200, good, b'x' * 1048577))
        extra = json.dumps(dict(example('drives'), future=1)).encode()
        self.assertEqual(conf.validate_raw(profile, 'drives', 200, dict(good, etag='"' + hashlib.sha256(extra).hexdigest() + '"'), extra, strict=False), [])
        self.assertTrue(conf.validate_raw(profile, 'drives', 200, dict(good, etag='"' + hashlib.sha256(extra).hexdigest() + '"'), extra))
        error = json.dumps({'error': {'code': 'drive_not_found', 'message': 'm'}}).encode()
        self.assertEqual(conf.validate_raw(profile, 'drive', 404, {'content-type': 'application/json', 'cache-control': 'no-store'}, error), [])
        self.assertTrue(conf.validate_raw(profile, 'drive', 404, {'content-type': 'application/json'}, error))
        self.assertTrue(conf.validate_raw(profile, 'drives', 404, {'content-type': 'application/json', 'cache-control': 'no-store'}, error))

    def test_an_empty_503_is_valid_on_every_route_and_a_json_503_only_where_the_profile_allows_one(self):
        profile = conf.Profile(PROFILE)
        document = load('profile.json')
        json_headers = {'content-type': 'application/json', 'cache-control': 'no-store'}
        error = json.dumps({'error': {'code': 'service_unavailable', 'message': 'm'}}).encode()
        other_code = json.dumps({'error': {'code': 'vehicle_not_found', 'message': 'm'}}).encode()
        not_ready = json.dumps({'status': 'not_ready', 'reason': 'collector_stale'}).encode()
        for route in [*document['routes'], *document['companion_routes']]:
            kind = route['kind']
            with self.subTest(kind):
                # the handler time budget: an empty 503 on any route, including the hub-sync-v1 routes the profile only names
                self.assertEqual(conf.validate_raw(profile, kind, 503, {}, b''), [])
                self.assertTrue(conf.validate_raw(profile, kind, 503, {}, b'<html>overloaded</html>'))
                shape = SHAPES_503.get(kind, 'empty')
                if shape == 'empty_or_error':
                    self.assertEqual(conf.validate_raw(profile, kind, 503, json_headers, error), [])
                    self.assertTrue(conf.validate_raw(profile, kind, 503, json_headers, other_code))
                    self.assertTrue(conf.validate_raw(profile, kind, 503, {'content-type': 'application/json'}, error))
                    self.assertTrue(conf.validate_raw(profile, kind, 503, {'content-type': 'text/plain', 'cache-control': 'no-store'}, error))
                elif shape == 'empty':
                    self.assertTrue(conf.validate_raw(profile, kind, 503, json_headers, error))
        self.assertEqual(conf.validate_raw(profile, 'ready', 503, {'content-type': 'application/json'}, not_ready), [])
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, {'content-type': 'application/json'}, b'{"status":"ready"}'))
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, {'content-type': 'application/json'}, error))
        self.assertTrue(conf.validate_raw(profile, 'ready', 503, {}, not_ready))
        # a 503 that the profile does not describe is not accepted when the profile carries no timeout rule
        root = self.scratch_profile()
        self.edit(root, 'profile.json', lambda d: d['limits'].pop('handler_timeout_response'))
        self.assertEqual(conf.validate_raw(conf.Profile(root, verify=False), 'pack', 503, {}, b''), ['status not specified by profile'])
        self.assertEqual(conf.validate_raw(conf.Profile(root, verify=False), 'health', 503, {}, b''), [])  # health lists its own 503

    def test_validate_raw_names_the_defect_of_each_kind_of_response(self):
        profile = conf.Profile(PROFILE)
        body = json.dumps(example('drives')).encode()
        etag = '"' + hashlib.sha256(body).hexdigest() + '"'
        page = {'content-type': 'application/json', 'cache-control': 'no-store', 'etag': etag}
        self.assertEqual(conf.validate_raw(profile, 'no-such-route', 200, {}, b''), ['unknown route kind'])
        self.assertEqual(conf.validate_raw(profile, 'drives', 418, page, body), ['status not specified by profile'])
        # an ETag is checked on a 304 as well as on a 200
        for label, headers in {'missing': {'cache-control': 'no-store'}, 'weak': {'cache-control': 'no-store', 'etag': 'W/' + etag},
                               'short': {'cache-control': 'no-store', 'etag': '"abc"'}}.items():
            self.assertEqual(conf.validate_raw(profile, 'drives', 304, headers, b''), ['page ETag missing or not a quoted SHA-256'], label)
        self.assertEqual(conf.validate_raw(profile, 'drives', 304, {'etag': etag}, b''), ['page Cache-Control must be no-store'])
        self.assertEqual(conf.validate_raw(profile, 'drives', 200, dict(page, etag='"' + '0' * 64 + '"'), body), ['page ETag does not match the body'])
        self.assertEqual(conf.validate_raw(profile, 'drives', 304, {'etag': etag, 'cache-control': 'no-store'}, b'x'), ['expected empty response body'])
        # the text bodies of the claim route
        self.assertEqual(conf.validate_raw(profile, 'claim', 400, {'content-type': 'text/plain; charset=utf-8'}, b'bad request'), [])
        for headers, raw in (({'content-type': 'text/plain'}, b''), ({'content-type': 'application/json'}, b'bad request'), ({}, b'bad request')):
            self.assertEqual(conf.validate_raw(profile, 'claim', 400, headers, raw), ['expected extractor text error'])
        # readiness
        ready = {'content-type': 'application/json'}
        self.assertEqual(conf.validate_raw(profile, 'ready', 200, ready, b'{"status":"ready"}'), [])
        not_ready = json.dumps({'status': 'not_ready', 'reason': 'collector_stale'}).encode()
        self.assertEqual(conf.validate_raw(profile, 'ready', 200, ready, not_ready), ['readiness status mismatch'])  # 200 means ready
        self.assertEqual(conf.validate_raw(profile, 'ready', 503, ready, b'{"status":"ready"}'), ['readiness status mismatch'])
        # the pairing invitation
        invitation = example('invitation')
        self.assertEqual(conf.validate_raw(profile, 'invitation', 200, {}, json.dumps(invitation).encode()), [])
        del_secret = {key: value for key, value in invitation.items() if key != 'secret'}
        self.assertEqual(conf.validate_raw(profile, 'invitation', 200, {}, json.dumps(del_secret).encode()), ['body violates invitation schema'])
        for field, value in (('secret', '1' * 64), ('endpoint', 'https://other.example.invalid'), ('pairingId', str(uuid.uuid4())), ('tlsPin', '1' * 64)):
            self.assertEqual(conf.validate_raw(profile, 'invitation', 200, {}, json.dumps(dict(invitation, **{field: value})).encode()),
                             ['invitation URI does not match its fields'], field)
        self.assertEqual(conf.validate_raw(profile, 'invitation', 200, {}, b'not json'), ['invalid JSON response'])

    def test_check_discovery_reports_a_bad_capability_list_instead_of_raising(self):
        for capabilities in (None, 5, 'query.vehicles', {'query.vehicles': 1}, [1, 2], ['query.vehicles'] * 2):
            with self.subTest(capabilities=capabilities):
                problems = conf.check_discovery(dict(example('discovery'), capabilities=capabilities), profile_id=PROFILE_ID)
                self.assertEqual(len(problems), 1)
                self.assertNotIn('discovery lacks', problems[0])

    def test_verify_bundle_says_which_rule_a_profile_breaks(self):
        def remove_required(root):
            (root / 'sync-regression.json').unlink()
            reseal(root)

        def unindexed_example(root):
            self.edit(root, 'profile.json', lambda d: d['examples'].update(extra='resources.schema.json#/$defs/health'))

        cases = [
            ('profile is incomplete', remove_required),
            ('profile example is missing', unindexed_example),
            ('unsupported profile identity', lambda root: self.edit(root, 'profile.json', lambda d: d.update(profile_id='hub-http-v1@9.9.9'))),
            ('profile file digest mismatch', lambda root: (root / 'cases.json').write_bytes((root / 'cases.json').read_bytes() + b' ')),
            ('profile manifest does not list exactly the profile files', lambda root: (root / 'extra.json').write_text('{}')),
            ('profile manifest is invalid', lambda root: (root / 'SHA256SUMS').write_text('not a manifest\n')),
            ('profile manifest is invalid', lambda root: (root / 'SHA256SUMS').write_text((root / 'SHA256SUMS').read_text().rstrip('\n'))),  # no final newline
            ('profile manifest is unreadable', lambda root: (root / 'SHA256SUMS').unlink()),
            ('profile contains a symbolic link', lambda root: (root / 'link.json').symlink_to(root / 'profile.json'))]
        for message, mutate in cases:
            with self.subTest(message):
                root = self.scratch_profile()
                mutate(root)
                with self.assertRaisesRegex(conf.ContractError, '^' + re.escape(message) + '$'):
                    conf.verify_bundle(root)


# ---------------------------------------------------------------------------
# Cases and the offline conformance checks
# ---------------------------------------------------------------------------
class CaseTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cases = load('cases.json')
        cls.routes = {route['kind'] for route in [*load('profile.json')['routes'], *load('profile.json')['companion_routes']]}

    def test_input_catalogue_matches_the_descriptor_kinds(self):
        self.assertEqual(set(self.cases['inputs']), set(conf.INPUT_KINDS))
        self.assertEqual(set(conf.REQUIRED_CASE_IDS), set(CASE_IDS))
        self.assertEqual(set(conf.EXECUTION_ORDER), set(CASE_IDS))
        self.assertEqual(len(conf.EXECUTION_ORDER), len(set(conf.EXECUTION_ORDER)))


class OfflineConformanceTests(Scratch):
    def test_offline_checks_pass(self):
        results = conf.check_offline(PROFILE)
        self.assertEqual([item['case_id'] for item in results], ['offline/' + name for name, _ in conf.OFFLINE_CHECKS])
        self.assertEqual([item for item in results if item['status'] != 'passed'], [])
        self.assertEqual(len(results), 11)

    def test_a_run_without_a_descriptor_reports_every_native_case_as_not_run(self):
        summary = conf.run(None)
        self.assertEqual((summary['runs'], summary['passed'], summary['failed'], summary['not_run']), (61, 11, 0, 50))
        self.assertFalse(summary['complete'])
        self.assertFalse(summary['native_requested'])
        self.assertEqual(summary['provenance'], 'offline-profile')
        native = [item for item in summary['results'] if item['scope'] == 'native']
        self.assertEqual([item['case_id'] for item in native], CASE_IDS)
        self.assertTrue(all(item == {'scope': 'native', 'case_id': item['case_id'], 'status': 'not_run', 'missing': ['descriptor']} for item in native))
        self.assertEqual(summary['profile_sha256'], hashlib.sha256((PROFILE / 'SHA256SUMS').read_bytes()).hexdigest())

    def test_main_prints_json_and_succeeds_offline(self):
        output, text = io.StringIO(), io.StringIO()
        # The native cases include destructive ones: a variable in the environment must never start them.
        with mock.patch.dict(os.environ, {'TESLATLAS_HUB_HTTP_12_CONFIG': '/nonexistent/synthetic-descriptor.json'}):
            with contextlib.redirect_stdout(output):
                code = conf.main(['--json'])
            with contextlib.redirect_stdout(text):
                conf.main([])
        self.assertEqual(code, 0)
        self.assertFalse(json.loads(output.getvalue())['native_requested'])
        self.assertNotIn('synthetic-descriptor', output.getvalue() + text.getvalue())
        summary = json.loads(output.getvalue())
        self.assertEqual((summary['profile_id'], summary['passed'], summary['failed'], summary['not_run']), (PROFILE_ID, 11, 0, 50))
        self.assertIn('NOT RUN hub-http-v1@1.2.0 charges-success: missing: descriptor', text.getvalue())
        self.assertIn('profiles=1 runs=61 passed=11 failed=0 not_run=50', text.getvalue())

    def test_each_offline_check_detects_the_defect_it_exists_for(self):
        """Every mutation must be caught by the check that exists for it, for the reason it exists: the detail is asserted too."""
        def drop_max_items(document):
            del document['$defs']['positions']['properties']['items']['maxItems']

        def drop_unobserved_max_items(document):  # an array the bounds table in the check never reads
            del document['properties']['api_versions']['maxItems']

        def extra_field_in_example(root):
            path = root / 'examples/drive.json'
            value = json.loads(path.read_text())
            value['undocumented_field'] = 1
            path.write_text(json.dumps(value, indent=2, sort_keys=True) + '\n')

        def missing_required(root):
            path = root / 'examples/charge.json'
            value = json.loads(path.read_text())
            del value['id']
            path.write_text(json.dumps(value, indent=2, sort_keys=True) + '\n')

        mutations = {
            'offline/max-items': [
                (lambda root: self.edit(root, 'resources.schema.json', drop_max_items), 'array schema without maxItems at resources.schema.json'),
                (lambda root: self.edit(root, 'discovery.schema.json', drop_unobserved_max_items), 'array schema without maxItems at discovery.schema.json/properties/api_versions')],
            'offline/examples-server-strict': [(lambda root: (extra_field_in_example(root), reseal(root)), 'example drive violates its server-strict schema')],
            'offline/examples': [(lambda root: (missing_required(root), reseal(root)), 'example charge violates its schema')],
            'offline/capabilities': [
                (lambda root: self.edit(root, 'examples/discovery.json', lambda d: d.update(capabilities=d['capabilities'][:-3])), 'discovery example discovery violates the capability rules'),
                (lambda root: self.edit(root, 'examples/discovery.json', lambda d: d['capabilities'].append('query.metadata')), 'discovery example discovery violates the capability rules')],
            'offline/cases': [(lambda root: self.edit(root, 'cases.json', lambda d: d['cases'].pop()), 'required cases are missing')],
            'offline/cursors': [(lambda root: self.edit(root, 'examples/charges.json', lambda d: d.update(next_cursor=example('drives')['next_cursor'])),
                                 'example charges cursor: next_cursor does not describe this page')],
            'offline/rotation-and-errors': [(lambda root: self.edit(root, 'examples/rotation-grace.json', lambda d: d['lost_response_retry'].update(returns='new_successor')),
                                             'rotation-grace example does not return the same successor')],
            'offline/field-semantics': [(lambda root: self.edit(root, 'field-semantics.json', lambda d: d['charge'].pop('cost')), 'field semantics differ from the charge schema')],
            'offline/openapi': [(lambda root: self.edit(root, 'openapi.json', lambda d: d['paths']['/v1/device/revoke']['post']['responses'].pop('204')),
                                 'OpenAPI operation differs from route revoke')],
            'offline/schemas': [(lambda root: self.edit(root, 'errors.schema.json', lambda d: d.update(type='no-such-type')), 'errors.schema.json is not a valid Draft 2020-12 schema')],
            'offline/bundle': [(lambda root: (root / 'cases.json').write_bytes((root / 'cases.json').read_bytes() + b' '), 'profile is missing, incomplete or altered')]}
        for check_id, variants in mutations.items():
            for index, (mutate, expected) in enumerate(variants):
                with self.subTest(check_id, variant=index):
                    root = self.scratch_profile()
                    mutate(root)
                    results = {item['case_id']: item for item in conf.check_offline(root)}
                    self.assertEqual(results[check_id]['status'], 'failed', results[check_id])
                    self.assertTrue(results[check_id]['detail'].startswith(expected), results[check_id]['detail'])
                    for item in results.values():
                        self.assertNotIn('Traceback', json.dumps(item))

    def test_each_offline_branch_has_a_defect_that_only_it_reports(self):
        """One defect per rule of the offline checks, each asserted by the detail it must give."""
        def profile_edit(change):
            return lambda root: self.edit(root, 'profile.json', change)

        def openapi_edit(change):
            return lambda root: self.edit(root, 'openapi.json', change)

        def cases_edit(change):
            return lambda root: self.edit(root, 'cases.json', change)

        def vehicles_schema(document):
            return document['paths']['/v1/vehicles']['get']['responses']['200']['content']['application/json']['schema']

        def drives_limit(document):
            return next(item for item in document['paths']['/v1/vehicles/{vehicle_id}/drives']['get']['parameters'] if item['name'] == 'limit')['schema']

        def extra_example(root):
            (root / 'examples/extra.json').write_text('{}\n')
            reseal(root)

        branches = [
            ('offline/schemas', 'id', lambda root: self.edit(root, 'cursor.schema.json', lambda d: d.update({'$id': 'urn:teslatlas:hub-http-v1:1.1.0:cursor'})),
             'cursor.schema.json has the wrong $schema or $id'),
            ('offline/schemas', 'dialect', lambda root: self.edit(root, 'cursor.schema.json', lambda d: d.update({'$schema': 'http://json-schema.org/draft-07/schema#'})),
             'cursor.schema.json has the wrong $schema or $id'),
            ('offline/openapi', 'version', openapi_edit(lambda d: d['info'].update(version='1.1.0')), 'openapi.json has the wrong version'),
            ('offline/openapi', 'document', openapi_edit(lambda d: d['info'].pop('title')), 'openapi.json is not a valid OpenAPI 3.1 document'),
            ('offline/openapi', 'extra operation', openapi_edit(lambda d: d['paths'].update({'/v1/extra': {'get': {'operationId': 'extra', 'responses': {'200': {'description': 'x'}}}}})),
             'OpenAPI operations differ from the profile routes'),
            ('offline/openapi', 'operation id', openapi_edit(lambda d: d['paths']['/v1/vehicles']['get'].update(operationId='other')), 'OpenAPI operation differs from route vehicles'),
            ('offline/openapi', 'security', openapi_edit(lambda d: d['paths']['/v1/vehicles']['get'].update(security=[])), 'OpenAPI security differs from route vehicles'),
            ('offline/openapi', 'limit', openapi_edit(lambda d: drives_limit(d).update(maximum=499)), 'OpenAPI limit differs from route drives'),
            ('offline/openapi', 'default limit', openapi_edit(lambda d: drives_limit(d).update(default=99)), 'OpenAPI limit differs from route drives'),
            # the OpenAPI validator resolves references in the places it knows; an extension object is where only these checks look
            ('offline/openapi', 'missing file', openapi_edit(lambda d: d.update({'x-note': {'$ref': 'nowhere.schema.json#/$defs/vehicles'}})), 'OpenAPI references a missing file'),
            ('offline/openapi', 'unresolved reference', openapi_edit(lambda d: d.update({'x-note': {'$ref': 'resources.schema.json#/$defs/nowhere'}})),
             'OpenAPI reference does not resolve'),
            ('offline/openapi', 'broken reference in a schema', openapi_edit(lambda d: vehicles_schema(d).update({'$ref': 'resources.schema.json#/$defs/nowhere'})),
             'openapi.json is not a valid OpenAPI 3.1 document'),
            ('offline/examples', 'index', extra_example, 'examples differ from the profile example index'),
            ('offline/max-items', 'bounds', profile_edit(lambda d: d['limits']['array_max_items'].update(drives=501)), 'array bounds differ from the profile limits'),
            ('offline/max-items', 'route limit', profile_edit(lambda d: next(r for r in d['routes'] if r['kind'] == 'drives')['limit'].update(max=499)),
             'page bound differs from the route limit'),
            ('offline/capabilities', 'grammar', profile_edit(lambda d: d['capabilities'].__setitem__(2, 'Query.Drives')), 'profile capabilities violate the token grammar'),
            ('offline/capabilities', 'advertisement rules', profile_edit(lambda d: d['capability_advertisement'].update(always=['query.vehicles'])),
             'capability advertisement rules differ from the capability list'),
            ('offline/capabilities', 'route capability', profile_edit(lambda d: next(r for r in d['routes'] if r['kind'] == 'drives').update(capability='query.nothing')),
             'route names an unknown capability'),
            ('offline/capabilities', 'unsigned key', lambda root: self.edit(root, 'examples/discovery-unsigned.json', lambda d: d.update(manifestPublicKey='0' * 64)),
             'the unsigned discovery example carries a signing key'),
            ('offline/cases', 'profile', cases_edit(lambda d: d.update(profile_id='hub-http-v1@1.1.0')), 'cases name another profile'),
            ('offline/cases', 'duplicate id', cases_edit(lambda d: d['cases'].append(dict(d['cases'][0]))), 'case identifiers are not unique'),
            ('offline/cases', 'input catalogue', cases_edit(lambda d: d['inputs'].update(invented_input='x')), 'descriptor input kinds differ from the case input catalogue'),
            ('offline/cases', 'route kind', cases_edit(lambda d: d['cases'][0].update(kind='nowhere')), 'case discovery-success references an undeclared route kind'),
            ('offline/cases', 'step kind', cases_edit(lambda d: next(c for c in d['cases'] if c['id'] == 'revoke-then-401')['steps'][1].update(kind='nowhere')),
             'case revoke-then-401 references an undeclared route kind'),
            ('offline/cases', 'unknown input', cases_edit(lambda d: d['cases'][0].update(inputs=['no_such_input'])), 'case discovery-success names an unknown input'),
            ('offline/cases', 'status', cases_edit(lambda d: d['cases'][0].update(status=418)), 'case discovery-success expects a status outside its route'),
            ('offline/cases', 'method', cases_edit(lambda d: d['cases'][0].update(method='POST')), 'case discovery-success uses the wrong method'),
            ('offline/cursors', 'separation', lambda root: self.edit(root, 'cursor.schema.json', lambda d: d['$defs'].update(
                tqp1={'type': 'string'}, tqd1={'type': 'string', 'pattern': '^never$'})), 'cursor grammars do not separate tqp1 from tqd1'),
            ('offline/cursors', 'own form', lambda root: self.edit(root, 'cursor.schema.json', lambda d: d['$defs'].update(tqd1={'type': 'string', 'pattern': '^never$'})),
             'cursor grammars reject their own form'),
            ('offline/cursors', 'example grammar', lambda root: self.edit(root, 'examples/drives.json', lambda d: d.update(next_cursor='tqp1.zz')),
             'example drives cursor violates tqp1'),
            ('offline/rotation-and-errors', 'after grace', profile_edit(lambda d: d['pairing']['rotation'].update(after_grace={'status': 200})),
             'rotation semantics differ from the contract'),
            ('offline/rotation-and-errors', 'validity text', profile_edit(lambda d: d['pairing']['rotation'].update(old_bearer_validity='The prior bearer stays valid.')),
             'rotation semantics differ from the contract'),
            ('offline/rotation-and-errors', 'window', lambda root: self.edit(root, 'examples/rotation-grace.json', lambda d: d.update(old_bearer_valid_until_ms=d['old_bearer_valid_until_ms'] + 1)),
             'rotation-grace example window is inconsistent'),
            ('offline/rotation-and-errors', 'route codes', profile_edit(lambda d: d['error_codes'].remove('drive_not_found')), 'route error codes are not declared'),
            ('offline/rotation-and-errors', 'error example', lambda root: self.edit(root, 'examples/error-drive-not-found.json', lambda d: d['error'].update(code='made_up')),
             'error example uses an undeclared code'),
            ('offline/rotation-and-errors', 'status', profile_edit(lambda d: d.update(status='draft')), 'profile identity fields are wrong'),
            ('offline/rotation-and-errors', 'previous profile', profile_edit(lambda d: d.update(previous_profile='hub-http-v1@1.0.0')), 'profile identity fields are wrong'),
            ('offline/field-semantics', 'extra field', lambda root: self.edit(root, 'field-semantics.json', lambda d: d['drive'].update(invented_field={})),
             'field semantics differ from the drive schema'),
        ]
        for check_id, label, mutate, expected in branches:
            with self.subTest(check_id, branch=label):
                root = self.scratch_profile()
                mutate(root)
                results = {item['case_id']: item for item in conf.check_offline(root)}
                self.assertEqual(results[check_id]['status'], 'failed', results[check_id])
                self.assertEqual(results[check_id]['detail'], expected)

    def test_the_offline_runner_reports_each_kind_of_trouble_with_a_fixed_label(self):
        secret = 'synthetic-' + token('offline secret')

        def boom(profile):
            raise RuntimeError(secret)

        def unreadable(profile):
            raise OSError(secret)

        def skipped(profile):
            raise conf.NotRun('a-tool')

        checks = (('boom', boom), ('unreadable', unreadable), ('skipped', skipped), ('fine', lambda profile: None))
        with mock.patch.object(conf.Profile, 'offline_checks', checks):
            results = conf.check_offline(PROFILE)
        self.assertEqual(results, [
            {'scope': 'offline', 'case_id': 'offline/boom', 'status': 'failed', 'detail': 'check raised an unexpected error'},
            {'scope': 'offline', 'case_id': 'offline/unreadable', 'status': 'failed', 'detail': 'check could not read the profile'},
            {'scope': 'offline', 'case_id': 'offline/skipped', 'status': 'not_run', 'missing': ['a-tool']},
            {'scope': 'offline', 'case_id': 'offline/fine', 'status': 'passed'}])
        self.assertNotIn(secret, json.dumps(results))

    def test_the_runner_refuses_to_mix_profiles_or_take_an_adapter(self):
        with tempfile.TemporaryDirectory() as directory:
            dummy_adapter = Path(directory) / 'dummy_adapter'  # never executed: the runner refuses it
            for arguments in (('--profile', PROFILE_ID, '--profile', 'hub-http-v1@1.1.0'),
                              ('--profile', PROFILE_ID, '--adapter', str(dummy_adapter))):
                with self.subTest(arguments):
                    result = run_script(ROOT / 'conformance/runner.py', *arguments, '--json')
                    self.assertEqual(result.returncode, 2, result.stdout.decode())
                    self.assertIn(b'"error"', result.stdout)

    def test_a_bad_descriptor_path_fails_without_echoing_it(self):
        secret_path = '/nonexistent/synthetic-secret-descriptor.json'
        result = run_script(ROOT / 'conformance/runner.py', '--profile', PROFILE_ID, '--config', secret_path, '--json')
        self.assertEqual(result.returncode, 1)
        self.assertNotIn(b'synthetic-secret-descriptor', result.stdout + result.stderr)
        summary = json.loads(result.stdout)
        self.assertEqual(summary['failed'], 1)
        self.assertEqual(summary['not_run'], 50)
        failed = [item for item in summary['results'] if item['status'] == 'failed']
        self.assertEqual(failed[0]['case_id'], 'native/descriptor')


# ---------------------------------------------------------------------------
# Native checks against an in-memory Hub
# ---------------------------------------------------------------------------
VEHICLE_MAIN = '22222222-2222-4222-8222-222222222221'
VEHICLE_OTHER = '22222222-2222-4222-8222-222222222222'
VEHICLE_EMPTY = '22222222-2222-4222-8222-222222222223'
VEHICLE_HIDDEN = '22222222-2222-4222-8222-222222222224'
PAIRING_ID = '33333333-3333-4333-8333-333333333333'
T0 = 1788565900000
GRACE_MS = 86400000
CURSOR_KINDS = {'drives': 1, 'charges': 2, 'drive_positions': 3, 'charge_samples': 4}
NIL_VEHICLE = '00000000-0000-0000-0000-000000000000'
UUID_TEXT = re.compile(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}')
# every route kind that takes a vehicle id or a pack name, in the order the malformed-identifier case reaches them
IDENTIFIER_KINDS = ('current', 'drives', 'drive', 'drive_positions', 'charges', 'charge', 'charge_samples', 'sync_manifest', 'pack')
# the device_name values the claim case sends before the real claim, written out here: a Hub must answer each with 422 and consume nothing
CLAIM_REFUSED = (('empty', ''), ('129 bytes', 'x' * 129), ('65 two-byte characters', '\u00e9' * 65), ('newline', 'a\nb'), ('DEL', 'a\x7fb'), ('C1 control character', 'a\u0085b'))


def token(label):
    return hashlib.sha256(label.encode()).hexdigest()


def refused_device_name(name):
    """The device_name rule of the contract, written out here independently of the generator and of the conformance module:
    1 to 128 UTF-8 bytes and no control character (the Cc category, which is what the Hub's char::is_control tests)."""
    return not isinstance(name, str) or not 1 <= len(name.encode('utf-8')) <= 128 or any(unicodedata.category(char) == 'Cc' for char in name)


class Device:
    def __init__(self, label, grants):
        self.device_id = str(uuid.UUID(hashlib.sha256(('device ' + label).encode()).hexdigest()[:32]))
        self.token, self.grants, self.grace, self.revoked = token(label), set(grants), {}, False


class FakeHub:
    """A small Hub that follows the 1.2.0 contract. `quirks` switch single behaviours off to prove the checks bite.

    A quirk name alone breaks every route it can apply to; `name:kind` breaks one route kind only.
    """

    def __init__(self, quirks=()):
        self.quirks = set(quirks)
        self.now = T0 + 1000
        self.observed = T0
        self.claimed = False
        self.devices = {
            'bearer': Device('bearer', {VEHICLE_MAIN, VEHICLE_OTHER, VEHICLE_EMPTY, VEHICLE_HIDDEN}),
            'second_bearer': Device('second_bearer', {VEHICLE_OTHER}),
            'disposable_bearer': Device('disposable_bearer', {VEHICLE_MAIN}),
            'rotation_bearer': Device('rotation_bearer', {VEHICLE_MAIN})}
        if 'disposable_unusable' in self.quirks:
            self.devices['disposable_bearer'].revoked = True
        self.vehicles = {VEHICLE_MAIN, VEHICLE_OTHER, VEHICLE_EMPTY, VEHICLE_HIDDEN}
        self.secrets = {name: device.token for name, device in self.devices.items()}
        self.secrets['invitation_secret'] = token('invitation secret')
        self.minted = []
        self.drives = []
        self.positions = {}
        self.charges = []
        self.samples = {}
        for index in range(1, 6):
            drive = example('drive')
            drive.update(id=100 + index, vehicle_id=VEHICLE_MAIN, start_date_ms=T0 + index * 1000000, end_date_ms=T0 + index * 1000000 + 60000)
            self.drives.append(drive)
            self.positions[drive['id']] = []
            for step in range(1, 5):
                position = copy.deepcopy(example('positions')['items'][0])
                position.update(id=drive['id'] * 10 + step, drive_id=drive['id'], date_ms=drive['start_date_ms'] + step * 1000)
                self.positions[drive['id']].append(position)
        for index in range(1, 4):
            charge = example('charge')
            charge.update(id=200 + index, vehicle_id=VEHICLE_MAIN, start_date_ms=T0 + index * 2000000, end_date_ms=T0 + index * 2000000 + 90000)
            self.charges.append(charge)
            self.samples[charge['id']] = []
            for step in range(1, 5):
                sample = copy.deepcopy(example('charge-samples')['items'][0])
                sample.update(id=charge['id'] * 10 + step, charge_id=charge['id'], timestamp_ms=charge['start_date_ms'] + step * 60000)
                self.samples[charge['id']].append(sample)

    def quirk(self, name, kind=None):
        """True when `name` is set for every route, or `name:kind` for this one."""
        return name in self.quirks or (kind is not None and name + ':' + kind in self.quirks)

    # -- responses ---------------------------------------------------------
    @staticmethod
    def empty(status, **headers):
        return conf.Response(status, {key.replace('_', '-'): value for key, value in headers.items()}, b'')

    def unauthorized(self):
        headers = {} if 'no_challenge' in self.quirks else {'www-authenticate': 'Bearer'}
        return conf.Response(401, headers, b'')

    def json(self, status, value, *, etag=False, spaced=False):
        body = json.dumps(value, separators=(', ', ': ') if spaced else (',', ':')).encode()
        headers = {'content-type': 'application/json', 'cache-control': 'no-store'}
        if etag:
            headers['etag'] = '"' + ('0' * 64 if 'etag_wrong' in self.quirks else hashlib.sha256(body).hexdigest()) + '"'
        return conf.Response(status, headers, body)

    def error(self, status, code, message=None):
        return self.json(status, {'error': {'code': code, 'message': message or code.replace('_', ' ')}})

    # -- routes ----------------------------------------------------------------
    @staticmethod
    def route_kind(rest):
        """The route kind of the path after /v1/vehicles/{vehicle_id}."""
        if rest == ['current']:
            return 'current'
        if rest[0] == 'sync':
            return 'sync_manifest' if rest[1:] == ['manifest'] else 'sync'
        owner = {'drives': ('drives', 'drive', 'drive_positions'), 'charges': ('charges', 'charge', 'charge_samples')}.get(rest[0])
        return owner[len(rest) - 1] if owner and len(rest) <= 3 else None

    def kind_of(self, segments):
        if segments == ['v1', 'vehicles']:
            return 'vehicles'
        if len(segments) >= 4 and segments[:2] == ['v1', 'vehicles']:
            return self.route_kind(segments[3:])
        if len(segments) == 4 and segments[:3] == ['v1', 'packs', 'sha256']:
            return 'pack'
        return None

    @staticmethod
    def undecodable(raw_segment):
        """True when the percent-decoding of a raw path segment is not valid UTF-8 (the Hub's framework answers such a segment 400 text/plain)."""
        try:
            urllib.parse.unquote_to_bytes(raw_segment).decode('utf-8')
        except UnicodeDecodeError:
            return True
        return False

    @staticmethod
    def invalid_utf8_response():
        return conf.Response(400, {'content-type': 'text/plain; charset=utf-8'}, b'Invalid URL: Invalid UTF-8 in `vehicle_id`')

    # -- authentication ------------------------------------------------------
    def authenticate(self, bearer, kind=None):
        for device in self.devices.values():
            if device.revoked and 'revoke_noop' not in self.quirks and not self.quirk('revoked_reads', kind):
                continue
            if bearer == device.token:
                return device
            grace = device.grace.get(bearer)
            if grace is not None and self.now < grace[1]:
                return device
        return None

    # -- entry point ---------------------------------------------------------
    def exchange(self, method, path, *, bearer=None, body=None, headers=None):
        headers = {key.lower(): value for key, value in (headers or {}).items()}
        parts = urllib.parse.urlsplit(path)
        segments = [urllib.parse.unquote(item) for item in parts.path.split('/')[1:]]
        query = urllib.parse.parse_qsl(parts.query, keep_blank_values=True)
        if segments == ['.well-known', 'teslatlas-hub'] and method == 'GET':
            value = example('discovery-unsigned' if 'base_capabilities' in self.quirks else 'discovery')
            if 'discovery_old_profile' in self.quirks:
                value['profile'] = 'hub-http-v1@1.1.0'
            if 'extra_capability' in self.quirks:
                value['capabilities'] = value['capabilities'] + ['query.metadata', 'commands.send']
            if 'revoke_capability_only' in self.quirks:  # paired-device authentication on, no cursor key: no page route, no pack
                value = example('discovery-unsigned')
                value['capabilities'] = value['capabilities'] + ['auth.revoke']
            return self.json(200, value)
        if segments == ['healthz']:
            return self.json(200, example('health'))
        if segments == ['readyz']:
            return self.json(200, example('ready'))
        if len(segments) == 4 and segments[:2] == ['v1', 'pairings'] and segments[3] == 'claim' and method == 'POST':
            return self.claim(segments[2], body)
        if 'revoke_again_204' in self.quirks and segments == ['v1', 'device', 'revoke'] and method == 'POST' \
                and any(item.revoked and item.token == bearer for item in self.devices.values()):
            return self.empty(204)
        if 'rotate_after_grace' in self.quirks and segments == ['v1', 'device', 'rotate'] and bearer == token('expired grace'):
            return self.json(200, {'device_id': self.devices['bearer'].device_id, 'access_token': token('late successor'), 'expires_at_ms': self.now + 2592000000})
        if 'expired_grace_reads' in self.quirks and segments == ['v1', 'vehicles'] and bearer == token('expired grace'):
            return self.json(200, {'vehicles': []})
        kind = self.kind_of(segments)
        undecodable = any(self.undecodable(item) for item in parts.path.split('/')[1:])
        device = self.authenticate(bearer, kind)
        if device is None:
            if undecodable and self.quirk('undecodable_unauthenticated_400', kind):  # the path is read before the bearer is checked
                return self.invalid_utf8_response()
            return self.unauthorized()
        if undecodable and self.quirk('undecodable_400', kind):  # the answer of the Hub's framework for any segment that is not UTF-8
            return self.invalid_utf8_response()
        if segments == ['v1', 'device', 'rotate'] and method == 'POST':
            if 'grace_rejects_rotate_retry' in self.quirks and bearer != device.token:
                return self.unauthorized()
            return self.rotate(device, bearer)
        if segments == ['v1', 'device', 'revoke'] and method == 'POST':
            if body:
                if 'revoke_over_limit_413' in self.quirks and len(body) > 4096:  # the default body extractor of the Hub's HTTP layer
                    return conf.Response(413, {'content-type': 'text/plain; charset=utf-8'}, b'Failed to buffer the request body: length limit exceeded')
                if 'revoke_body_revokes' in self.quirks:
                    device.revoked = True
                    return self.empty(204)
                if 'revoke_body_ignored' in self.quirks:
                    return self.empty(204)
                device.revoked = device.revoked or 'revoke_body_400_revokes' in self.quirks
                return conf.Response(400, {'content-type': 'text/plain'}, b'request body not allowed')
            if 'revoke_noop' not in self.quirks:
                device.revoked = True
            return self.empty(404 if 'revoke_answers_404' in self.quirks else 204)
        if segments == ['v1', 'vehicles']:
            granted = sorted(self.vehicles if 'list_leaks' in self.quirks else device.grants & self.vehicles)
            if 'list_omits_granted' in self.quirks:
                granted = [vehicle for vehicle in granted if vehicle != VEHICLE_MAIN]
            return self.json(200, {'vehicles': [{'vehicle_id': vehicle, 'display_name': None} for vehicle in granted]})
        if len(segments) == 4 and segments[:3] == ['v1', 'packs', 'sha256']:
            # Like the Hub, the route takes an object name: the digest plus .sqlite.zst. Any other name is an empty 404 before a lookup.
            if not segments[3].endswith('.sqlite.zst'):
                return self.error(404, 'vehicle_not_found') if self.quirk('malformed_vehicle_wrong_form', 'pack') else self.empty(404)
            digest = segments[3][:-len('.sqlite.zst')]
            if digest == token('pack'):  # the digest of a pack that only VEHICLE_HIDDEN owns, so only a device granted it can read it
                if VEHICLE_HIDDEN in device.grants or 'pack_streams_ungranted' in self.quirks:
                    return conf.Response(200, {'content-type': 'application/octet-stream'}, b'synthetic pack bytes')
                if 'pack_differs' in self.quirks:
                    return conf.Response(404, {'content-type': 'application/octet-stream'}, b'')
            return self.empty(404)
        if len(segments) >= 4 and segments[:2] == ['v1', 'vehicles']:
            return self.vehicle_route(device, segments, query, headers)
        return self.empty(404)

    def claim(self, pairing_id, body):
        try:
            request = json.loads(body)
        except (TypeError, ValueError):
            return conf.Response(400, {'content-type': 'text/plain'}, b'invalid json')
        name = request.get('device_name')
        if refused_device_name(name) and 'claim_name_unchecked' not in self.quirks and 'claim_name_accepted=' + ascii(name) not in self.quirks:
            if 'claim_name_503' in self.quirks:  # what the Hub answers today: the store refuses the name and the handler maps the error to an empty 503
                return self.empty(503)
            self.claimed = self.claimed or 'claim_name_consumes' in self.quirks  # a refusal that still burned the invitation
            if 'claim_name_422_json' in self.quirks:
                return self.error(422, 'invalid_query')
            if 'claim_name_422_empty' in self.quirks:
                return self.empty(422)
            return conf.Response(422, {'content-type': 'text/plain; charset=utf-8'}, b'Failed to deserialize the JSON body into the target type: device_name')
        replay = self.claimed and 'claim_replayable' not in self.quirks
        if pairing_id != PAIRING_ID or replay or request.get('secret') != self.secrets['invitation_secret']:
            return self.empty(401)
        self.claimed = True
        device = Device('claimed', {VEHICLE_MAIN})
        self.devices['claimed'] = device
        self.secrets['claimed'] = device.token
        return self.json(200, {'device_id': device.device_id, 'access_token': device.token, 'expires_at_ms': self.now + 2592000000})

    def rotate(self, device, bearer):
        if bearer == device.token:
            if 'rotate_same_token' in self.quirks:
                return self.json(200, {'device_id': device.device_id, 'access_token': bearer, 'expires_at_ms': self.now + 2592000000})
            successor = token('successor of ' + bearer)
            if 'no_grace' not in self.quirks:
                device.grace[bearer] = (successor, self.now + GRACE_MS)
            if 'successor_rejected' not in self.quirks:
                device.token = successor
            self.secrets['successor of ' + bearer] = successor
            return self.json(200, {'device_id': device.device_id, 'access_token': successor, 'expires_at_ms': self.now + 2592000000})
        successor = device.grace[bearer][0]
        if 'retry_new_successor' in self.quirks:
            successor = token('second successor of ' + bearer)
            self.secrets['second successor of ' + bearer] = successor
            device.token = successor
        value = {'device_id': device.device_id, 'access_token': successor, 'expires_at_ms': self.now + 2592000000}
        if 'retry_other_device' in self.quirks:
            value['device_id'] = str(uuid.UUID(hashlib.sha256(b'another device').hexdigest()[:32]))
        if 'retry_with_reason' in self.quirks:
            value['reason'] = 'max_lifetime'
        return self.json(200, value)

    # -- vehicle routes ----------------------------------------------------------
    def vehicle_route(self, device, segments, query, headers):
        vehicle = segments[2]
        rest = segments[3:]
        kind = self.route_kind(rest)
        known = vehicle in self.vehicles
        granted = known and vehicle in device.grants
        json_route = rest[0] in ('drives', 'charges')
        malformed = UUID_TEXT.fullmatch(vehicle) is None
        if vehicle == NIL_VEHICLE and self.quirk('nil_vehicle_503', kind):  # the nil UUID is not a vehicle, but the Hub's active-vehicle check fails on it
            return self.empty(503) if kind == 'current' else self.error(503, 'service_unavailable')
        if not granted:
            if rest == ['current']:
                if 'ungranted_differs:current' in self.quirks and known:
                    return self.error(404, 'vehicle_not_found')
                if malformed and self.quirk('malformed_vehicle_wrong_form', kind):
                    return self.error(404, 'vehicle_not_found')
                return self.empty(404)
            if self.quirk('query_before_access', kind) and ('limit', '0') in query:
                return self.error(400, 'invalid_limit')
            if rest[0] == 'sync' and 'sync_ungranted_differs' in self.quirks and known:
                return self.empty(404)
            if malformed and (rest[0] == 'sync') != self.quirk('malformed_vehicle_wrong_form', kind):
                return self.empty(404)  # a vehicle id that is not a UUID is an empty 404 on a sync route (the Hub parses it before any lookup)
            if self.quirk('ungranted_differs', kind) and known:
                return self.error(404, 'vehicle_not_found', 'not granted to this device')
            if self.quirk('ungranted_wrong_code', kind):  # the same answer for an unknown vehicle, but the code of an item that is missing
                return self.error(404, 'drive_not_found' if kind in ('drive', 'drive_positions') else 'charge_not_found')
            return self.error(404, 'vehicle_not_found')  # sync routes keep hub-sync-v1's JSON vehicle_not_found for an unknown vehicle too
        if rest == ['current']:
            value = example('current')
            has_data = vehicle == VEHICLE_MAIN or (vehicle == VEHICLE_EMPTY and 'empty_current_has_data' in self.quirks)
            value.update(vehicle_id=VEHICLE_OTHER if 'current_wrong_vehicle' in self.quirks else vehicle, observed_at_ms=self.observed if has_data else None)
            return self.json(200, value)
        if rest[0] == 'sync':
            return self.empty(404)
        if not json_route:
            return self.empty(404)
        data = {'drives': self.drives, 'charges': self.charges} if vehicle == VEHICLE_MAIN else {'drives': [], 'charges': []}
        owner = 'drives' if rest[0] == 'drives' else 'charges'
        if len(rest) == 1:
            return self.page(owner, data[owner], vehicle, 0, query, headers)
        item_kind = 'drive' if owner == 'drives' else 'charge'
        identifier = rest[1]
        valid = re.fullmatch(r'[1-9][0-9]*', identifier) is not None and int(identifier) <= I64_MAX
        code = 'drive_not_found' if owner == 'drives' else 'charge_not_found'
        if not valid and self.quirk('invalid_id_400', item_kind):
            return self.error(400, 'invalid_query')
        parent = next((item for item in data[owner] if valid and item['id'] == int(identifier)), None)
        if parent is None:
            wrong = self.quirk('unknown_wrong_code', item_kind) or (len(rest) == 3 and self.quirk('nested_unknown_wrong_code', item_kind))
            response = self.error(404, 'vehicle_not_found' if wrong else code)
            if identifier == 'abc' and len(rest) == 2 and self.quirk('invalid_id_shape', item_kind):
                response.headers['content-type'] = 'application/json; charset=utf-8'
            return response
        if len(rest) == 2:
            if 'extra_field' in self.quirks:
                parent = dict(parent, undocumented_field=1)
            if self.quirk('item_differs', item_kind):
                parent = dict(parent, **{'start_address' if owner == 'drives' else 'address': 'Another place'})
            if self.quirk('item_wrong_id', item_kind):
                parent = dict(parent, id=parent['id'] + 1)
            if self.quirk('item_wrong_vehicle', item_kind):
                parent = dict(parent, vehicle_id=VEHICLE_OTHER)
            return self.json(200, parent)
        if rest[2:] == ['positions'] and owner == 'drives':
            return self.page('drive_positions', self.positions[parent['id']], vehicle, parent['id'], query, headers)
        if rest[2:] == ['samples'] and owner == 'charges':
            return self.page('charge_samples', self.samples[parent['id']], vehicle, parent['id'], query, headers)
        return self.empty(404)

    # -- pages -----------------------------------------------------------------
    def cursor_for(self, kind, vehicle, scope, from_ms, to_ms, last, keys):
        payload = bytes([1, CURSOR_KINDS[kind]]) + uuid.UUID(vehicle).bytes + struct.pack('>qqqqq', scope, from_ms, to_ms, last[keys[0]], last['id'])
        return 'tqp1.' + payload.hex() + '.' + hmac.new(KEY, DOMAIN + payload, hashlib.sha256).hexdigest()

    def read_cursor(self, text, kind, vehicle, scope, from_ms, to_ms):
        match = re.fullmatch(r'tqp1\.([0-9a-f]{116})\.([0-9a-f]{64})', text)
        if match is None:
            return None
        payload = bytes.fromhex(match.group(1))
        if not self.quirk('no_tag_check', kind) and not hmac.compare_digest(match.group(2), hmac.new(KEY, DOMAIN + payload, hashlib.sha256).hexdigest()):
            return None
        found_scope, found_from, found_to, key_a, key_b = struct.unpack('>qqqqq', payload[18:58])
        if payload[0] != 1 or (payload[1] != CURSOR_KINDS[kind] and not self.quirk('cursor_ignores_kind', kind)):
            return None
        if uuid.UUID(bytes=payload[2:18]) != uuid.UUID(vehicle) and not self.quirk('cursor_ignores_vehicle', kind):
            return None
        if found_scope != scope and not self.quirk('cursor_ignores_scope', kind):
            return None
        if (found_from, found_to) != (from_ms, to_ms) and not self.quirk('cursor_ignores_window', kind):
            return None
        return key_a, key_b

    def foreign(self, kind, item):
        """The same item attributed to something the request did not ask for."""
        if kind == 'drive_positions':
            return dict(item, drive_id=item['drive_id'] + 1000)
        if kind == 'charge_samples':
            return dict(item, charge_id=item['charge_id'] + 1000)
        return dict(item, vehicle_id=VEHICLE_OTHER)

    def page(self, kind, items, vehicle, scope, query, headers):
        keys, direction = PAGE_ORDER[kind]
        default, minimum, maximum = PAGE_LIMITS[kind]
        allowed = ('from_ms', 'to_ms', 'limit', 'cursor')
        params = {}
        for name, value in query:
            if name in params or (name not in allowed and not self.quirk('unknown_param_ignored', kind)):
                return self.error(400, 'invalid_query')
            if name in allowed:
                params[name] = value
        numbers = {}
        for name, fallback in (('from_ms', 0), ('to_ms', I64_MAX), ('limit', default)):
            text = params.get(name)
            low, high = (I64_MIN if self.quirk('limit_parsed_signed', kind) else 0, 2 ** 32 - 1) if name == 'limit' else (I64_MIN, I64_MAX)
            if text is None:
                numbers[name] = fallback
            elif re.fullmatch(r'-?[0-9]{1,19}', text) and low <= int(text) <= high:
                numbers[name] = int(text)
            elif 'malformed_accepted=' + name + '=' + text in self.quirks:  # one malformed value read as if the parameter were absent
                numbers[name] = fallback
            elif self.quirk('malformed_wrong_code', kind):  # a malformed value answered with the code of the parameter's range check
                return self.error(400, 'invalid_limit' if name == 'limit' else 'invalid_time_range')
            else:
                return self.error(400, 'invalid_query')
        from_ms, to_ms, limit = numbers['from_ms'], numbers['to_ms'], numbers['limit']
        if (from_ms < 0 and not self.quirk('negative_from_ok', kind)) or to_ms < 0 or (from_ms >= to_ms and not self.quirk('time_range_unchecked', kind)):
            return self.error(400, 'invalid_time_range')
        if limit == 0 and self.quirk('limit_zero_ok', kind):
            limit = default
        if limit > maximum and self.quirk('limit_clamped', kind):
            limit = maximum
        if not minimum <= limit <= maximum and not (kind == 'drive_positions' and 'positions_no_limit_check' in self.quirks):
            return self.error(400, 'invalid_limit')
        after = None
        if 'cursor' in params and not (self.quirk('malformed_cursor_ignored', kind) and not params['cursor'].startswith('tqp1.')):
            after = self.read_cursor(params['cursor'], kind, vehicle, scope, from_ms, to_ms)
            if after is None:
                return self.error(400, 'invalid_cursor')
        descending = direction == 'descending'
        key = lambda item: (item[keys[0]], item['id'])  # noqa: E731
        everything = self.quirk('empty_window_items', kind) and from_ms >= I64_MAX - 1000

        def inside(item):
            value = item[keys[0]]
            if everything:
                return True
            if not self.quirk('from_ignored', kind) and (value < from_ms or (value == from_ms and self.quirk('from_exclusive', kind))):
                return False
            return value < to_ms or (value == to_ms and self.quirk('to_inclusive', kind))

        ordered = sorted((item for item in items if inside(item)), key=key, reverse=descending != self.quirk('page_unordered', kind))
        if after is not None:
            if self.quirk('keyset_duplicates', kind):
                ordered = [item for item in ordered if (key(item) <= after if descending else key(item) >= after)]
            else:
                ordered = [item for item in ordered if (key(item) < after if descending else key(item) > after)]
            if self.quirk('keyset_skips', kind):
                ordered = ordered[1:]
        chosen = ordered if self.quirk('limit_ignored', kind) else ordered[:limit + 1 if self.quirk('page_over_limit', kind) else limit]
        cursor = self.cursor_for(kind, vehicle, scope, from_ms, to_ms, chosen[-1], keys) if chosen and len(ordered) > len(chosen) else None
        if self.quirk('empty_window_cursor', kind) and not chosen and items and from_ms >= I64_MAX - 1000:  # an empty page that still points at more
            cursor = self.cursor_for(kind, vehicle, scope, from_ms, to_ms, items[-1], keys)
        if 'extra_field' in self.quirks:
            chosen = [dict(item, undocumented_field=1) for item in chosen]
        if self.quirk('page_foreign_parent', kind) and chosen:
            chosen = chosen[:-1] + [self.foreign(kind, chosen[-1])]
        value = {'items': chosen, 'next_cursor': cursor}
        if self.quirk('page_oversize', kind):
            value['padding'] = 'x' * 1100000
        response = self.json(200, value, etag=True)
        header = headers.get('if-none-match')
        ignores = 'nested_ignores_validator' in self.quirks and kind in ('drive_positions', 'charge_samples')
        if header is not None and not ignores and (header == response.headers['etag'] or self.quirk('any_validator_304', kind)):
            etag = '"' + '1' * 64 + '"' if 'etag_304_differs' in self.quirks else response.headers['etag']
            return conf.Response(304, {'etag': etag, 'cache-control': 'no-store'}, b'')
        if header is not None and self.quirk('unstable_etag', kind):
            return self.json(200, value, etag=True, spaced=True)
        return response


def write_private(path, value):
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, 'wb') as stream:
        stream.write(json.dumps(value).encode())


class NativeTests(unittest.TestCase):
    ENDPOINT = 'https://127.0.0.1:8443'

    @classmethod
    def setUpClass(cls):
        cls.profile = conf.Profile(PROFILE)

    def environment(self, hub, *, drop=(), receipt_mode='atomic', overrides=None):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        certificate = root / 'ca.pem'
        certificate.write_text('synthetic')
        invitation = dict(example('invitation'), pairingId=PAIRING_ID, secret=hub.secrets['invitation_secret'], endpoint=self.ENDPOINT,
                          expiresAtMs=int(time.time() * 1000) + 900000)
        invitation['pairingUri'] = 'teslatlas-hub://pair?' + urllib.parse.urlencode(
            {'endpoint': self.ENDPOINT, 'pairing_id': PAIRING_ID, 'secret': invitation['secret'], 'tls_pin': invitation['tlsPin']})
        write_private(root / 'invitation.json', invitation)
        inputs = {
            'bearer': hub.devices['bearer'].token, 'second_bearer': hub.devices['second_bearer'].token,
            'disposable_bearer': hub.devices['disposable_bearer'].token, 'rotation_bearer': hub.devices['rotation_bearer'].token,
            'expired_grace_bearer': token('expired grace'), 'vehicle_id': VEHICLE_MAIN, 'other_vehicle_id': VEHICLE_OTHER,
            'empty_vehicle_id': VEHICLE_EMPTY, 'ungranted_vehicle_id': VEHICLE_HIDDEN, 'drive_id': 105, 'other_drive_id': 104,
            'charge_id': 203, 'other_charge_id': 202, 'ungranted_pack_digest': token('pack'), 'invitation_path': str(root / 'invitation.json'),
            'update_request_path': str(root / 'update-request'), 'update_receipt_path': str(root / 'update-receipt')}
        inputs.update(overrides or {})
        for name in drop:
            del inputs[name]
        if 'expired_grace_bearer' in inputs:
            hub.secrets['expired grace'] = inputs['expired_grace_bearer']
        descriptor = {'endpoint': self.ENDPOINT, 'certificate_path': str(certificate), 'tls_pin': None, 'inputs': inputs}
        stop = threading.Event()

        def harness():
            request, receipt = Path(inputs.get('update_request_path', root / 'x')), root / 'update-receipt'
            while not stop.is_set() and receipt_mode != 'never':
                if request.exists() and not receipt.exists():
                    if receipt_mode != 'stale':  # 'stale' is a harness that reports success without appending the observation
                        hub.observed += 1000
                    if receipt_mode in ('atomic', 'stale', 'failed'):  # a private temporary file renamed into place: the path never exists without content
                        partial = receipt.with_name('update-receipt.partial')
                        write_private(partial, {'status': 'failed' if receipt_mode == 'failed' else 'passed'})
                        os.replace(partial, receipt)
                    else:  # a harness that writes in place: the path exists, empty, before the content arrives
                        descriptor = os.open(receipt, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                        if receipt_mode == 'slow':
                            time.sleep(0.35)
                            with os.fdopen(descriptor, 'wb') as stream:
                                stream.write(json.dumps({'status': 'passed'}).encode())
                        else:
                            os.close(descriptor)
                    return
                time.sleep(0.005)

        thread = threading.Thread(target=harness, daemon=True)
        thread.start()

        def stop_harness():
            stop.set()
            thread.join(2)

        self.stop_harness = stop_harness
        self.addCleanup(stop_harness)
        return descriptor

    def start(self, hub, *, drop=(), timeout=None, clock=time.monotonic, receipt_mode='atomic', overrides=None):
        descriptor = self.environment(hub, drop=drop, receipt_mode=receipt_mode, overrides=overrides)
        patcher = mock.patch.object(conf.checks, 'NativeClient', lambda *arguments, **options: hub)
        patcher.start()
        self.addCleanup(patcher.stop)
        return conf.NativeRun(self.profile, descriptor, timeout=timeout, clock=clock, client=hub)

    def run_cases(self, hub, case_ids, **options):
        run = self.start(hub, **options)
        for case_id in case_ids:
            run.execute(case_id)
        self.stop_harness()  # a test of many runs would otherwise keep one polling thread for each of them
        return run.results

    def assert_clean(self, hub, results):
        text = json.dumps(results) + json.dumps(conf.summarize(list(results.values()) if isinstance(results, dict) else results, 'x', native_requested=True))
        for name, secret in hub.secrets.items():
            self.assertNotIn(secret, text, name)
        self.assertNotIn(VEHICLE_HIDDEN, text)
        self.assertNotIn('Authorization', text)


class NativeFullRunTests(NativeTests):
    def test_every_case_passes_against_a_conforming_hub(self):
        hub = FakeHub()
        log = []
        exchange = hub.exchange

        def recording(method, path, **options):
            response = exchange(method, path, **options)
            log.append((method, urllib.parse.urlsplit(path).path.split('/')[-1], response.status))
            return response

        hub.exchange = recording
        results = self.start(hub).run()
        self.assertGreater(len(log), 120)
        for status in (200, 304, 400, 401, 404):
            self.assertIn(status, {item[2] for item in log})
        for last in ('positions', 'samples'):  # the error cases reach the nested page routes too
            self.assertIn(('GET', last, 400), log)
        self.assertEqual([item['case_id'] for item in results], CASE_IDS)
        self.assertEqual([item for item in results if item['status'] != 'passed'], [])
        self.assertTrue(all(item['scope'] == 'native' for item in results))
        self.assert_clean(hub, results)

    def test_a_conforming_hub_is_complete_through_the_summary(self):
        hub = FakeHub()
        results = conf.check_offline(PROFILE) + self.start(hub).run()
        summary = conf.summarize(results, 'a' * 64, native_requested=True)
        self.assertEqual((summary['runs'], summary['passed'], summary['failed'], summary['not_run']), (61, 61, 0, 0))
        self.assertTrue(summary['complete'])
        self.assertEqual(summary['provenance'], 'actual-hub')
        self.assert_clean(hub, results)

    def test_missing_inputs_are_not_run_and_named_never_passed(self):
        hub = FakeHub()
        keep = {'bearer', 'vehicle_id'}
        drop = [name for name in load('cases.json')['inputs'] if name not in keep]
        results = self.start(hub, drop=drop).run()
        cases = {case['id']: case for case in load('cases.json')['cases']}
        for item in results:
            missing = [name for name in cases[item['case_id']]['inputs'] if name not in keep]
            with self.subTest(item['case_id']):
                if missing:
                    self.assertEqual(item['status'], 'not_run')
                    self.assertEqual(item['missing'], missing)
                else:
                    self.assertIn(item['status'], ('passed', 'not_run'))
        by_id = {item['case_id']: item for item in results}
        self.assertEqual(by_id['ungranted-pack-404']['missing'], ['second_bearer', 'ungranted_pack_digest'])
        self.assertEqual(by_id['revoke-then-401']['missing'], ['disposable_bearer'])
        self.assertEqual(by_id['rotation-after-grace-401']['missing'], ['expired_grace_bearer'])
        self.assertEqual(by_id['claim-success']['missing'], ['invitation_path'])
        self.assertEqual(by_id['current-empty']['missing'], ['empty_vehicle_id'])
        self.assertEqual(by_id['drive-success']['missing'], ['drive_id'])
        self.assertEqual(by_id['drives-success']['status'], 'passed')
        self.assertEqual([item for item in results if item['status'] == 'failed'], [])
        summary = conf.summarize(results, 'a' * 64, native_requested=True)
        self.assertFalse(summary['complete'])
        self.assertGreater(summary['not_run'], 20)

    def test_data_that_is_absent_is_not_run_with_the_data_named(self):
        hub = FakeHub()
        hub.drives, hub.charges = [], []
        results = {item['case_id']: item for item in self.start(hub).run()}
        for case_id in ('drives-success', 'charges-success'):
            self.assertEqual(results[case_id]['status'], 'not_run', case_id)
            self.assertTrue(results[case_id]['missing'][0].startswith('data: '), case_id)

    def test_page_routes_that_are_not_advertised_are_not_run(self):
        hub = FakeHub({'base_capabilities'})
        results = {item['case_id']: item for item in self.start(hub).run()}
        self.assertEqual([item for item in results.values() if item['status'] == 'failed'], [])
        for case_id, capability in (('drives-success', 'query.drives'), ('charges-success', 'query.charges'), ('positions-success', 'query.positions'),
                                    ('charge-samples-success', 'query.charge.samples'), ('ungranted-pack-404', 'sync.packs')):
            self.assertEqual(results[case_id], {'scope': 'native', 'case_id': case_id, 'status': 'not_run', 'missing': ['capability ' + capability]})
        # a case that declares several routes names every capability it lacks, so one that cannot run all of them never runs part of them
        self.assertEqual(results['revoke-then-401'], {'scope': 'native', 'case_id': 'revoke-then-401', 'status': 'not_run',
                                                      'missing': ['capability auth.revoke', 'capability query.charges', 'capability sync.packs']})
        self.assertEqual(results['ungranted-vehicle-404']['missing'], ['capability query.drives', 'capability query.positions', 'capability query.charges',
                                                                      'capability query.charge.samples'])
        self.assertEqual(results['malformed-identifier-404']['missing'], ['capability query.drives', 'capability query.positions', 'capability query.charges',
                                                                         'capability query.charge.samples', 'capability sync.packs'])
        for case_id in ('discovery-success', 'discovery-profile', 'vehicles-success', 'current-success', 'rotate-success'):
            self.assertEqual(results[case_id]['status'], 'passed', case_id)

    def test_an_exhausted_time_budget_runs_nothing(self):
        hub = FakeHub()
        exchanges, original = [], hub.exchange
        hub.exchange = lambda *arguments, **options: (exchanges.append(arguments), original(*arguments, **options))[1]
        results = self.start(hub, timeout=0.0).run()
        self.assertEqual(exchanges, [])  # not even the read that precedes a comparison
        self.assertEqual({item['status'] for item in results}, {'not_run'})
        for item in results:
            self.assertTrue(item['missing'] == ['time budget'] or item['missing'][0].startswith('prerequisite '), item)
        self.assertEqual(hub.devices['rotation_bearer'].grace, {})
        self.assertFalse(hub.devices['disposable_bearer'].revoked)

    def test_a_receipt_that_exists_before_it_has_content_is_read_again(self):
        # A harness that writes the receipt in place makes the path exist before the content does; that is not a failure.
        results = self.run_cases(FakeHub(), ['discovery-success', 'later-current'], receipt_mode='slow')
        self.assertEqual(results['later-current'], {'scope': 'native', 'case_id': 'later-current', 'status': 'passed'})

    def test_a_receipt_that_never_gets_content_fails_as_unreadable(self):
        run = self.start(FakeHub(), receipt_mode='empty')
        run.execute('discovery-success')
        with mock.patch.object(conf.checks, 'RECEIPT_WAIT_SECONDS', 0.5):  # the harness's own limit, not the run budget
            run.execute('later-current')
        self.assertEqual(run.results['later-current'], {'scope': 'native', 'case_id': 'later-current', 'status': 'failed',
                                                        'detail': 'update receipt is unreadable'})

    def test_a_receipt_that_never_arrives_fails_the_harness_not_the_budget(self):
        run = self.start(FakeHub(), receipt_mode='never')
        run.execute('discovery-success')
        with mock.patch.object(conf.checks, 'RECEIPT_WAIT_SECONDS', 0.5):
            run.execute('later-current')
        self.assertEqual(run.results['later-current'], {'scope': 'native', 'case_id': 'later-current', 'status': 'failed',
                                                        'detail': 'the harness did not confirm the update'})

    def test_a_run_budget_that_ends_the_wait_is_not_run_never_a_failure_of_the_hub(self):
        # The harness is slow and the run budget is short: the Hub did nothing wrong, so the case did not run.
        for receipt_mode in ('never', 'empty'):
            with self.subTest(receipt_mode):
                run = self.start(FakeHub(), timeout=1.0, receipt_mode=receipt_mode)
                run.execute('discovery-success')
                self.assertEqual(run.results['discovery-success']['status'], 'passed')
                run.execute('later-current')
                self.assertEqual(run.results['later-current'], {'scope': 'native', 'case_id': 'later-current', 'status': 'not_run',
                                                                'missing': ['time budget']})

    def test_a_receipt_that_is_not_private_fails_at_once_as_unreadable(self):
        hub = FakeHub()
        run = self.start(hub, receipt_mode='empty')
        receipt = Path(run.inputs['update_receipt_path'])
        original = conf.hub_http.read_private

        def public_file(path):
            os.chmod(path, 0o644)
            return original(path)

        started = time.monotonic()
        with mock.patch.object(conf.hub_http, 'read_private', public_file):
            run.execute('discovery-success')
            run.execute('later-current')
        self.assertTrue(receipt.exists())
        self.assertEqual(run.results['later-current']['detail'], 'update receipt is unreadable')
        self.assertLess(time.monotonic() - started, 10)

    def test_dependent_cases_wait_for_their_prerequisite(self):
        hub = FakeHub()
        results = self.run_cases(hub, ['rotated-bearer-grace-valid', 'rotation-lost-response-retry', 'pairing-replay'])
        self.assertEqual(results['rotation-lost-response-retry'], {'scope': 'native', 'case_id': 'rotation-lost-response-retry', 'status': 'not_run',
                                                                    'missing': ['prerequisite rotate-success']})
        self.assertEqual(results['pairing-replay']['missing'], ['prerequisite claim-success'])
        self.assertEqual(hub.devices['rotation_bearer'].grace, {})


class NativeBreakageTests(NativeTests, Scratch):
    """Each variant of the fake Hub breaks one rule; the matching case must fail and carry no secret.

    EXPECTATIONS maps a quirk to (cases to run, case or cases that must fail). DETAILS pins the reason the first failing case gives.
    A quirk written `name:kind` breaks that route kind only, so a check that was narrowed to another route is caught too.
    """

    BASE = ('discovery-success',)
    PAGE_SUCCESS = {'drives': 'drives-success', 'drive_positions': 'positions-success', 'charges': 'charges-success', 'charge_samples': 'charge-samples-success'}
    SKIPPED = {'drives': 'drives: pages two at a time differ from the unpaged read', 'drive_positions': 'positions keyset: pages duplicate or miss an item',
               'charges': 'charges: single-item pages differ from the unpaged read', 'charge_samples': 'charge samples: single-item pages differ from the unpaged read'}
    EMPTY_WINDOW = {'drives': 'drives-success', 'drive_positions': 'positions-empty', 'charges': 'charges-empty', 'charge_samples': 'charge-samples-success'}
    # The case in which a Hub that ignores the limit is first caught for each page route (the case that reads it with a small limit).
    LIMITED = {'drives': 'scenario-page-2', 'drive_positions': 'positions-keyset-three-pages', 'charges': 'charges-success', 'charge_samples': 'charge-samples-success'}
    EXPECTATIONS = {
        'cursor_ignores_kind': (['cursor-kind-binding'], 'cursor-kind-binding'),
        'cursor_ignores_vehicle': (['cursor-vehicle-binding', 'invalid_cursor'], ('cursor-vehicle-binding', 'invalid_cursor')),
        'cursor_ignores_scope': (['cursor-scope-binding'], 'cursor-scope-binding'),
        'cursor_ignores_window': (['cursor-window-binding', 'cursor-time-binding'], ('cursor-window-binding', 'cursor-time-binding')),
        'no_tag_check': (['invalid_cursor'], 'invalid_cursor'),
        'ungranted_differs': (['ungranted-vehicle-404'], 'ungranted-vehicle-404'),
        'pack_differs': (['ungranted-pack-404'], 'ungranted-pack-404'),
        'list_leaks': (['ungranted-vehicles-list'], 'ungranted-vehicles-list'),
        'revoke_noop': (['revoke-then-401'], 'revoke-then-401'),
        'retry_new_successor': (['rotate-success', 'rotation-lost-response-retry'], 'rotation-lost-response-retry'),
        'extra_field': (['drives-success'], 'drives-success'),
        'etag_wrong': (['drive-conditional'], 'drive-conditional'),
        'invalid_id_400': (['drive-unknown'], 'drive-unknown'),
        'keyset_duplicates': (['positions-keyset-three-pages', 'scenario-page-2', 'charges-success'], ('positions-keyset-three-pages', 'scenario-page-2', 'charges-success')),
        'no_challenge': (['missing-bearer'], 'missing-bearer'),
        'positions_no_limit_check': (['invalid_limit'], 'invalid_limit'),
        'discovery_old_profile': (['discovery-profile'], 'discovery-profile'),
        'extra_capability': (['discovery-profile'], 'discovery-profile'),
        'nested_ignores_validator': (['page-conditional'], 'page-conditional'),
        'etag_304_differs': (['page-conditional'], 'page-conditional'),
        'revoke_again_204': (['revoke-then-401', 'revoke-again-401'], 'revoke-again-401'),
        'rotate_after_grace': (['rotation-after-grace-401'], 'rotation-after-grace-401'),
        'unknown_wrong_code': (['drive-unknown'], 'drive-unknown'),
        'query_before_access': (['ungranted-vehicle-404'], 'ungranted-vehicle-404'),
        'sync_ungranted_differs': (['ungranted-vehicle-404'], 'ungranted-vehicle-404'),
        'pack_streams_ungranted': (['ungranted-pack-404'], 'ungranted-pack-404'),
        # the plain reads
        'list_omits_granted': (['vehicles-success'], 'vehicles-success'),
        'current_wrong_vehicle': (['current-success'], 'current-success'),
        'empty_current_has_data': (['current-empty'], 'current-empty'),
        # revocation and pairing: each step of the cases must be able to fail on its own
        'revoke_answers_404': (['revoke-then-401'], 'revoke-then-401'),
        'revoke_body_revokes': (['revoke-then-401'], 'revoke-then-401'),
        'revoke_body_ignored': (['revoke-then-401'], 'revoke-then-401'),
        'revoke_body_400_revokes': (['revoke-then-401'], 'revoke-then-401'),
        'revoke_over_limit_413': (['revoke-then-401'], 'revoke-then-401'),
        'disposable_unusable': (['revoke-then-401'], 'revoke-then-401'),
        'revoked_reads:vehicles': (['revoke-then-401'], 'revoke-then-401'),
        'revoked_reads:current': (['revoke-then-401'], 'revoke-then-401'),
        'revoked_reads:charges': (['revoke-then-401'], 'revoke-then-401'),
        'revoked_reads:sync_manifest': (['revoke-then-401'], 'revoke-then-401'),
        'revoked_reads:pack': (['revoke-then-401'], 'revoke-then-401'),
        'claim_replayable': (['claim-success', 'pairing-replay'], 'pairing-replay'),
        'rotate_same_token': (['rotate-success'], 'rotate-success'),
        'no_grace': (['rotate-success', 'rotated-bearer-grace-valid', 'rotation-lost-response-retry'], ('rotated-bearer-grace-valid', 'rotation-lost-response-retry')),
        'grace_rejects_rotate_retry': (['rotate-success', 'rotation-lost-response-retry', 'rotation-grace-same-successor'],
                                       ('rotation-lost-response-retry', 'rotation-grace-same-successor')),
        'successor_rejected': (['rotate-success', 'rotated-bearer-valid'], 'rotated-bearer-valid'),
        'retry_other_device': (['rotate-success', 'rotation-lost-response-retry'], 'rotation-lost-response-retry'),
        'retry_with_reason': (['rotate-success', 'rotation-lost-response-retry'], 'rotation-lost-response-retry'),
        'expired_grace_reads': (['rotation-after-grace-401'], 'rotation-after-grace-401'),
        # items and their not-found shapes
        'item_differs:drive': (['drive-success'], 'drive-success'),
        'item_differs:charge': (['charge-success'], 'charge-success'),
        'item_wrong_id:drive': (['drive-success'], 'drive-success'),
        'item_wrong_id:charge': (['charge-success'], 'charge-success'),
        'item_wrong_vehicle:drive': (['drive-success'], 'drive-success'),
        'item_wrong_vehicle:charge': (['charge-success'], 'charge-success'),
        'invalid_id_shape:drive': (['drive-unknown'], 'drive-unknown'),
        'invalid_id_shape:charge': (['charge-unknown'], 'charge-unknown'),
        'unknown_wrong_code:charge': (['charge-unknown'], 'charge-unknown'),
        'nested_unknown_wrong_code:drive': (['drive-unknown'], 'drive-unknown'),
        'nested_unknown_wrong_code:charge': (['charge-unknown'], 'charge-unknown'),
        'invalid_id_400:charge': (['charge-unknown'], 'charge-unknown'),
        'ungranted_differs:current': (['ungranted-vehicle-404'], 'ungranted-vehicle-404'),
        'ungranted_differs:sync_manifest': (['ungranted-vehicle-404'], 'ungranted-vehicle-404'),
        # the device_name rule of the claim route: a refusal is 422 with a text body, and it consumes nothing
        'claim_name_unchecked': (['claim-success'], 'claim-success'),
        'claim_name_503': (['claim-success'], 'claim-success'),
        'claim_name_consumes': (['claim-success'], 'claim-success'),
        'claim_name_422_json': (['claim-success'], 'claim-success'),
        'claim_name_422_empty': (['claim-success'], 'claim-success')}
    # The reason a quirk must be caught for; the quirks not listed are held only to the fixed-label guard below.
    DETAILS = {
        'positions_no_limit_check': 'positions limit 0: expected HTTP 400, got 200',
        'discovery_old_profile': 'discovery names a different profile',
        'extra_capability': 'discovery advertises a token outside the profile',
        'nested_ignores_validator': 'expected HTTP 304, got 200',
        'etag_304_differs': 'the 304 does not carry the validator ETag',
        'revoke_again_204': 'second revoke: expected HTTP 401, got 204',
        'rotate_after_grace': 'rotate after the grace window: expected HTTP 401, got 200',
        'unknown_wrong_code': 'wrong not-found code',
        'query_before_access': 'expected HTTP 404, got 400',
        'sync_ungranted_differs': 'ungranted sync manifest: wrong not-found code',
        'pack_streams_ungranted': 'expected HTTP 404, got 200',
        'pack_differs': 'an ungranted digest differs from an unknown digest',
        'ungranted_differs': 'an ungranted vehicle differs from an unknown vehicle',
        'list_omits_granted': 'vehicles: the granted vehicle is not listed',
        'current_wrong_vehicle': 'current: vehicle identity mismatch',
        'empty_current_has_data': 'empty current: observed_at_ms is not null',
        'revoke_answers_404': 'revoke: expected HTTP 204, got 404',
        'revoke_body_revokes': 'revoke with a body: expected HTTP 400, got 204',
        'revoke_body_ignored': 'revoke with a body: expected HTTP 400, got 204',
        'revoke_body_400_revokes': 'bearer after a rejected revoke: expected HTTP 200, got 401',
        'revoke_over_limit_413': 'revoke with a body over the request limit: expected HTTP 400, got 413',
        'disposable_unusable': 'disposable bearer before revoke: expected HTTP 200, got 401',
        'revoked_reads:vehicles': 'vehicles after revoke: expected HTTP 401, got 200',
        'revoked_reads:current': 'current after revoke: expected HTTP 401, got 200',
        'revoked_reads:charges': 'a page after revoke: expected HTTP 401, got 200',
        'revoked_reads:sync_manifest': 'sync manifest after revoke: expected HTTP 401, got 404',
        'revoked_reads:pack': 'pack after revoke: expected HTTP 401, got 404',
        'claim_replayable': 'claim replay: expected HTTP 401, got 200',
        'rotate_same_token': 'rotate: the bearer was not replaced',
        'no_grace': 'prior bearer in the grace window: expected HTTP 200, got 401',
        'grace_rejects_rotate_retry': 'rotation retry: expected HTTP 200, got 401',
        'successor_rejected': 'successor bearer: expected HTTP 200, got 401',
        'retry_other_device': 'rotation retry: the retry did not return the same successor',
        'retry_with_reason': 'rotation retry: the retry did not return the same successor',
        'expired_grace_reads': 'vehicles after the grace window: expected HTTP 401, got 200',
        'item_differs:drive': 'drive: item differs from its listing entry',
        'item_differs:charge': 'charge: item differs from its listing entry',
        'item_wrong_id:drive': 'drive: identity mismatch',
        'item_wrong_id:charge': 'charge: identity mismatch',
        'item_wrong_vehicle:drive': 'drive: identity mismatch',
        'item_wrong_vehicle:charge': 'charge: identity mismatch',
        'invalid_id_shape:drive': 'drive: invalid identifiers return different shapes',
        'invalid_id_shape:charge': 'charge: invalid identifiers return different shapes',
        'unknown_wrong_code:charge': 'charge: wrong not-found code',
        'nested_unknown_wrong_code:drive': 'drive nested: wrong error code',
        'nested_unknown_wrong_code:charge': 'charge nested: wrong error code',
        'invalid_id_400:charge': 'expected HTTP 404, got 400',
        'ungranted_differs:current': 'current of an ungranted vehicle: expected empty response body',
        'ungranted_differs:sync_manifest': 'ungranted sync manifest: an ungranted vehicle differs from an unknown vehicle',
        'claim_name_unchecked': 'claim with a refused device_name (empty): expected HTTP 422, got 200',
        'claim_name_503': 'claim with a refused device_name (empty): expected HTTP 422, got 503',  # the answer of the current Hub
        'claim_name_consumes': 'claim: expected HTTP 200, got 401',
        'claim_name_422_json': 'claim with a refused device_name (empty): expected extractor text error',
        'claim_name_422_empty': 'claim with a refused device_name (empty): expected extractor text error'}

    @classmethod
    def per_route(cls):
        """One quirk per page route for every page-level rule: the success case of each route must catch it on its own."""
        scope = {'drives': 'another vehicle', 'charges': 'another vehicle', 'drive_positions': 'another parent', 'charge_samples': 'another parent'}
        for kind, success in cls.PAGE_SUCCESS.items():
            maximum = PAGE_LIMITS[kind][2]
            yield 'page_unordered:' + kind, ([success], success), 'items are not strictly ordered'
            yield 'page_foreign_parent:' + kind, ([success], success), 'item belongs to ' + scope[kind]
            yield 'from_exclusive:' + kind, ([success], success), 'from_ms is not inclusive'
            yield 'to_inclusive:' + kind, ([success], success), 'item lies outside the requested window'
            yield 'from_ignored:' + kind, ([success], success), 'item lies outside the requested window'
            yield 'page_over_limit:' + kind, ([cls.LIMITED[kind]], cls.LIMITED[kind]), 'page exceeds the requested limit'
            yield 'limit_ignored:' + kind, ([cls.LIMITED[kind]], cls.LIMITED[kind]), 'page exceeds the requested limit'
            yield 'page_oversize:' + kind, (['page-byte-cap'], 'page-byte-cap'), 'response exceeds byte limit'
            yield 'unknown_param_ignored:' + kind, (['invalid_query'], 'invalid_query'), kind + ' unknown parameter: expected HTTP 400, got 200'
            yield 'time_range_unchecked:' + kind, (['invalid_time_range'], 'invalid_time_range'), kind + ' time range: expected HTTP 400, got 200'
            yield 'negative_from_ok:' + kind, (['invalid_time_range'], 'invalid_time_range'), kind + ' time range: expected HTTP 400, got 200'
            yield 'limit_zero_ok:' + kind, (['invalid_limit'], 'invalid_limit'), kind + ' limit 0: expected HTTP 400, got 200'
            yield 'limit_clamped:' + kind, (['invalid_limit'], 'invalid_limit'), kind + ' limit ' + str(maximum + 1) + ': expected HTTP 400, got 200'
            yield 'no_tag_check:' + kind, (['invalid_cursor'], 'invalid_cursor'), kind + ' tampered cursor tag: expected HTTP 400, got 200'
            yield 'malformed_cursor_ignored:' + kind, (['invalid_cursor'], 'invalid_cursor'), kind + ' malformed cursor: expected HTTP 400, got 200'
            if kind == 'drives':  # the drives route has its own conditional case besides the shared one
                yield 'any_validator_304:' + kind, (['page-conditional', 'drive-conditional'], ('page-conditional', 'drive-conditional')), kind + ' repeat: expected HTTP 200, got 304'
            else:
                yield 'any_validator_304:' + kind, (['page-conditional'], 'page-conditional'), kind + ' repeat: expected HTTP 200, got 304'
            yield 'keyset_duplicates:' + kind, ([cls.LIMITED[kind]], cls.LIMITED[kind]), 'an item appears on two pages'
            yield 'keyset_skips:' + kind, ([cls.LIMITED[kind]], cls.LIMITED[kind]), cls.SKIPPED[kind]
            yield 'unstable_etag:' + kind, (['page-conditional'], 'page-conditional'), kind + ': the same read changed its ETag'
            yield 'query_before_access:' + kind, (['ungranted-vehicle-404'], 'ungranted-vehicle-404'), 'ungranted ' + kind + ': expected HTTP 404, got 400'
        for kind, case in cls.EMPTY_WINDOW.items():
            yield 'empty_window_items:' + kind, ([case], case), 'an empty window is not an empty page'
            yield 'empty_window_cursor:' + kind, ([case], case), 'an empty window is not an empty page'  # the other half of the rule: next_cursor is null
        case = 'malformed-identifier-404'
        json_routes = ('drives', 'drive', 'drive_positions', 'charges', 'charge', 'charge_samples')
        for kind in IDENTIFIER_KINDS:
            where = 'pack %FF' if kind == 'pack' else 'vehicle %FF on ' + kind
            yield 'undecodable_400:' + kind, ([case], case), where + ': expected HTTP 404, got 400'
            yield 'undecodable_unauthenticated_400:' + kind, ([case], case), 'without a bearer on ' + kind + ': expected HTTP 401, got 400'
            if kind == 'pack':
                wrong = 'pack abc: expected empty response body'
            else:
                wrong = 'vehicle abc on ' + kind + ': ' + {'current': 'expected empty response body', 'sync_manifest': 'expected an empty 404'}.get(kind, 'expected JSON content type')
            yield 'malformed_vehicle_wrong_form:' + kind, ([case], case), wrong
            if kind != 'pack':
                yield 'nil_vehicle_503:' + kind, ([case], case), 'vehicle ' + NIL_VEHICLE + ' on ' + kind + ': expected HTTP 404, got 503'
        assert set(json_routes) | {'current', 'sync_manifest', 'pack'} == set(IDENTIFIER_KINDS)
        for label, name in CLAIM_REFUSED:  # each refused name must be able to fail the claim case on its own
            yield 'claim_name_accepted=' + ascii(name), (['claim-success'], 'claim-success'), 'claim with a refused device_name (' + label + '): expected HTTP 422, got 200'
        for kind in ('drives', 'charges'):
            yield 'cursor_ignores_vehicle:' + kind, (['cursor-vehicle-binding'], 'cursor-vehicle-binding'), kind + ' cursor on another vehicle: expected HTTP 400, got 200'
        yield 'cursor_ignores_kind:drives', (['cursor-kind-binding'], 'cursor-kind-binding'), 'charges cursor on drives: expected HTTP 400, got 200'
        yield 'cursor_ignores_kind:charges', (['cursor-kind-binding'], 'cursor-kind-binding'), 'drives cursor on charges: expected HTTP 400, got 200'
        for kind, label in (('drive_positions', 'positions cursor of another drive'), ('charge_samples', 'samples cursor of another charge')):
            yield 'cursor_ignores_scope:' + kind, (['cursor-scope-binding'], 'cursor-scope-binding'), label + ': expected HTTP 400, got 200'
        yield 'cursor_ignores_window:drives', (['cursor-time-binding'], 'cursor-time-binding'), 'cursor window: expected HTTP 400, got 200'
        for kind in ('charges', 'drive_positions', 'charge_samples'):
            yield 'cursor_ignores_window:' + kind, (['cursor-window-binding'], 'cursor-window-binding'), kind + ' cursor window: expected HTTP 400, got 200'
        for kind in ('drive', 'drive_positions', 'charge', 'charge_samples'):
            yield 'ungranted_wrong_code:' + kind, (['ungranted-vehicle-404'], 'ungranted-vehicle-404'), 'ungranted ' + kind + ': wrong not-found code'
        for kind in ('drives', 'drive', 'drive_positions', 'charges', 'charge', 'charge_samples'):
            yield 'ungranted_differs:' + kind, (['ungranted-vehicle-404'], 'ungranted-vehicle-404'), 'ungranted ' + kind + ': an ungranted vehicle differs from an unknown vehicle'

    @classmethod
    def every_expectation(cls):
        table = {quirk: (cases, failing, cls.DETAILS.get(quirk)) for quirk, (cases, failing) in cls.EXPECTATIONS.items()}
        for quirk, (cases, failing), detail in cls.per_route():
            table[quirk] = (cases, failing, detail)
        return table

    def test_each_broken_rule_fails_its_case_without_leaking_a_secret(self):
        for quirk, (case_ids, failing, detail_text) in self.every_expectation().items():
            with self.subTest(quirk):
                hub = FakeHub({quirk})
                results = self.run_cases(hub, [*self.BASE, *case_ids])
                failing = (failing,) if isinstance(failing, str) else failing
                for case_id in failing:
                    self.assertEqual(results[case_id]['status'], 'failed', (case_id, results[case_id]))
                detail = results[failing[0]]['detail']
                # A deliberate label, not the fallback for an exception the case did not expect.
                for case_id in failing:
                    self.assertNotIn(results[case_id]['detail'], ('check raised an unexpected error', 'response could not be interpreted'))
                if detail_text is not None:
                    self.assertIn(detail_text, detail)
                self.assert_clean(hub, results)

    # -- checks that need a changed profile, a changed descriptor or a long history ------------------------------------
    def run_with_profile(self, hub, profile, case_ids, **options):
        descriptor = self.environment(hub, **options)
        patcher = mock.patch.object(conf.checks, 'NativeClient', lambda *arguments, **keywords: hub)
        patcher.start()
        self.addCleanup(patcher.stop)
        run = conf.NativeRun(profile, descriptor, client=hub)
        for case_id in case_ids:
            run.execute(case_id)
        return run.results

    def test_a_page_read_without_a_limit_is_held_to_the_default_limit_of_the_profile(self):
        root = self.scratch_profile()
        self.edit(root, 'profile.json', lambda d: next(r for r in d['routes'] if r['kind'] == 'drives')['limit'].update(default=2))
        results = self.run_with_profile(FakeHub(), conf.Profile(root, verify=False), ['discovery-success', 'drives-success'])
        self.assertEqual(results['drives-success']['status'], 'failed')
        self.assertIn('page exceeds the requested limit', results['drives-success']['detail'])

    def test_the_claim_request_is_held_to_the_byte_limit_of_the_profile(self):
        root = self.scratch_profile()
        self.edit(root, 'profile.json', lambda d: d.update(max_claim_request_bytes=10))
        hub = FakeHub()
        results = self.run_with_profile(hub, conf.Profile(root, verify=False), ['claim-success'])
        self.assertEqual(results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'failed',
                                                    'detail': 'claim request exceeds the profile byte limit'})
        self.assertFalse(hub.claimed)

    def test_a_bad_invitation_fails_the_claim_before_anything_is_sent(self):
        def invitation(hub, **changes):
            value = {**example('invitation'), 'pairingId': PAIRING_ID, 'secret': hub.secrets['invitation_secret'], 'endpoint': self.ENDPOINT,
                     'expiresAtMs': int(time.time() * 1000) + 900000, **changes}
            value['pairingUri'] = 'teslatlas-hub://pair?' + urllib.parse.urlencode(
                {'endpoint': value['endpoint'], 'pairing_id': value['pairingId'], 'secret': value['secret'], 'tls_pin': value['tlsPin']})
            return value

        def without_secret(hub):
            value = invitation(hub)
            del value['secret']
            return value

        cases = (
            ('does not match the schema', without_secret, 'invitation does not match its schema'),
            ('has expired', lambda hub: invitation(hub, expiresAtMs=1), 'invitation endpoint or expiry is invalid'),
            ('names another endpoint', lambda hub: invitation(hub, endpoint='https://127.0.0.1:9999'), 'invitation endpoint or expiry is invalid'))
        for label, build, detail in cases:
            with self.subTest(label):
                hub = FakeHub()
                temp = tempfile.TemporaryDirectory()
                self.addCleanup(temp.cleanup)
                path = Path(temp.name) / 'invitation.json'
                write_private(path, build(hub))
                exchanges = []
                original = hub.exchange
                hub.exchange = lambda *arguments, **options: (exchanges.append(arguments), original(*arguments, **options))[1]
                results = self.run_cases(hub, ['claim-success'], overrides={'invitation_path': str(path)})
                self.assertEqual(results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'failed', 'detail': detail})
                self.assertEqual(exchanges, [])
                self.assertFalse(hub.claimed)
        results = self.run_cases(FakeHub(), ['claim-success'], overrides={'invitation_path': '/nonexistent/synthetic-invitation.json'})
        self.assertEqual(results['claim-success']['detail'], 'invitation file is unreadable')

    def test_a_harness_that_reports_failure_or_appends_nothing_fails_later_current(self):
        for mode, detail in (('failed', 'the harness did not commit the update'), ('stale', 'current did not advance after the update')):
            with self.subTest(mode):
                results = self.run_cases(FakeHub(), ['discovery-success', 'later-current'], receipt_mode=mode)
                self.assertEqual(results['later-current'], {'scope': 'native', 'case_id': 'later-current', 'status': 'failed', 'detail': detail})

    def test_the_maximum_limit_case_follows_the_cursor_across_pages_of_a_long_history(self):
        def long_history(quirks=()):
            hub = FakeHub(quirks)
            template = hub.drives[0]
            for index in range(6, 601):
                drive = dict(template, id=100 + index, start_date_ms=T0 + index * 1000000, end_date_ms=T0 + index * 1000000 + 60000)
                hub.drives.append(drive)
                hub.positions[drive['id']] = []
            return hub

        passing = self.run_cases(long_history(), ['discovery-success', 'page-byte-cap'])
        self.assertEqual(passing['page-byte-cap']['status'], 'passed', passing['page-byte-cap'])
        broken = self.run_cases(long_history({'keyset_duplicates:drives'}), ['discovery-success', 'page-byte-cap'])
        self.assertEqual(broken['page-byte-cap']['status'], 'failed')
        self.assertIn('drives: an item appears on two pages', broken['page-byte-cap']['detail'])

    def test_cases_that_need_a_second_item_are_not_run_when_the_data_is_too_short(self):
        # With one drive, one position, one charge and one sample no cursor exists; a request with a missing cursor would "pass" meaninglessly.
        hub = FakeHub()
        hub.drives = [drive for drive in hub.drives if drive['id'] == 105]
        hub.positions[105] = hub.positions[105][:1]
        hub.charges = [charge for charge in hub.charges if charge['id'] == 203]
        hub.samples[203] = hub.samples[203][:1]
        needs = {
            'invalid_cursor': 'at least two drives for vehicle_id', 'cursor-time-binding': 'at least two drives for vehicle_id',
            'cursor-kind-binding': 'at least two drives for vehicle_id', 'cursor-vehicle-binding': 'at least two drives for vehicle_id',
            'cursor-scope-binding': 'at least two positions for drive_id', 'cursor-window-binding': 'a page route with at least two items',
            'positions-keyset-three-pages': 'at least three positions for drive_id', 'scenario-page-2': 'at least three drives for vehicle_id',
            'scenario-page-3': 'at least five drives for vehicle_id'}
        results = self.run_cases(hub, ['discovery-success', *needs])
        for case_id, data in needs.items():
            self.assertEqual(results[case_id], {'scope': 'native', 'case_id': case_id, 'status': 'not_run', 'missing': ['data: ' + data]}, case_id)

    def test_a_grant_case_whose_target_does_not_exist_is_not_run_and_never_passed(self):
        # Every unknown vehicle and every unknown digest answers the same 404, so a comparison against a made-up target proves nothing.
        ids = ['discovery-success', 'ungranted-vehicle-404', 'ungranted-vehicles-list', 'ungranted-pack-404']
        results = self.run_cases(FakeHub(), ids, overrides={'ungranted_vehicle_id': str(uuid.uuid4()), 'ungranted_pack_digest': token('no such pack')})
        vehicle = {'scope': 'native', 'status': 'not_run', 'missing': ['data: ungranted_vehicle_id is not readable by bearer']}
        pack = {'scope': 'native', 'status': 'not_run', 'missing': ['data: ungranted_pack_digest is not downloadable by bearer']}
        self.assertEqual(results['ungranted-vehicle-404'], dict(vehicle, case_id='ungranted-vehicle-404'))
        self.assertEqual(results['ungranted-vehicles-list'], dict(vehicle, case_id='ungranted-vehicles-list'))
        self.assertEqual(results['ungranted-pack-404'], dict(pack, case_id='ungranted-pack-404'))

    def test_every_way_a_case_can_end_has_a_fixed_outcome(self):
        outcomes = (
            (conf.NotRun('a thing'), {'status': 'not_run', 'missing': ['a thing']}),
            (conf.CheckFailure('a label'), {'status': 'failed', 'detail': 'a label'}),
            (conf.hub_http.AcceptanceError('a transport label'), {'status': 'failed', 'detail': 'a transport label'}),
            (KeyError('secret-' + token('key')), {'status': 'failed', 'detail': 'response could not be interpreted'}),
            (IndexError('secret-' + token('index')), {'status': 'failed', 'detail': 'response could not be interpreted'}),
            (conf.ContractError('document is not strict JSON'), {'status': 'failed', 'detail': 'response could not be interpreted'}),
            (RuntimeError('secret-' + token('runtime')), {'status': 'failed', 'detail': 'check raised an unexpected error'}))
        for error, expected in outcomes:
            with self.subTest(type(error).__name__):
                with mock.patch.object(conf.NativeRun, 'case_health_success', side_effect=error):
                    results = self.run_cases(FakeHub(), ['health-success'])
                self.assertEqual(results['health-success'], dict(expected, scope='native', case_id='health-success'))
                self.assertNotIn('secret-', json.dumps(results))

    def test_the_304_of_the_drives_route_must_carry_the_validator_etag(self):
        hub = FakeHub({'etag_304_differs'})
        results = self.run_cases(hub, ['discovery-success', 'drive-conditional'])
        self.assertEqual(results['drive-conditional']['status'], 'failed')
        self.assertIn('the 304 does not carry the validator ETag', results['drive-conditional']['detail'])

    def test_a_revoked_bearer_is_rejected_on_every_checked_route_and_a_repeat_is_401(self):
        hub = FakeHub()
        results = self.run_cases(hub, ['discovery-success', 'revoke-then-401', 'revoke-again-401'])
        self.assertEqual({item['status'] for item in results.values()}, {'passed'})
        self.assertTrue(hub.devices['disposable_bearer'].revoked)
        self.assertFalse(hub.devices['bearer'].revoked)

    def test_a_rotation_at_the_maximum_lifetime_is_reported_not_run_rather_than_passed(self):
        class CappedHub(FakeHub):
            def rotate(self, device, bearer):
                return self.json(200, {'device_id': device.device_id, 'access_token': bearer, 'expires_at_ms': self.now + 1, 'reason': 'max_lifetime'})

        results = self.run_cases(CappedHub(), ['discovery-success', 'rotate-success', 'rotation-lost-response-retry'])
        self.assertEqual(results['rotate-success'], {'scope': 'native', 'case_id': 'rotate-success', 'status': 'not_run',
                                                     'missing': ['rotation_bearer below its absolute maximum lifetime']})
        self.assertEqual(results['rotation-lost-response-retry']['status'], 'not_run')


    def test_a_rotation_at_the_maximum_that_issues_a_new_bearer_fails_the_hub(self):
        # At the absolute maximum a Hub issues nothing: the answer carries the bearer that was presented. A new token is the Hub's fault.
        class IssuingHub(FakeHub):
            def rotate(self, device, bearer):
                issued = token('issued at the maximum')
                self.secrets['issued at the maximum'] = issued
                return self.json(200, {'device_id': device.device_id, 'access_token': issued, 'expires_at_ms': self.now + 1, 'reason': 'max_lifetime'})

        hub = IssuingHub()
        results = self.run_cases(hub, ['discovery-success', 'rotate-success', 'rotation-lost-response-retry'])
        self.assertEqual(results['rotate-success'], {'scope': 'native', 'case_id': 'rotate-success', 'status': 'failed',
                                                     'detail': 'rotate: a response at the maximum lifetime carries a new bearer'})
        self.assertEqual(results['rotation-lost-response-retry']['status'], 'not_run')
        self.assert_clean(hub, results)

    def test_each_malformed_query_value_is_held_to_invalid_query_on_its_own(self):
        for name, value in conf.MALFORMED_VALUES:
            with self.subTest(name + '=' + value):
                results = self.run_cases(FakeHub({'malformed_accepted=' + name + '=' + value}), ['discovery-success', 'invalid_query'])
                self.assertEqual(results['invalid_query']['status'], 'failed')
                self.assertEqual(results['invalid_query']['detail'], 'drives ' + name + '=' + value + ': expected HTTP 400, got 200')
        results = self.run_cases(FakeHub(), ['discovery-success', 'invalid_query', 'invalid_limit', 'invalid_time_range'])
        self.assertEqual({item['status'] for item in results.values()}, {'passed'})

    def test_a_malformed_value_answered_with_the_code_of_a_range_check_fails_on_every_page_route(self):
        for kind in PAGE_LIMITS:
            for quirk, detail in (('malformed_wrong_code', kind + ' limit=abc: wrong error code'), ('limit_parsed_signed', kind + ' limit=-1: wrong error code')):
                with self.subTest(kind=kind, quirk=quirk):
                    results = self.run_cases(FakeHub({quirk + ':' + kind}), ['discovery-success', 'invalid_query'])
                    self.assertEqual(results['invalid_query'], {'scope': 'native', 'case_id': 'invalid_query', 'status': 'failed', 'detail': detail})

    def test_a_drive_or_charge_id_that_is_not_utf8_is_held_to_the_not_found_json(self):
        self.assertIn('%FF', conf.UNKNOWN_IDENTIFIERS)
        for quirk, case, detail in (('undecodable_400:drive', 'drive-unknown', 'drive %FF: expected HTTP 404, got 400'),
                                    ('undecodable_400:charge', 'charge-unknown', 'charge %FF: expected HTTP 404, got 400'),
                                    ('undecodable_400:drive_positions', 'drive-unknown', 'drive nested: expected HTTP 404, got 400'),
                                    ('undecodable_400:charge_samples', 'charge-unknown', 'charge nested: expected HTTP 404, got 400')):
            with self.subTest(quirk):
                results = self.run_cases(FakeHub({quirk}), ['discovery-success', case])
                self.assertEqual(results[case], {'scope': 'native', 'case_id': case, 'status': 'failed', 'detail': detail})
        results = self.run_cases(FakeHub(), ['discovery-success', 'drive-unknown', 'charge-unknown'])
        self.assertEqual({item['status'] for item in results.values()}, {'passed'})

    def test_the_nil_vehicle_is_an_unknown_vehicle_with_json_on_the_manifest_and_a_malformed_id_is_empty_there(self):
        class EmptyNil(FakeHub):
            def vehicle_route(self, device, segments, query, headers):
                if segments[2] == NIL_VEHICLE and segments[3:] == ['sync', 'manifest']:
                    return self.empty(404)
                return super().vehicle_route(device, segments, query, headers)

        results = self.run_cases(EmptyNil(), ['discovery-success', 'malformed-identifier-404'])
        self.assertEqual(results['malformed-identifier-404'], {'scope': 'native', 'case_id': 'malformed-identifier-404', 'status': 'failed',
                                                               'detail': 'vehicle ' + NIL_VEHICLE + ' on sync_manifest: wrong not-found code'})
        hub = FakeHub()
        for segment, form in (('abc', 'empty'), ('%FF', 'empty'), (NIL_VEHICLE, 'json')):  # the conforming Hub answers as the profile says
            response = hub.exchange('GET', '/v1/vehicles/' + segment + '/sync/manifest', bearer=hub.devices['bearer'].token)
            self.assertEqual((response.status, bool(response.body)), (404, form == 'json'), segment)

    EVERYTHING = set(CAPABILITIES)

    def start_advertising(self, hub, advertised, **options):
        """A run whose discovery said `advertised`: a Hub that advertises only part of the cursor-key group fails discovery-success, so the
        gating of cases by capability is exercised here with the set given directly."""
        run = self.start(hub, **options)
        run.advertised = set(advertised)
        return run

    def recording(self, hub):
        sent, original = [], hub.exchange
        hub.exchange = lambda method, path, **options: (sent.append((method, path, options.get('bearer'))), original(method, path, **options))[1]
        return sent

    def test_a_hub_with_paired_devices_but_no_cursor_key_gets_not_run_for_revoke_and_nothing_is_revoked(self):
        hub = FakeHub({'revoke_capability_only'})
        sent = self.recording(hub)
        results = self.run_cases(hub, ['discovery-success', 'discovery-profile', 'revoke-then-401', 'revoke-again-401'])
        self.assertEqual(results['discovery-profile']['status'], 'passed')
        self.assertEqual(results['revoke-then-401'], {'scope': 'native', 'case_id': 'revoke-then-401', 'status': 'not_run',
                                                      'missing': ['capability query.charges', 'capability sync.packs']})
        self.assertEqual(results['revoke-again-401']['status'], 'not_run')
        self.assertFalse(hub.devices['disposable_bearer'].revoked)
        self.assertEqual([item for item in sent if item[2] == hub.devices['disposable_bearer'].token], [])  # no request used the bearer it would revoke

    def test_a_case_that_declares_a_step_the_hub_does_not_advertise_is_not_run_before_anything_is_sent(self):
        hub = FakeHub()
        sent = self.recording(hub)
        run = self.start_advertising(hub, self.EVERYTHING - {'sync.packs'})
        run.execute('revoke-then-401')
        self.assertEqual(run.results['revoke-then-401'], {'scope': 'native', 'case_id': 'revoke-then-401', 'status': 'not_run', 'missing': ['capability sync.packs']})
        self.assertFalse(hub.devices['disposable_bearer'].revoked)
        self.assertEqual(sent, [])  # not even the read that precedes the revoke
        run.execute('revoke-again-401')
        self.assertEqual(run.results['revoke-again-401']['status'], 'not_run')

    def test_the_sync_manifest_is_checked_whether_or_not_sync_packs_is_advertised(self):
        hub = FakeHub()
        sent = self.recording(hub)
        run = self.start_advertising(hub, self.EVERYTHING - {'sync.packs'})
        run.execute('ungranted-vehicle-404')
        self.assertEqual(run.results['ungranted-vehicle-404'], {'scope': 'native', 'case_id': 'ungranted-vehicle-404', 'status': 'passed'})
        manifests = [item for item in sent if item[1].endswith('/sync/manifest')]
        self.assertEqual([item[2] for item in manifests], [hub.devices['second_bearer'].token] * 2)  # the ungranted vehicle and an unknown one
        self.assertEqual(manifests[0][1], '/v1/vehicles/' + VEHICLE_HIDDEN + '/sync/manifest')
        # and every step the revoke case declares runs when everything is advertised, the manifest and the pack included
        full = FakeHub()
        sent_full = self.recording(full)
        self.run_cases(full, ['discovery-success', 'revoke-then-401'])
        after = [item[1] for item in sent_full if item[2] == full.devices['disposable_bearer'].token][-5:]
        self.assertEqual([path.split('/')[-1] for path in after], ['vehicles', 'current', 'charges', 'manifest', '0' * 64 + '.sqlite.zst'])
        self.assertTrue(after[3].endswith('/sync/manifest'))

    def test_a_hub_that_advertises_only_some_page_routes_gets_not_run_never_a_partial_pass(self):
        every_page = ['page-conditional', 'page-byte-cap', 'ungranted-vehicle-404', 'malformed-identifier-404', 'invalid_limit', 'invalid_time_range',
                      'invalid_query', 'invalid_cursor']
        declared = {
            'query.drives': every_page + ['cursor-kind-binding', 'cursor-vehicle-binding'],
            'query.charges': every_page + ['revoke-then-401', 'cursor-kind-binding', 'cursor-vehicle-binding', 'cursor-window-binding'],
            'query.positions': every_page + ['cursor-scope-binding', 'cursor-window-binding'],
            'query.charge.samples': every_page + ['cursor-scope-binding', 'cursor-window-binding']}
        everything = sorted({case_id for case_ids in declared.values() for case_id in case_ids})
        for capability, not_run in declared.items():
            with self.subTest(capability):
                hub = FakeHub()
                run = self.start_advertising(hub, self.EVERYTHING - {capability})
                for case_id in everything:
                    run.execute(case_id)
                    if case_id in not_run:
                        self.assertEqual(run.results[case_id], {'scope': 'native', 'case_id': case_id, 'status': 'not_run', 'missing': ['capability ' + capability]}, case_id)
                    else:  # a case that does not declare the route is untouched
                        self.assertEqual(run.results[case_id]['status'], 'passed', case_id)

    def test_the_capabilities_a_case_needs_come_from_its_kind_its_kinds_and_its_steps(self):
        run = self.start_advertising(FakeHub(), {'query.vehicles', 'query.current'})
        self.assertEqual(run.unavailable({'kind': 'vehicles'}), [])
        self.assertEqual(run.unavailable({'kind': 'drives'}), ['capability query.drives'])
        self.assertEqual(run.unavailable({'kind': 'vehicles', 'kinds': ['charges', 'drives', 'charges']}), ['capability query.charges', 'capability query.drives'])
        steps = [{'kind': 'pack', 'status': 401}, {'kind': 'sync_manifest', 'status': 401}]
        self.assertEqual(run.unavailable({'kind': 'vehicles', 'steps': steps}), ['capability sync.packs'])  # the manifest needs no token
        self.assertEqual(run.unavailable({'kind': 'revoke', 'kinds': ['pack'], 'steps': steps}), ['capability auth.revoke', 'capability sync.packs'])
        run.advertised = None  # before discovery has said anything nothing is held back
        self.assertEqual(run.unavailable({'kind': 'drives', 'kinds': ['pack'], 'steps': steps}), [])

    def test_an_exchange_starts_only_with_the_minimum_slice_of_the_run_budget_left(self):
        for timeout, expected in ((conf.MIN_EXCHANGE_SECONDS * 0.99, 'not_run'), (conf.MIN_EXCHANGE_SECONDS * 1.01, 'passed')):
            with self.subTest(timeout=timeout):
                hub = FakeHub()
                exchanges, original = [], hub.exchange
                hub.exchange = lambda *arguments, **options: (exchanges.append(arguments), original(*arguments, **options))[1]
                run = self.start(hub, timeout=timeout, clock=lambda: 100.0)  # a frozen clock: the budget left is exactly the timeout
                run.execute('discovery-success')
                self.assertEqual(run.results['discovery-success']['status'], expected)
                self.assertEqual(len(exchanges), 0 if expected == 'not_run' else 1)
                if expected == 'not_run':
                    self.assertEqual(run.results['discovery-success']['missing'], ['time budget'])
        # the control that precedes a comparison obeys the same rule
        hub = FakeHub()
        run = self.start(hub, timeout=conf.MIN_EXCHANGE_SECONDS * 0.5, clock=lambda: 100.0)
        with self.assertRaises(conf.NotRun):
            run.probe('/v1/vehicles')


# ---------------------------------------------------------------------------
# The real HTTPS transport, against a TLS listener on the loopback address
# ---------------------------------------------------------------------------
def make_certificate(root, name):
    """A self-signed certificate for 127.0.0.1 and its key; returns both paths."""
    config = root / (name + '.cnf')
    config.write_text('[req]\nprompt=no\ndistinguished_name=dn\nx509_extensions=v3\n[dn]\nCN=127.0.0.1\n[v3]\nbasicConstraints=critical,CA:TRUE\n'
                      'keyUsage=critical,digitalSignature,keyCertSign\nsubjectKeyIdentifier=hash\nsubjectAltName=IP:127.0.0.1\n', encoding='utf-8')
    certificate, key = root / (name + '.pem'), root / (name + '-key.pem')
    done = subprocess.run(['openssl', 'req', '-x509', '-nodes', '-newkey', 'rsa:2048', '-keyout', str(key), '-out', str(certificate), '-days', '1',
                           '-config', str(config)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if done.returncode != 0:
        raise AssertionError('synthetic TLS certificate generation failed')
    return certificate, key


# A text only the garbage answers of the listener carry: a label that quoted the answer of the server would show it.
GARBAGE_MARKER = b'SERVER-TEXT-4c1f9a'
# Answers that are not HTTP framing: a status line that is not HTTP, a status code that is not a number, and a chunked body whose first chunk size is not hex.
GARBAGE_ANSWERS = {
    'a status line that is not HTTP': b'NOT-HTTP-' + GARBAGE_MARKER + b'\r\n\r\n',
    'a status code that is not a number': b'HTTP/1.1 2x0 ' + GARBAGE_MARKER + b'\r\nContent-Length: 0\r\n\r\n',
    'a chunk size that is not hexadecimal': b'HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\nzz-' + GARBAGE_MARKER + b'\r\n'}


class TlsListener:
    """A TLS listener on 127.0.0.1 that records the request bytes it receives and answers as `mode` says.

    Modes: `ok` (200 with `body`), `big` (a 3 MiB body), `exact` (a body of exactly 1048576 bytes), `stall` (reads the request, never answers) and
    `garbage` (reads the request, then writes the bytes of `garbage`, which are not an HTTP response, and hangs up).
    `delay` seconds pass between the request and the answer; `respond(head, body)` may choose the answer as (status line, content type, body).
    """

    def __init__(self, certificate, key):
        self.received, self.mode, self.body = [], 'ok', b'{}'
        self.garbage = GARBAGE_ANSWERS['a status line that is not HTTP']
        self.delay, self.respond = 0.0, None
        self.release, self.lock, self.active = threading.Event(), threading.Condition(), 0
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        owner = self

        class Handler(socketserver.BaseRequestHandler):
            def handle(self):
                with owner.lock:
                    owner.active += 1
                try:
                    owner.serve(context, self.request)
                finally:
                    with owner.lock:
                        owner.active -= 1
                        owner.lock.notify_all()

        class Server(socketserver.ThreadingTCPServer):
            allow_reuse_address = True
            daemon_threads = False  # server_close() joins every handler thread

        self.server = Server(('127.0.0.1', 0), Handler)
        self.endpoint = 'https://127.0.0.1:' + str(self.server.server_address[1])
        # a daemon, so that a process that stops before close() runs (an interrupt, a harness that crashed) is not held by it for ever; the handler threads
        # stay non-daemon, so that server_close() on the normal path still joins them
        self.thread = threading.Thread(target=self.server.serve_forever, kwargs={'poll_interval': 0.05}, daemon=True)
        self.thread.start()

    def serve(self, context, raw):
        try:
            connection = context.wrap_socket(raw, server_side=True)
        except (ssl.SSLError, OSError):
            return  # the client refused the certificate or hung up during the handshake
        try:
            connection.settimeout(3)
            data = b''
            while b'\r\n\r\n' not in data:
                chunk = connection.recv(65536)
                if not chunk:
                    return
                data += chunk
            head, _, rest = data.partition(b'\r\n\r\n')
            length = next((int(line.split(b':')[1]) for line in head.split(b'\r\n') if line.lower().startswith(b'content-length:')), 0)
            while len(rest) < length:
                chunk = connection.recv(65536)
                if not chunk:
                    break
                rest += chunk
            self.received.append(head + b'\r\n\r\n' + rest)
            if self.mode == 'stall':
                self.release.wait(6)
                return
            if self.mode == 'garbage':
                connection.sendall(self.garbage)
                return
            if self.delay:
                self.release.wait(self.delay)  # a Hub that answers late, whatever its own bound
            body = {'big': b'x' * (3 * 1048576), 'exact': b'x' * 1048576}.get(self.mode, self.body)
            status, content_type = b'200 OK', b'application/json'
            if self.respond is not None:
                status, content_type, body = self.respond(head, rest)
            connection.sendall(b'HTTP/1.1 ' + status + b'\r\nContent-Type: ' + content_type + b'\r\nContent-Length: ' + str(len(body)).encode() + b'\r\nConnection: close\r\n\r\n')
            connection.sendall(body)
        except (OSError, ssl.SSLError):
            return  # the client stopped reading
        finally:
            try:
                connection.close()
            except OSError:
                pass

    def settle(self, seconds=3.0):
        """Wait until every connection the listener accepted has been handled."""
        end = time.monotonic() + seconds
        with self.lock:
            while self.active and time.monotonic() < end:
                self.lock.wait(0.05)
            return not self.active

    def close(self):
        self.release.set()
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(5)


class LoopbackTransportTests(unittest.TestCase):
    """NativeClient.exchange itself: the pin, the bearer header, the byte cap, the deadlines and the fixed labels."""

    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.root = Path(temp.name)
        cls.certificate, key = make_certificate(cls.root, 'trusted')
        cls.other_certificate, _ = make_certificate(cls.root, 'other')
        cls.pin = hashlib.sha256(ssl.PEM_cert_to_DER_cert(cls.certificate.read_text())).hexdigest()
        cls.listener = TlsListener(cls.certificate, key)
        cls.addClassCleanup(cls.listener.close)
        cls.profile = conf.Profile(PROFILE)
        cls.files = 0

    def setUp(self):
        self.listener.release.set()  # let a handler left over from a stalled exchange finish
        self.listener.settle()
        self.listener.release.clear()
        self.listener.received.clear()
        self.listener.mode, self.listener.body = 'ok', b'{}'
        self.listener.delay, self.listener.respond = 0.0, None
        self.listener.garbage = GARBAGE_ANSWERS['a status line that is not HTTP']

    def client(self, certificate=None, pin=None, **options):
        options.setdefault('total_timeout', 3.0)
        return conf.NativeClient(self.listener.endpoint, str(certificate or self.certificate), pin, **options)

    def test_the_bearer_goes_out_as_exactly_one_authorization_header_and_the_right_pin_is_accepted(self):
        bearer = token('loopback bearer')
        client = self.client(pin=self.pin)
        self.assertEqual(client.exchange('GET', '/v1/vehicles', bearer=bearer).status, 200)
        self.assertEqual(client.exchange('GET', '/healthz').status, 200)
        self.listener.settle()
        first, second = (item.split(b'\r\n') for item in self.listener.received)
        self.assertEqual(first[0], b'GET /v1/vehicles HTTP/1.1')
        self.assertEqual([line for line in first if line.lower().startswith(b'authorization:')], [b'Authorization: Bearer ' + bearer.encode()])
        self.assertEqual([line for line in second if line.lower().startswith(b'authorization:')], [])  # no bearer, no header
        for request in (first, second):  # the client sends no Origin header, so the Hub's browser origin answer (403) never reaches a native run
            self.assertEqual([line for line in request if line.lower().startswith(b'origin:')], [])
        self.assertEqual(client.requests, 2)

    def test_a_certificate_the_client_does_not_trust_gives_a_fixed_label_without_a_path_host_or_exception_text(self):
        client = self.client(certificate=self.other_certificate)
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            client.exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
        self.assertEqual(str(failure.exception), 'TLS verification or exchange failed')
        self.assertIsNone(failure.exception.__cause__)
        self.assertTrue(failure.exception.__suppress_context__)
        for text in ('127.0.0.1', str(self.other_certificate), str(self.certificate), 'self-signed', 'SSL'):
            self.assertNotIn(text, str(failure.exception))
        self.listener.settle()
        self.assertEqual(self.listener.received, [])

    def test_the_host_name_is_checked_against_the_certificate_when_no_pin_is_given(self):
        # The certificate names only the address 127.0.0.1. Reaching the same listener as localhost, with no pin to fall back on, must be refused:
        # the check of the name is what stands between a descriptor without tls_pin and any certificate the trusted authority signed.
        client = conf.NativeClient('https://localhost:' + self.listener.endpoint.rsplit(':', 1)[1], str(self.certificate), total_timeout=3.0)
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            client.exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
        self.assertEqual(str(failure.exception), 'TLS verification or exchange failed')
        self.listener.settle()
        self.assertEqual(self.listener.received, [])  # no request byte, so no bearer, reached the server under the wrong name
        self.assertEqual(self.client().exchange('GET', '/healthz').status, 200)  # the same listener is accepted under the name its certificate carries

    def test_a_response_that_arrives_as_the_deadline_passes_is_not_accepted(self):
        offset = [0.0]
        original = http.client.HTTPResponse.read

        def read_then_expire(response, *arguments, **keywords):
            data = original(response, *arguments, **keywords)
            offset[0] += 1000.0  # the deadline of the exchange passes just after the last byte was read
            return data

        client = self.client(clock=lambda: time.monotonic() + offset[0], total_timeout=5.0)
        self.assertEqual(client.exchange('GET', '/healthz').status, 200)  # control: with no hook the same exchange is accepted
        with mock.patch.object(http.client.HTTPResponse, 'read', read_then_expire):
            with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
                client.exchange('GET', '/healthz')
        self.assertEqual(str(failure.exception), 'bounded HTTPS exchange failed')
        self.assertGreater(offset[0], 0)  # the hook ran: the exchange had read the response before it was refused

    def test_short_fixed_length_json_is_rejected_before_both_native_validators(self):
        from conformance import hub_http_13
        raw = b'{"status":"ready"}'
        ok = b'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n'
        fixed = ok + b'Content-Length: %d\r\n\r\n'
        self.listener.mode = 'garbage'  # send exact wire bytes and close the TLS connection
        for module in (conf, hub_http_13):
            with self.subTest(profile=module.PROFILE_ID):
                client = module.NativeClient(self.listener.endpoint, str(self.certificate), self.pin, total_timeout=3.0)
                for head, body, expected in [
                    (fixed % len(raw), raw, raw),
                    (ok + b'\r\n', raw, raw),
                    (ok + b'Transfer-Encoding: chunked\r\n\r\n', b'%x\r\n' % len(raw) + raw + b'\r\n0\r\n\r\n', raw),
                    (b'HTTP/1.1 304 Not Modified\r\nContent-Length: 25\r\n\r\n', b'', b''),
                    (b'HTTP/1.1 204 No Content\r\n\r\n', b'', b''),
                ]:
                    self.listener.garbage = head + body
                    self.assertEqual(client.exchange('GET', '/readyz').body, expected)
                self.listener.garbage = fixed % (len(raw) + 1) + raw
                with self.assertRaisesRegex(module.hub_http.AcceptanceError, '^HTTP response framing is invalid$'):
                    client.exchange('GET', '/readyz')

    def test_a_response_over_the_byte_limit_is_read_one_byte_past_the_limit_and_reported_through_validate_raw(self):
        bearer = token('loopback bearer')
        self.listener.mode = 'big'
        response = self.client().exchange('GET', '/v1/vehicles', bearer=bearer)
        self.assertEqual(len(response.body), conf.MAX_BYTES + 1)  # the read stops one byte past the limit of a 3 MiB response
        self.assertEqual(conf.validate_raw(self.profile, 'vehicles', 200, response.headers, response.body), ['response exceeds byte limit'])
        self.listener.settle()
        self.listener.mode = 'exact'
        response = self.client().exchange('GET', '/v1/vehicles', bearer=bearer)
        self.assertEqual(len(response.body), conf.MAX_BYTES)  # a body of exactly the limit is not over it
        self.assertNotIn('response exceeds byte limit', conf.validate_raw(self.profile, 'vehicles', 200, response.headers, response.body))

    def test_a_response_that_is_not_http_gives_a_fixed_framing_label_with_none_of_the_text_the_server_sent(self):
        # The branch for http.client.HTTPException and ValueError: the label is fixed and `from None`, so nothing the server wrote (the status line of a
        # BadStatusLine, say) reaches a report through the label or through the cause.
        for label, answer in GARBAGE_ANSWERS.items():
            with self.subTest(label):
                self.listener.settle()
                self.listener.received.clear()
                self.listener.mode, self.listener.garbage = 'garbage', answer
                client = self.client()
                with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
                    client.exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
                self.assertEqual(str(failure.exception), 'HTTP response framing is invalid')
                self.assertIsNone(failure.exception.__cause__)  # `from None`: no chain that carries the text of the answer
                self.assertTrue(failure.exception.__suppress_context__)
                for text in (GARBAGE_MARKER.decode(), 'NOT-HTTP', 'BadStatusLine', 'IncompleteRead', '127.0.0.1'):
                    self.assertNotIn(text, str(failure.exception))
                self.assertEqual(client.requests, 1)  # the request went out: it is the answer that is refused
                self.listener.settle()
                self.assertEqual(len(self.listener.received), 1)

    def test_a_server_that_never_answers_fails_the_exchange_within_its_timeout(self):
        self.listener.mode = 'stall'
        started = time.monotonic()
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            self.client(total_timeout=0.5).exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
        elapsed = time.monotonic() - started
        self.assertEqual(str(failure.exception), 'bounded HTTPS exchange failed')
        self.assertGreaterEqual(elapsed, 0.4)
        self.assertLess(elapsed, 3.0)

    def test_an_exchange_ends_with_the_budget_of_the_run_even_when_its_own_timeout_is_longer(self):
        self.listener.mode = 'stall'
        started = time.monotonic()
        with self.assertRaises(conf.NotRun) as skip:
            self.client(total_timeout=30.0, run_deadline=time.monotonic() + 0.5).exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
        self.assertEqual(skip.exception.missing, ['time budget'])  # the budget of the run ended it: the Hub is not at fault
        self.assertLess(time.monotonic() - started, 3.0)
        # a run deadline that has already passed ends the exchange the same way, before a byte is sent
        with self.assertRaises(conf.NotRun) as skip:
            self.client(run_deadline=time.monotonic() - 1).exchange('GET', '/v1/vehicles')
        self.assertEqual(skip.exception.missing, ['time budget'])

    def test_an_exchange_that_reaches_its_own_limit_with_budget_to_spare_is_a_failure_of_the_hub(self):
        self.listener.mode = 'stall'
        started = time.monotonic()
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            self.client(total_timeout=0.5, run_deadline=time.monotonic() + 60).exchange('GET', '/v1/vehicles', bearer=token('loopback bearer'))
        self.assertEqual(str(failure.exception), 'bounded HTTPS exchange failed')
        self.assertGreaterEqual(time.monotonic() - started, 0.4)
        self.assertLess(time.monotonic() - started, 3.0)

    def test_an_exchange_that_fails_with_budget_to_spare_is_a_failure_not_a_skip(self):
        # nothing listens on this port: the connection is refused at once, long before the budget of the run is spent
        probe = socket.socket()
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
        probe.close()
        client = conf.NativeClient('https://127.0.0.1:' + str(port), str(self.certificate), total_timeout=3.0, run_deadline=time.monotonic() + 60)
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            client.exchange('GET', '/healthz')
        self.assertEqual(str(failure.exception), 'bounded HTTPS exchange failed')
        self.assertEqual(client.requests, 0)

    def test_a_response_read_as_the_run_budget_passes_is_not_run_while_one_read_past_its_own_deadline_is_a_failure(self):
        offset = [0.0]
        original = http.client.HTTPResponse.read

        def read_then_expire(response, *arguments, **keywords):
            data = original(response, *arguments, **keywords)
            offset[0] += 1000.0
            return data

        def clock():
            return time.monotonic() + offset[0]

        # the run deadline is the nearer bound: the answer arrived whole, but after the budget of the run was spent
        client = self.client(clock=clock, total_timeout=30.0, run_deadline=clock() + 10.0)
        self.assertEqual(client.exchange('GET', '/healthz').status, 200)  # control: with no hook the same exchange is accepted
        with mock.patch.object(http.client.HTTPResponse, 'read', read_then_expire):
            with self.assertRaises(conf.NotRun) as skip:
                client.exchange('GET', '/healthz')
        self.assertEqual(skip.exception.missing, ['time budget'])
        self.assertGreater(offset[0], 0)
        # the exchange's own deadline is the nearer bound and the run still has budget: the late answer is a failure of the Hub
        offset[0] = 0.0
        far = self.client(clock=clock, total_timeout=5.0, run_deadline=clock() + 1e6)
        with mock.patch.object(http.client.HTTPResponse, 'read', read_then_expire):
            with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
                far.exchange('GET', '/healthz')
        self.assertEqual(str(failure.exception), 'bounded HTTPS exchange failed')

    def descriptor(self, **inputs):
        return {'endpoint': self.listener.endpoint, 'certificate_path': str(self.certificate), 'tls_pin': None, 'inputs': inputs}

    def test_a_run_budget_that_ends_an_exchange_in_flight_is_not_run_though_the_hub_answers_inside_its_own_bound(self):
        # The Hub answers after 0.8 s, well inside the 5 second bound of an exchange; the run budget (0.5 s) is what ends it, so the case did not run.
        self.listener.body = (PROFILE / 'examples/health.json').read_bytes()
        self.listener.delay = 0.8
        run = conf.NativeRun(self.profile, self.descriptor())
        run.execute('health-success')
        self.assertEqual(run.results['health-success'], {'scope': 'native', 'case_id': 'health-success', 'status': 'passed'})  # control: the same Hub passes with no budget
        self.listener.settle()
        run = conf.NativeRun(self.profile, self.descriptor(), timeout=0.5)
        run.execute('health-success')  # had the answer been waited for it would have passed, as in the control: not_run says the budget ended it
        self.assertEqual(run.results['health-success'], {'scope': 'native', 'case_id': 'health-success', 'status': 'not_run', 'missing': ['time budget']})
        summary = conf.summarize([run.results['health-success']], 'x', native_requested=True)
        self.assertEqual((summary['failed'], summary['not_run'], conf.exit_code(summary)), (0, 1, 3))  # incomplete, not failed

    def test_an_exchange_that_reaches_its_own_limit_inside_a_native_run_is_still_a_failure(self):
        self.listener.mode = 'stall'
        client = conf.NativeClient(self.listener.endpoint, str(self.certificate), total_timeout=0.5, run_deadline=time.monotonic() + 60)
        run = conf.NativeRun(self.profile, self.descriptor(), timeout=60, client=client)
        run.execute('health-success')
        self.assertEqual(run.results['health-success'], {'scope': 'native', 'case_id': 'health-success', 'status': 'failed', 'detail': 'bounded HTTPS exchange failed'})

    def invitation(self, pin, secret):
        type(self).files += 1
        path = self.root / ('invitation-%d.json' % self.files)
        value = {**example('invitation'), 'pairingId': PAIRING_ID, 'secret': secret, 'endpoint': self.listener.endpoint, 'tlsPin': pin,
                 'expiresAtMs': int(time.time() * 1000) + 900000}
        value['pairingUri'] = 'teslatlas-hub://pair?' + urllib.parse.urlencode({'endpoint': value['endpoint'], 'pairing_id': PAIRING_ID, 'secret': secret, 'tls_pin': pin})
        write_private(path, value)
        return str(path)

    def test_the_claim_exchange_also_ends_with_the_budget_of_the_run(self):
        # The claim case builds a client of its own, pinned to the invitation; it must carry the run deadline as well.
        self.listener.mode = 'stall'
        run = conf.NativeRun(self.profile, self.descriptor(invitation_path=self.invitation(self.pin, token('loopback invitation secret'))), timeout=1.0)
        started = time.monotonic()
        run.execute('claim-success')
        self.assertLess(time.monotonic() - started, 3.0)
        self.assertEqual(run.results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'not_run', 'missing': ['time budget']})

    def test_a_claim_is_not_sent_unless_the_certificate_is_the_one_the_invitation_pins(self):
        secret = token('loopback invitation secret')
        run = conf.NativeRun(self.profile, self.descriptor(invitation_path=self.invitation('1' * 64, secret)))
        run.execute('claim-success')
        self.assertEqual(run.results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'failed',
                                                        'detail': 'connected TLS leaf identity mismatch'})
        self.listener.settle()
        self.assertEqual(self.listener.received, [])  # the invitation secret never reached the server
        self.assertNotIn(secret, json.dumps(run.results))

    def test_a_claim_with_the_pinned_certificate_reaches_the_server_with_the_secret_and_passes(self):
        secret = token('loopback invitation secret')
        claimed = json.dumps({'device_id': VEHICLE_MAIN, 'access_token': '0' * 64, 'expires_at_ms': T0}).encode()

        def respond(head, rest):  # the Hub's rule, written out in this module: a refused name is 422 text, any other claim is 200
            if refused_device_name(json.loads(rest)['device_name']):
                return b'422 Unprocessable Entity', b'text/plain; charset=utf-8', b'Failed to deserialize the JSON body into the target type'
            return b'200 OK', b'application/json', claimed

        self.listener.respond = respond
        run = conf.NativeRun(self.profile, self.descriptor(invitation_path=self.invitation(self.pin, secret)))
        run.execute('claim-success')
        self.assertEqual(run.results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'passed'})
        self.listener.settle()
        # six refused names, in order, then the claim itself: seven requests on the pinned connection, each carrying the secret and no bearer
        self.assertEqual(len(self.listener.received), len(CLAIM_REFUSED) + 1)
        names = []
        for request in self.listener.received:
            self.assertTrue(request.startswith(b'POST /v1/pairings/' + PAIRING_ID.encode() + b'/claim HTTP/1.1\r\n'))
            self.assertIn(b'Content-Type: application/json', request)
            self.assertIn(secret.encode(), request)
            self.assertNotIn(b'Authorization', request)
            names.append(json.loads(request.partition(b'\r\n\r\n')[2])['device_name'])
        self.assertEqual(names[:-1], [name for _, name in CLAIM_REFUSED])
        self.assertFalse(refused_device_name(names[-1]))  # the claim itself carries a name that is fine

    def test_a_hub_that_refuses_no_device_name_is_failed_at_the_first_refused_name_before_the_claim_is_sent(self):
        secret = token('loopback invitation secret')  # the listener answers 200 to everything: the first refused name is not refused
        self.listener.body = json.dumps({'device_id': VEHICLE_MAIN, 'access_token': '0' * 64, 'expires_at_ms': T0}).encode()
        run = conf.NativeRun(self.profile, self.descriptor(invitation_path=self.invitation(self.pin, secret)))
        run.execute('claim-success')
        self.assertEqual(run.results['claim-success'], {'scope': 'native', 'case_id': 'claim-success', 'status': 'failed',
                                                        'detail': 'claim with a refused device_name (empty): expected HTTP 422, got 200'})
        self.listener.settle()
        self.assertEqual(len(self.listener.received), 1)  # the case stops there: the invitation is not offered again


class ExitStatusTests(NativeTests):
    """0 only when everything asked for passed, 1 on a failure, 3 when nothing failed but a requested check did not run."""

    def run_main(self, hub, *arguments, drop=()):
        descriptor = self.environment(hub, drop=drop)
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        path = Path(temp.name) / 'descriptor.json'
        write_private(path, {'schema_version': 1, 'kind': 'hub-http-v1-actual-hub', 'profile_id': PROFILE_ID, 'endpoint': descriptor['endpoint'],
                             'certificate_path': descriptor['certificate_path'], 'inputs': descriptor['inputs']})
        patcher = mock.patch.object(conf.checks, 'NativeClient', lambda *args, **options: hub)
        patcher.start()
        self.addCleanup(patcher.stop)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = conf.main(['--config', str(path), '--json', *arguments])
        return code, json.loads(output.getvalue())

    def test_a_run_that_passed_everything_exits_0(self):
        code, summary = self.run_main(FakeHub())
        self.assertEqual((code, summary['passed'], summary['failed'], summary['not_run'], summary['complete']), (0, 61, 0, 0, True))

    def test_a_run_whose_time_budget_ended_before_any_native_case_ran_exits_3(self):
        code, summary = self.run_main(FakeHub(), '--timeout-seconds', '0')
        self.assertEqual((summary['native_requested'], summary['passed'], summary['failed'], summary['not_run'], summary['complete']), (True, 11, 0, 50, False))
        self.assertEqual(summary['provenance'], 'offline-profile')
        self.assertEqual(code, 3)

    def test_the_offline_run_exits_0_and_an_offline_check_that_did_not_run_exits_3(self):
        offline = [{'scope': 'offline', 'status': 'passed'}, {'scope': 'native', 'status': 'not_run'}]
        self.assertEqual(conf.exit_code({'failed': 0, 'native_requested': False, 'results': offline}), 0)
        self.assertEqual(conf.exit_code({'failed': 0, 'native_requested': True, 'results': offline}), 3)
        self.assertEqual(conf.exit_code({'failed': 0, 'native_requested': False, 'results': [{'scope': 'offline', 'status': 'not_run'}]}), 3)
        self.assertEqual(conf.exit_code({'failed': 1, 'native_requested': False, 'results': offline}), 1)


class DescriptorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.profile = conf.Profile(PROFILE)

    def descriptor(self, **changes):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        certificate = Path(temp.name) / 'ca.pem'
        certificate.write_text('synthetic')
        value = {'schema_version': 1, 'kind': 'hub-http-v1-actual-hub', 'profile_id': PROFILE_ID, 'endpoint': 'https://127.0.0.1:8443',
                 'certificate_path': str(certificate), 'inputs': {'bearer': token('b'), 'vehicle_id': VEHICLE_MAIN, 'drive_id': 7}}
        value.update(changes)
        path = Path(temp.name) / 'descriptor.json'
        write_private(path, value)
        return path, value

    def test_descriptor_problems_are_labelled_without_echoing_values(self):
        secret = token('descriptor secret')
        bad_inputs = {
            'unknown input': {'bearer': secret, 'invented_input': 'x'}, 'short bearer': {'bearer': secret[:-1]}, 'upper-case bearer': {'bearer': secret.upper()},
            'vehicle id': {'vehicle_id': 'not-a-uuid-' + secret}, 'drive id zero': {'drive_id': 0}, 'drive id text': {'drive_id': '7'},
            'drive id bool': {'drive_id': True}, 'drive id range': {'drive_id': 2 ** 63}, 'relative path': {'invitation_path': 'relative/' + secret},
            'duplicate bearers': {'bearer': secret, 'second_bearer': secret}, 'digest': {'ungranted_pack_digest': secret[:-2]}}
        for label, inputs in bad_inputs.items():
            path, _ = self.descriptor(inputs=inputs)
            with self.subTest(label):
                with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
                    conf.load_descriptor(path, self.profile)
                self.assertNotIn(secret, str(failure.exception))
        for label, changes in {'plain http': {'endpoint': 'http://127.0.0.1:8443'}, 'remote host': {'endpoint': 'https://example.com'},
                               'wrong profile': {'profile_id': 'hub-http-v1@1.1.0'}, 'wrong kind': {'kind': 'other'},
                               'unknown key': {'unexpected': 1}, 'relative certificate': {'certificate_path': 'ca.pem'},
                               'bad pin': {'tls_pin': 'abc'}}.items():
            path, _ = self.descriptor(**changes)
            with self.subTest(label):
                with self.assertRaises(conf.hub_http.AcceptanceError):
                    conf.load_descriptor(path, self.profile)

    def test_a_descriptor_that_others_can_read_is_refused(self):
        path, _ = self.descriptor()
        path.chmod(0o640)
        with self.assertRaises(conf.hub_http.AcceptanceError) as failure:
            conf.load_descriptor(path, self.profile)
        self.assertEqual(str(failure.exception), 'private file permissions invalid')
        with self.assertRaises(conf.hub_http.AcceptanceError):
            conf.load_descriptor(path.with_name('missing.json'), self.profile)

    def test_a_run_with_an_unusable_certificate_fails_the_descriptor_and_runs_nothing(self):
        path, _ = self.descriptor()
        summary = conf.run(str(path))
        self.assertEqual(summary['failed'], 1)
        self.assertEqual(summary['not_run'], 50)
        self.assertEqual([item['case_id'] for item in summary['results'] if item['status'] == 'failed'], ['native/descriptor'])
        self.assertNotIn(token('b'), json.dumps(summary))
        self.assertTrue(summary['native_requested'])
        self.assertFalse(summary['complete'])
        self.assertEqual(summary['provenance'], 'offline-profile')  # no Hub was reached, so nothing here is evidence about one


class RunGuardTests(Scratch):
    def test_native_cases_do_not_start_when_an_offline_check_failed(self):
        """The native cases revoke and rotate bearers: a profile that failed its own checks must never reach a Hub."""
        root = self.scratch_profile()
        self.edit(root, 'examples/drive.json', lambda d: d.update(undocumented_field=1))
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        certificate = Path(temp.name) / 'ca.pem'
        certificate.write_text('synthetic')
        path = Path(temp.name) / 'descriptor.json'
        write_private(path, {'schema_version': 1, 'kind': 'hub-http-v1-actual-hub', 'profile_id': PROFILE_ID, 'endpoint': 'https://127.0.0.1:8443',
                             'certificate_path': str(certificate), 'inputs': {'bearer': token('guard'), 'vehicle_id': VEHICLE_MAIN}})
        built = []
        with mock.patch.object(conf.checks, 'NativeClient', lambda *arguments, **options: built.append(arguments)), \
                mock.patch.object(conf.NativeRun, 'run', side_effect=AssertionError('a native case started')):
            summary = conf.run(str(path), profile_dir=root)
        failed = {item['case_id']: item for item in summary['results'] if item['status'] == 'failed'}
        self.assertEqual(sorted(failed), ['native/descriptor', 'offline/examples-server-strict'])
        self.assertEqual(failed['native/descriptor']['detail'], 'profile checks failed; native checks were not started')
        self.assertEqual((built, summary['not_run'], summary['native_requested'], summary['provenance']), ([], 50, True, 'offline-profile'))
        self.assertEqual(conf.exit_code(summary), 1)


if __name__ == '__main__':
    unittest.main()
