#!/usr/bin/env python3
"""Rename tracked Teslatlas text and paths, preserving declared history."""
import argparse
import fnmatch
import os
from pathlib import Path
import re
import subprocess
import sys

FORMS = {'teslatlas': 'tesatlas', 'Teslatlas': 'Tesatlas', 'TESLATLAS': 'TESATLAS'}
PATH_KEEP = ('docs/development/archive/**', 'docs/review/**', 'runtime/forward/**', '.plan/archive/**', '.plan/work/20*/**')
OLD = re.compile('teslatlas', re.IGNORECASE | re.ASCII)
KEEP = Path(__file__).with_name('keep.txt')


def rules():
    lines = [x.strip() for x in KEEP.read_text().splitlines()]
    lines = [x for x in lines if x and not x.startswith('#')]
    return [x for x in lines if not x.startswith('literal:')], [x[8:] for x in lines if x.startswith('literal:')]


def matches(path, glob):
    return fnmatch.fnmatchcase(path, glob) or (glob.startswith('**/') and fnmatch.fnmatchcase(path, glob[3:]))


def transform(text, literals):
    counts = {'changed': 0, 'kept': 0, 'unknown': 0}
    output = []
    for line in text.splitlines(keepends=True):
        spans = []
        for literal in literals:
            start = 0
            while True:
                pos = line.find(literal, start)
                if pos < 0: break
                # A literal ending in '-', ':' or '/' is a prefix rule: what follows it is part of the kept token.
                if not literal.endswith(('-', ':', '/')) and pos + len(literal) < len(line) and (line[pos + len(literal)].isalnum() or line[pos + len(literal)] in '._-'):
                    start = pos + len(literal)
                    continue
                spans.append((pos, pos + len(literal), 'literal:' + literal))
                start = pos + len(literal)
        keep_line = 'rename:keep' in line
        def replace(m):
            if keep_line or any(a <= m.start() and m.end() <= b for a, b, _ in spans):
                counts['kept'] += 1
                return m.group()
            if m.group() not in FORMS:
                counts['unknown'] += 1
                return m.group()
            counts['changed'] += 1
            return FORMS[m.group()]
        output.append(OLD.sub(replace, line))
    return ''.join(output), counts


def run(repo, mode):
    globs, literals = rules()
    result = subprocess.run(['git', '-C', str(repo), 'ls-files', '-z'], check=True, stdout=subprocess.PIPE)
    paths = [os.fsdecode(p) for p in result.stdout.split(b'\0') if p]
    total = dict(changed=0, kept=0, unknown=0, paths=0, binary=0)
    pending = [path for path in paths if OLD.search(path)]
    for path in paths:
        full = repo / path
        rule = next ( (g for g in globs if matches(path, g)), None)
        if rule:
            if OLD.search(path): print(f'KEEP path {path} rule={rule}')
            if full.is_file() and not full.is_symlink():
                data = full.read_bytes()
                count = len(OLD.findall(data.decode('utf-8', errors='ignore')))
                if count: print(f'KEEP {path} count={count} rule={rule}')
                total['kept'] += count
            continue
        if full.is_symlink():
            print(f'SKIP symlink {path}')
        elif not full.is_file():
            print(f'SKIP missing {path}')
        else:
            data = full.read_bytes()
            try:
                if b'\0' in data: raise UnicodeError()
                original = data.decode('utf-8')
            except UnicodeError:
                total['binary'] += 1
                print(f'SKIP binary {path}')
            else:
                changed, counts = transform(original, literals)
                for key, value in counts.items(): total[key] += value
                if any(counts.values()):
                    print(f'{path}: changed={counts["changed"]} kept={counts["kept"]} unknown={counts["unknown"]}')
                    for n, line in enumerate(original.splitlines(), 1):
                        if OLD.search(line) and ('rename:keep' in line or any(s in line for s in literals)):
                            print(f'KEEP {path}:{n} rule=' + ('rename:keep' if 'rename:keep' in line else ','.join('literal:'+s for s in literals if s in line)))
                    for n, line in enumerate(original.splitlines(), 1):
                        for match in OLD.finditer(line):
                            if match.group() not in FORMS and transform(line, literals)[1]['unknown']:
                                print(f'UNKNOWN {path}:{n} form={match.group()}')
                    if mode == 'check' and (counts['changed'] or counts['unknown']):
                        for n, line in enumerate(original.splitlines(), 1):
                            _, c = transform(line, literals)
                            if c['changed'] or c['unknown']: print(f'HIT {path}:{n} {line.strip()}')
                if mode == 'apply' and changed != original:
                    full.write_bytes(changed.encode('utf-8'))
        # Rename components only, deepest file paths first; parent directories follow.
    directories = set()
    for path in pending:
        parts = Path(path).parts
        for i in range(1, len(parts)):
            directories.add('/'.join(parts[:i]))
    candidates = pending + [p for p in directories if OLD.search(Path(p).name)]
    # Folder-wide keep rules in keep.txt (ending in /**) also keep their paths.
    path_keep = PATH_KEEP + tuple(g for g in rules()[0] if g.endswith('/**'))
    for path in sorted(set(candidates), key=lambda x: (-x.count('/'), x)):
        if any(matches(path, g) or matches(path + '/x', g) for g in path_keep): continue
        name = Path(path).name
        if not OLD.search(name): continue
        new, counts = transform(name, [])
        total['unknown'] += counts['unknown']
        if counts['unknown']: print(f'UNKNOWN path {path}')
        if new != name:
            target = str(Path(path).with_name(new))
            total['paths'] += counts['changed']
            print(f'MOVE {path} -> {target}')
            if mode == 'apply':
                subprocess.run(['git', '-C', str(repo), 'mv', '--', path, target], check=True)
    print('TOTAL ' + ' '.join(f'{k}={v}' for k, v in total.items()))
    return int(mode == 'check' and bool(total['changed'] or total['unknown'] or total['paths']))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', type=Path, required=True)
    group = parser.add_mutually_exclusive_group(required=True)
    for mode in ('dry-run', 'apply', 'check'): group.add_argument('--' + mode, action='store_true')
    args = parser.parse_args()
    try: return run(args.repo.resolve(), 'dry-run' if args.dry_run else 'apply' if args.apply else 'check')
    except (OSError, subprocess.CalledProcessError) as exc:
        print(f'ERROR: {exc}', file=sys.stderr)
        return 2


if __name__ == '__main__': sys.exit(main())
