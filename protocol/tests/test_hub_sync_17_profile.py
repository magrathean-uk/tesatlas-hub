"""Independent hub-sync-v1@1.7.0 contract tests; no Hub implementation is imported.

The profile adds one route, the live wait, and the discovery token that names it.
The wait's decision rule is written out here from the profile's words and run over
the published cases.
"""
import hashlib
import json
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / 'profiles/hub-sync-v1/1.7.0'
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from conformance import hub_http_13 as http  # noqa: E402


def load(name):
    return json.loads((PROFILE / name).read_text(encoding='utf-8'))


def parse_query(query):
    """The profile's query rule; None is an empty 400."""
    seen = {}
    if query:
        for part in query.split('&'):
            name, _, value = part.partition('=')
            if name not in ('after_live_sequence', 'after_head_sequence', 'timeout_s') or name in seen:
                return None
            if not re.fullmatch(r'[0-9]{1,20}', value):
                return None
            seen[name] = int(value)
    if 'after_live_sequence' not in seen:
        return None
    seen.setdefault('timeout_s', 25)
    if not 1 <= seen['timeout_s'] <= 25:
        return None
    return seen


def decide(hub, query):
    """200 body now, or None to keep waiting (the wait ends at the timeout)."""
    if hub['live_sequence'] != query['after_live_sequence']:
        return dict(hub)
    head = query.get('after_head_sequence')
    if head is not None and hub['head_sequence'] != head:
        return dict(hub)
    return None


class SelectedDiscoveryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.http = http.Profile()
        cls.base = cls.http.document('examples/discovery.json')

    def check(self, headers, suffix, *, live=False, base=None, changes=None):
        plain = self.base if base is None else base
        value = {**plain, 'capabilities': plain['capabilities'] + suffix, **(changes or {})}
        return http.check_sync_discovery(self.http, plain, value, sync_headers=headers, serves_live_overlay=live)

    def test_selected_discovery_composes_only_the_exact_suffix(self):
        bundle = ['sync.pack_bundle']
        wait = bundle + ['sync.live_wait']
        cases = [
            ([], True, []),
            (['hub-sync-v1@1.5.0'], True, []),
            (['hub-sync-v1@1.6.0'], True, bundle),
            (['hub-sync-v1@1.7.0'], False, wait),
            (['hub-sync-v1@1.7.0'], True, wait + ['sync.live']),
            (['hub-sync-v1@1.8.0'], True, []),
            (['hub-sync-v1@1.9.0'], True, []),
        ]
        for headers, live, suffix in cases:
            with self.subTest(headers=headers, live=live):
                self.assertEqual(self.check(headers, suffix, live=live), [])
                self.assertTrue(self.check(headers, suffix + ['sync.unknown_extra'], live=live))
        # The original HTTP grammar stays frozen, even for a known extension.
        extended = {**self.base, 'capabilities': self.base['capabilities'] + wait}
        self.assertTrue(http.check_discovery(extended))
        self.assertTrue(http.schema_problems(self.http.validator('discovery.schema.json'), extended))

    def test_discovery_overlay_is_conditional_and_ordered(self):
        request = ['hub-sync-v1@1.7.0']
        wait = ['sync.pack_bundle', 'sync.live_wait']
        for live, wrong in [(False, wait + ['sync.live']), (True, wait), (False, []),
                            (True, ['sync.live', *wait]), (False, wait[::-1]), (False, [*wait, wait[1]])]:
            with self.subTest(live=live, suffix=wrong):
                self.assertTrue(self.check(request, wrong, live=live))
        for changed in [{'profile': 'hub-http-v1@1.2.0'}, {'protocol_major': True},
                        {'capabilities': None}, {'capabilities': [*wait]}, {'version': 'different'}]:
            self.assertTrue(self.check(request, wait, changes=changed))

    def test_no_unrequested_suffix_or_mutated_base(self):
        bundle = ['sync.pack_bundle']
        selector = 'hub-sync-v1@1.6.0'
        for headers in [[], [selector, selector], [selector + ', ' + selector], [selector + ' '], [selector.upper()]]:
            self.assertEqual(self.check(headers, []), [])
            self.assertTrue(self.check(headers, bundle))
        unsigned = self.http.document('examples/discovery-unsigned.json')
        self.assertEqual(self.check([selector], [], base=unsigned), [])
        self.assertTrue(self.check([selector], bundle, base=unsigned))
        for invalid in [None, [], ['sync.packs'], [*self.base['capabilities'], 'sync.live'],
                        [*self.base['capabilities'], 'unexpected'], ['query.current', 'query.current']]:
            plain = {**self.base, 'capabilities': invalid}
            self.assertTrue(http.check_sync_discovery(self.http, plain, plain,
                                                     sync_headers=[], serves_live_overlay=False))


