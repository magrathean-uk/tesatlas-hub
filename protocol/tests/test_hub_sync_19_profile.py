# SPDX-License-Identifier: Apache-2.0
"""Conformance for the explicit roots-first bootstrap selector."""
import hashlib
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1] / 'profiles/hub-sync-v1'
PROFILE = ROOT / '1.9.0'
STABLE = 'hub-sync-v1@1.9.0'
PREVIOUS = 'hub-sync-v1@1.8.0'


def read(path):
    return json.loads(path.read_text(encoding='utf-8'))


def select(case):
    if case['supported_schemas'] != ['2.1,2.2']:
        return 'refused'
    selectors = case['selectors']
    if selectors == ['hub-sync-v1@1.4.0']:
        return 'head_bound'
    count = case['chunk_count']
    if not case['eligible'] or not 1 <= count <= 1771:
        return 'refused'
    if selectors == [STABLE] or (selectors == [PREVIOUS] and count == 1):
        return 'stable'
    return 'refused'


class RootsFirst(unittest.TestCase):
    def test_keeps_the_stable_layout_and_names_a_new_selector(self):
        profile = read(PROFILE / 'profile.json')
        self.assertEqual(profile['profile_id'], STABLE)
        self.assertEqual(profile['previous_profile'], PREVIOUS)
        self.assertEqual(profile['request_headers'], {
            'x-teslatlas-sync-profile': STABLE,
            'x-teslatlas-supported-schemas': '2.1,2.2',
        })
        self.assertEqual(profile['layout'], {
            'ordinal_zero': 'roots',
            'root_rows': ['global_settings', 'cars', 'car_settings'],
            'month_root_rows': 0,
            'max_chunks_including_roots': 1771,
        })
        refusal = profile['refusal']
        self.assertEqual((refusal['status'], refusal['body_bytes']), (406, 0))
        self.assertEqual(refusal['headers'], {'Cache-Control': 'no-store'})
        self.assertEqual(refusal['absent_headers'], ['Retry-After'])
        self.assertEqual(hashlib.sha256((ROOT / '1.8.0/profile.json').read_bytes()).hexdigest(),
                         '6239bbfd60b24f836a711f4a6c1a45bf4426ec51cdc3c134b8acf3a0706efea8')

    def test_compatible_selection_at_each_boundary(self):
        cases = read(PROFILE / 'cases.json')['cases']
        self.assertEqual(len({c['id'] for c in cases}), len(cases))
        for case in cases:
            self.assertEqual(select(case), case['expect'], case['id'])
        for count in [1, 2, 1771, 1772]:
            for profile in [STABLE, PREVIOUS]:
                self.assertTrue(any(c['chunk_count'] == count and c['eligible']
                                    and c['selectors'] == [profile]
                                    and c['supported_schemas'] == ['2.1,2.2'] for c in cases))
        self.assertTrue(any(len(c['selectors']) > 1 for c in cases))
        self.assertTrue(any(len(c['supported_schemas']) > 1 for c in cases))

    def test_all_artifacts_are_pinned(self):
        sums = (PROFILE / 'SHA256SUMS').read_text(encoding='utf-8').splitlines()
        self.assertEqual(sums, [
            hashlib.sha256(p.read_bytes()).hexdigest() + '  ' + p.name
            for p in sorted(PROFILE.iterdir()) if p.name != 'SHA256SUMS'
        ])
