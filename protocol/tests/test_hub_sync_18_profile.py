"""Independent hub-sync-v1@1.8.0 contract tests; no Hub implementation is imported.

The profile changes how a Hub cuts and names the packs of a physical bootstrap
manifest so a head rotation reuses unchanged months. The month rule and the
pack identity are recomputed here from first principles and compared with the
vectors the cases publish.
"""
from datetime import datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / 'profiles/hub-sync-v1/1.8.0'
EPOCH = datetime(2000, 1, 1, tzinfo=timezone.utc)


def load(name):
    return json.loads((PROFILE / name).read_text(encoding='utf-8'))


def month_of(pg_us):
    moment = EPOCH + timedelta(microseconds=pg_us)
    return '%04d-%02d' % (moment.year, moment.month)


def cases_by_prefix(prefix):
    return [case for case in load('cases.json')['cases'] if case['id'].startswith(prefix)]


class HubSync18ProfileTests(unittest.TestCase):
    def test_identity_and_scope_are_exact(self):
        profile = load('profile.json')
        self.assertEqual(profile['profile_id'], 'hub-sync-v1@1.8.0')
        self.assertEqual(profile['previous_profile'], 'hub-sync-v1@1.4.0')
        self.assertEqual(profile['license'], 'Apache-2.0')
        chunk = profile['stable_chunk']
        self.assertEqual(chunk['metadata']['removed_keys'], ['snapshot_id', 'ordinal', 'base_sequence', 'head_sequence'])
        self.assertEqual(chunk['metadata']['added_keys'], {'chunk_scope': 'stable_v1'})
        self.assertEqual(chunk['metadata']['changed_values'], {'publication_scope': 'hub_sync_v1_8_physical_stable'})
        self.assertEqual(chunk['negotiation']['request_header'], 'x-teslatlas-sync-profile')
        self.assertEqual(chunk['negotiation']['request_value'], 'hub-sync-v1@1.8.0')

    def test_month_vectors_follow_the_utc_calendar(self):
        months = cases_by_prefix('stable18-month-')
        self.assertGreaterEqual(len(months), 7)
        for case in months:
            self.assertEqual(month_of(case['pg_us']), case['month'], case['description'])

    def test_pack_ids_are_head_independent_uuid_v5_names(self):
        for case in cases_by_prefix('stable18-pack-id-'):
            name = case['name']
            self.assertTrue(name.startswith('teslatlas-hub/schema-2.2/stable-chunk/'))
            self.assertEqual(str(uuid.uuid5(uuid.UUID(case['vehicle_id']), name)), case['pack_id'], case['id'])
            # No head, sequence, snapshot or digest appears in the name.
            for banned in ('snapshot', 'sequence', 'sha256', 'head'):
                self.assertNotIn(banned, name)

    def test_distinct_chunks_have_distinct_ids(self):
        ids = [case['pack_id'] for case in cases_by_prefix('stable18-pack-id-')]
        self.assertEqual(len(ids), len(set(ids)))

    def test_manifest_order_is_month_then_group_then_part(self):
        groups = ['drives', 'charging', 'positions', 'states', 'updates']
        order = next(case for case in load('cases.json')['cases'] if case['id'] == 'stable18-manifest-order')['order']
        keys = []
        for entry in order:
            month, group, part = entry.split('/')
            keys.append((month, groups.index(group), int(part)))
        self.assertEqual(keys, sorted(keys))

    def test_metadata_case_matches_the_profile(self):
        case = next(case for case in load('cases.json')['cases'] if case['id'] == 'stable18-metadata-keys')
        metadata = load('profile.json')['stable_chunk']['metadata']
        self.assertEqual(case['forbidden_keys'], metadata['removed_keys'])
        self.assertEqual(case['required_keys']['chunk_scope'], metadata['added_keys']['chunk_scope'])
        self.assertEqual(case['required_keys']['publication_scope'], metadata['changed_values']['publication_scope'])

    def test_negotiation_cases_are_exact(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        self.assertEqual(cases['stable18-negotiation-selected']['request_headers'], {'x-teslatlas-sync-profile': 'hub-sync-v1@1.8.0'})
        self.assertEqual(cases['stable18-negotiation-selected']['expect'], 'stable')
        self.assertEqual(cases['stable18-negotiation-unselected']['expect'], 'head_bound')

    def test_checksums_cover_every_file(self):
        listed = {}
        for line in (PROFILE / 'SHA256SUMS').read_text(encoding='utf-8').splitlines():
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