class HubSync17ProfileTests(unittest.TestCase):
    def test_identity_and_scope_are_exact(self):
        profile = load('profile.json')
        self.assertEqual(profile['profile_id'], 'hub-sync-v1@1.7.0')
        self.assertEqual(profile['previous_profile'], 'hub-sync-v1@1.6.0')
        self.assertEqual(profile['license'], 'Apache-2.0')
        wait = profile['live_wait']
        self.assertEqual(wait['method'], 'GET')
        self.assertEqual(wait['path'], '/v1/vehicles/{vehicle_id}/sync/wait')
        self.assertEqual(sorted(wait['answers']), ['200', '204', '400', '401', '404', '409', '503'])
        self.assertEqual(sorted(wait['query']), ['after_head_sequence', 'after_live_sequence', 'rule', 'timeout_s'])
        self.assertEqual(wait['bounds']['global_waiters'], 64)
        capability = profile['capability']
        self.assertEqual(capability['token'], 'sync.live_wait')
        self.assertEqual(capability['request_header'], 'x-teslatlas-sync-profile')
        self.assertEqual(capability['request_value'], 'hub-sync-v1@1.7.0')
        # The token cannot join the hub-http-v1@1.3.0 grammar, which is why it is negotiated.
        self.assertIsNone(re.fullmatch(r'[a-z0-9.]{1,64}', capability['token']))

    def test_the_decision_cases_follow_the_rule(self):
        for case in load('cases.json')['cases']:
            if 'hub' not in case or case['status'] not in (200, 204) or case.get('then'):
                continue
            query = parse_query(case['query'])
            self.assertIsNotNone(query, case['id'])
            decided = decide(case['hub'], query)
            if case['status'] == 200:
                self.assertEqual(decided, case['body'], case['id'])
            else:
                self.assertIsNone(decided, case['id'])
                self.assertEqual(case['waits_s'], query['timeout_s'], case['id'])

    def test_a_publication_while_waiting_moves_the_sequence_by_one(self):
        case = {c['id']: c for c in load('cases.json')['cases']}['wait17-published-while-waiting']
        query = parse_query(case['query'])
        self.assertIsNone(decide(case['hub'], query))
        moved = dict(case['hub'], live_sequence=case['hub']['live_sequence'] + 1)
        self.assertEqual(decide(moved, query), case['body'])

    def test_query_strictness_is_exact(self):
        case = {c['id']: c for c in load('cases.json')['cases']}['wait17-query-strictness']
        self.assertEqual(case['status'], 400)
        for query in case['queries']:
            self.assertIsNone(parse_query(query), query)
        self.assertEqual(parse_query('after_live_sequence=0')['timeout_s'], 25)
        self.assertEqual(parse_query('after_live_sequence=1&timeout_s=25&after_head_sequence=2')['after_head_sequence'], 2)

    def test_status_and_discovery_cases_are_exact(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        self.assertEqual(cases['wait17-replaced']['status'], 409)
        self.assertEqual((cases['wait17-global-bound']['status'], cases['wait17-global-bound']['retry_after']), (503, '5'))
        self.assertEqual(cases['wait17-discovery-selected']['expect_tokens'], ['sync.pack_bundle', 'sync.live_wait'])
        overlay = cases['wait17-discovery-selected-overlay']
        self.assertEqual(overlay['expect_tokens'], ['sync.pack_bundle', 'sync.live_wait', 'sync.live'])
        self.assertTrue(overlay['serves_live_overlay'])
        # sync.live is the 1.5.0 token, named only together with the wait.
        self.assertIn('sync.live', load('profile.json')['capability']['live_overlay'])
        self.assertEqual(cases['wait17-discovery-bundle-only']['expect_tokens'], ['sync.pack_bundle'])
        self.assertEqual(cases['wait17-discovery-unselected']['expect_tokens'], [])

    def test_checksums_cover_every_file(self):
        lines = (PROFILE / 'SHA256SUMS').read_text(encoding='utf-8').splitlines()
        listed = {}
        for line in lines:
            digest, name = line.split('  ', 1)
            listed[name] = digest
        files = sorted(
            path.relative_to(PROFILE).as_posix()
            for path in PROFILE.rglob('*')
            if path.is_file() and path.name != 'SHA256SUMS'
        )
        self.assertEqual(sorted(listed), files)
        for name, digest in listed.items():
            self.assertEqual(hashlib.sha256((PROFILE / name).read_bytes()).hexdigest(), digest, name)


if __name__ == '__main__':
    unittest.main()
