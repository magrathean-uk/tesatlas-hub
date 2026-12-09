"""Independent hub-sync-v1@1.6.0 contract tests; no Hub implementation is imported.

The profile adds one route, the pack bundle: the packs of a bootstrap manifest as
one framed response. The frame is parsed here with its own reader, from the
bytes the cases publish, and every expected value is written out literally.
"""
import hashlib
import json
from pathlib import Path
import re
import struct
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / 'profiles/hub-sync-v1/1.6.0'


def load(name):
    return json.loads((PROFILE / name).read_text(encoding='utf-8'))


def parse_frames(body):
    frames = []
    while body:
        if len(body) < 44:
            raise ValueError('truncated frame header')
        index, length = struct.unpack('>IQ', body[:12])
        digest = body[12:44]
        if len(body) < 44 + length:
            raise ValueError('truncated frame body')
        frames.append((index, digest, body[44:44 + length]))
        body = body[44 + length:]
    return frames


class HubSync16ProfileTests(unittest.TestCase):
    def test_identity_and_scope_are_exact(self):
        profile = load('profile.json')
        self.assertEqual(profile['profile_id'], 'hub-sync-v1@1.6.0')
        self.assertEqual(profile['previous_profile'], 'hub-sync-v1@1.4.0')
        self.assertEqual(profile['license'], 'Apache-2.0')
        bundle = profile['bundle']
        self.assertEqual(bundle['method'], 'GET')
        self.assertEqual(bundle['path'], '/v1/vehicles/{vehicle_id}/sync/bundle')
        self.assertEqual(bundle['content_type'], 'application/vnd.teslatlas.sync-pack-bundle;version=1')
        self.assertEqual(sorted(bundle['statuses']), ['200', '400', '401', '404', '503'])
        self.assertEqual(sorted(bundle['query']), ['from_chunk', 'manifest_id', 'rule'])
        capability = profile['capability']
        self.assertEqual(capability['token'], 'sync.pack_bundle')
        self.assertEqual(capability['request_header'], 'x-teslatlas-sync-profile')
        self.assertEqual(capability['request_value'], 'hub-sync-v1@1.6.0')
        # The token cannot join the hub-http-v1@1.3.0 grammar, which is why it is negotiated.
        self.assertIsNone(re.fullmatch(r'[a-z0-9.]{1,64}', capability['token']))

    def test_frame_layout_is_the_published_one(self):
        frame = load('profile.json')['bundle']['frame']
        self.assertEqual(frame['byte_order'], 'big endian')
        self.assertEqual(frame['header_bytes'], 44)
        fields = [(f['name'], f['offset'], f['size'], f['type']) for f in frame['fields']]
        self.assertEqual(fields, [
            ('chunk_index', 0, 4, 'u32'),
            ('length', 4, 8, 'u64'),
            ('sha256', 12, 32, 'bytes'),
            ('bytes', 44, 'length', 'bytes'),
        ])

    def test_published_bytes_parse_to_the_published_packs(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        layout = cases['bundle16-frame-layout']
        packs = [bytes.fromhex(item) for item in layout['packs_hex']]
        body = bytes.fromhex(layout['body_hex'])
        self.assertEqual(len(body), layout['content_length'])
        frames = parse_frames(body)
        self.assertEqual([frame[0] for frame in frames], [0, 1, 2])
        for (index, digest, data), pack, listed in zip(frames, packs, layout['pack_sha256']):
            self.assertEqual(data, pack)
            self.assertEqual(digest, hashlib.sha256(pack).digest())
            self.assertEqual(digest.hex(), listed)
        # Each frame is exactly 44 + length bytes, and the body is their concatenation.
        self.assertEqual(
            [len(bytes.fromhex(item)) for item in layout['frames_hex']],
            [44 + len(pack) for pack in packs],
        )
        self.assertEqual(b''.join(bytes.fromhex(item) for item in layout['frames_hex']), body)

    def test_a_resume_is_the_tail_of_the_whole_body(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        whole = bytes.fromhex(cases['bundle16-frame-layout']['body_hex'])
        resumed = bytes.fromhex(cases['bundle16-resume']['body_hex'])
        self.assertEqual(cases['bundle16-resume']['from_chunk'], 2)
        self.assertTrue(whole.endswith(resumed))
        self.assertEqual([frame[0] for frame in parse_frames(resumed)], [2])
        self.assertEqual(cases['bundle16-resume']['content_length'], len(resumed))
        self.assertEqual(cases['bundle16-complete']['content_length'], 0)

    def test_a_truncated_body_is_refused_by_the_reader(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        whole = bytes.fromhex(cases['bundle16-frame-layout']['body_hex'])
        for cut in (1, 43, 44, len(whole) - 1):
            with self.assertRaises(ValueError):
                parse_frames(whole[:cut])

    def test_status_cases_are_exact(self):
        cases = {case['id']: case for case in load('cases.json')['cases']}
        self.assertEqual(cases['bundle16-complete']['status'], 200)
        self.assertEqual(cases['bundle16-beyond']['status'], 400)
        self.assertEqual(cases['bundle16-superseded-manifest']['status'], 404)
        self.assertEqual(cases['bundle16-query-strictness']['status'], 400)
        self.assertEqual(cases['bundle16-discovery-selected']['expect_token'], 'sync.pack_bundle')
        self.assertIsNone(cases['bundle16-discovery-unselected']['expect_token'])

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
