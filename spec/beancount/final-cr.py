#!/usr/bin/env python3
"""Probe a final bare CR without relying on an editor to preserve the bytes."""

import argparse
import subprocess
from pathlib import Path

REFERENCE = Path(__file__).with_name("run-ref.sh")
BOOK = [
    '2032-01-01 open Assets:Cash',
    '2032-01-01 open Equity:Start',
    '2032-01-02 * "Opening"',
    '  Assets:Cash 5 EUR',
    '  Equity:Start -5 EUR',
]
PRICE = '2032-02-01 price ABC 7 EUR'


def cases():
    yield 'cr-only', []
    yield 'open-only', BOOK[:1]
    yield 'posting', BOOK
    yield 'final-open', BOOK[1:] + BOOK[:1]
    endings = {
        'blank': '',
        'price': PRICE,
        'option': 'option "title" "Opening book"',
        'indented-comment': '  ; audit',
        'margin-comment': ': audit',
        'single-currency': '2032-02-01 price ABC 1 X',
        'spaced-single-currency': '2032-02-01 price ABC 1 X ',
        'include': 'include "child.beancount"',
        'open-string': 'option "title" "half a title',
    }
    for i, mark in enumerate('!&?%:*#', 1):
        endings[f'mark-{i}'] = mark
    for name, ending in endings.items():
        yield name, BOOK + [ending]
    yield 'earlier-check-errors', BOOK[:1] + BOOK[:1] + BOOK[2:] + [PRICE]
    yield 'earlier-parse-error', ['2032-01-01 note Assets:Cash 5'] + BOOK + [PRICE]
    yield 'midline-cr-comment', [': audit\r! still a comment'] + BOOK
    yield 'midline-cr-code', [BOOK[0] + '\r EUR'] + BOOK[1:]
    yield 'midline-cr-string', BOOK[:2] + ['2032-01-02 * "Open\ring"'] + BOOK[3:]
    yield 'double-cr', BOOK[:-1] + [BOOK[-1] + '\r']


def reference(tool, *args):
    return subprocess.run([REFERENCE, tool, *args], capture_output=True, check=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='where to write the probe journals')
    directory = parser.parse_args().directory
    directory.mkdir(parents=True, exist_ok=True)
    (directory / 'child.beancount').write_bytes(b'2032-02-01 price ABC 9 EUR\n')
    for tool in ('bean-check', 'bean-format'):
        print(tool, reference(tool, '--version').stdout.decode().strip())
    for tag, sep in [('lf', '\n'), ('crlf', '\r\n')]:
        for name, lines in cases():
            path = directory / f'{tag}-{name}.beancount'
            path.write_bytes((sep.join(lines) + '\r').encode())
            checked = reference('bean-check', path)
            messages = [
                row.removeprefix(str(path) + ':')
                for row in checked.stderr.decode().split('\n')
                if row.startswith(str(path) + ':')
            ]
            print(path.stem, checked.returncode, *map(repr, messages))
            if checked.returncode not in (0, 1) or (checked.returncode and not messages):
                raise SystemExit(checked.stderr.decode())
            if name in ('posting', 'cr-only'):
                formatted = reference('bean-format', path)
                formatted.check_returncode()
                print(f'  bean-format: {formatted.stdout!r}')


if __name__ == '__main__':
    main()
