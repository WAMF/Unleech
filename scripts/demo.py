"""Disposable Linux demo. The harness imports seed() for end-to-end checks."""
import json
import os
from pathlib import Path
import time
import sys


def seed(home):
    if not Path('/.dockerenv').exists() or os.getuid() != 10001 or home.parent != Path('/tmp'):
        raise RuntimeError('Docker sandbox required')
    home.mkdir(mode=0o700)

    def put(name, mib, days):
        path = home / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as f:
            for _ in range(mib):
                f.write(b'x' * 1048576)
        stamp = time.time() - days * 86400
        os.utime(path, (stamp, stamp))
        return path

    put('.gradle/wrapper/dists/gradle-8.9-bin/b4ndu3/gradle-8.9-bin.zip', 106, 134)
    put('.npm/_cacache/content-v2/sha512/34/8b/' + 'af' * 62, 24, 58)
    put('.cache/pip/http-v2/a/b/c/d/e/abcde' + '1' * 51 + '.body', 38, 95)
    put('.cache/yarn/v6/npm-esbuild-0.21.5-abc/node_modules/esbuild/.yarn-tarball.tgz', 9, 62)
    cargo = '.cargo/registry/cache/index.crates.io-1949cf8c6b5b557f/'
    put(cargo + 'syn-2.0.70.crate', 3, 184)
    put(cargo + 'serde-1.0.210.crate', 1, 2)
    put('.cache/thumbnails/large/' + 'd' * 32 + '.png', 1, 90)
    put('.cache/go-build/ab/' + 'ab' * 32 + '-d', 8, 84)
    put('.cache/electron/' + 'b' * 64 + '/electron-v31.0.0-linux-x64.zip', 16, 110)
    put('Downloads/studio-installer.AppImage', 42, 170)
    put('Projects/atlas/target/debug/atlas', 28, 72)
    (home / 'Projects/atlas/Cargo.toml').write_text('[package]\nname = "atlas"\n')
    put('.config/org.example.OldStudio/session.db', 2, 220)
    put('Documents/brochure.pdf', 2, 30)
    put('Desktop/brochure-copy.pdf', 2, 10)
    put('Videos/holiday.mp4', 36, 400)
    put('.local/share/Trash/files/archive.zip', 8, 41)
    put('.local/share/notes/work.db', 4, 250)
    policy = dict(schema_version=1, providers=['pip', 'cargo', 'thumbnails', 'homebrew'],
                  allow_downloads=True, min_age_days=60, max_files=2, max_bytes=41943040)
    (home / 'review.json').write_text(json.dumps(policy, indent=2))
    doc = put('Documents/invoice.pdf', 1, 350)
    put('.cache/pip/personal-notes.txt', 1, 300)
    (home / cargo / 'secret-1.crate').symlink_to(doc)
    os.link(doc, home / cargo / 'shared-1.crate')


if __name__ == '__main__':
    guest = Path('/tmp/guest')
    seed(guest)
    # Only the disposable demo has this dedicated tmpfs.
    sample = Path('/var/tmp')
    if sample.is_mount():
        with (sample / 'studio-runtime.bin').open('xb') as f:
            for _ in range(12):
                f.write(b'x' * 1048576)
    os.chdir(guest)
    if sys.argv[1:] == ['shell']:
        print('Disposable demo shell. Try unleech discover --policy review.json --json or unleech. Type exit to reset.',flush=True)
        os.execv('/bin/sh', ['sh', '-i'])
    print('Disposable Linux demo · 205 MiB eligible · 6 home · 7 system · 8 explorer (p projects, a apps, d duplicates) · q discards this session',flush=True)
    os.execvp('unleech', ['unleech'])
