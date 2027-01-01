import copy
import os
import json
from pathlib import Path
import pty
import subprocess
import sys
import select

assert Path('/.dockerenv').exists() and Path('/opt/unleech-test-sandbox').exists()
assert os.environ['UNLEECH_TEST_SANDBOX'] == '1'
sys.path.insert(0, 'scripts')
from demo import seed

home = Path('/tmp/guest')
seed(home)
exe = sys.argv[1]
env = dict(os.environ, HOME=str(home))


def run(*args, code=0):
    p = subprocess.run([exe, *args, '--json'], env=env, capture_output=True, timeout=5)
    assert p.returncode == code and not p.stderr, p
    return json.loads(p.stdout)


def menu(keys):
    master, slave = pty.openpty()
    try:
        with subprocess.Popen([exe], stdin=slave, stdout=slave, stderr=slave, env=env) as proc:
            os.write(master, keys)
            transcript = bytearray()
            try:
                for _ in range(100):
                    if select.select([master], [], [], 0.1)[0]:
                        transcript.extend(os.read(master, 8192))
                    if proc.poll() is not None:
                        break
                assert proc.wait(timeout=1) == 0, transcript
            finally:
                proc.kill()
            while select.select([master], [], [], 0.1)[0]:
                transcript.extend(os.read(master, 8192))
            return bytes(transcript)
    finally:
        os.close(slave)
        os.close(master)


plan = run('scan')
assert plan['total_bytes'] == 205 * 1048576 and len(plan['candidates']) == 8, plan
assert plan['candidates'][0]['provider'] == 'gradle'
assert plan['candidates'][-1]['recovery'] == 'local_regeneration'
assert run('scan', '--min-age-days', '150')['total_bytes'] == 3 * 1048576
assert run('clean', '--dry-run')['eligible_bytes'] == plan['total_bytes']
run('clean', code=2)
run('scan', '--provider', 'bad', code=2)
run('scan', '--min-age-days', '0', code=2)
assert len(run('doctor')['providers']) == 8
saved = home / 'plan.json'
local = run('scan', '--local-only', '--limit', '2')
assert local['total_bytes'] == 9*1048576 and len(local['candidates']) == 2
assert local['candidates'][0]['provider'] == 'go-build'
assert sum(p['bytes'] for p in local['providers']) == local['total_bytes']
assert run('scan', '--limit', '2')['total_bytes'] == 144 * 1048576
assert run('clean', '--local-only', '--dry-run')['eligible_files'] == 2
assert run('scan', '--provider', 'cargo', '--local-only')['total_bytes'] == 0
run('scan','--limit','0',code=2)
saved.write_text(json.dumps(local))
run('clean','--plan',str(saved),'--limit','1','--dry-run',code=2)
assert run('clean','--plan',str(saved),'--dry-run')['eligible_bytes'] == 9*1048576
apply = ['clean', '--plan', str(saved), '--yes']
policy = home / 'review.json'
args = ['--policy',str(policy)]
limited = run('scan',*args)
assert limited['total_bytes']==39*1048576
assert [c['provider'] for c in limited['candidates']]==['pip','thumbnails']
assert run('scan',*args,'--local-only')['total_bytes']==1048576
assert run('scan',*args,'--provider','gradle')['total_bytes']==0
inventory = run('discover',*args,'--top','50')
assert inventory['totals']['eligible_bytes']==limited['total_bytes']
assert inventory['decisions']['excluded']['files']==6
assert inventory['largest'][0]['decision']=='excluded'
assert run('discover',*args,'--top','1')['totals']==inventory['totals']
saved.write_text(json.dumps(limited))
run(*apply,code=2)
assert run('clean','--plan',str(saved),'--dry-run',*args)['eligible_bytes']==limited['total_bytes']
saved.write_text(json.dumps(plan))
run(*apply,*args,code=2)
bad = home/'bad-policy.json'
for value in [{'providers':['unknown']},{'max_files':-1},{'unsafe':True},{'schema_version':2}]:
    bad.write_text(json.dumps({**limited['policy'],**value}))
    run('clean','--policy',str(bad),'--yes',code=2)
assert not (home/'.unleech-recovery').exists()

for field, value in [('platform','macos'), ('home','/'), ('schema_version',2),
                     ('generated_at',0), ('min_age_days',0),
                     ('candidates', plan['candidates'] * 2)]:
    saved.write_text(json.dumps({**plan, field:value}))
    run(*apply, code=2)
for path in ['../invoice.pdf', '/etc/passwd', '.cache/thumbnails/../invoice.pdf',
             '.cache/thumbnails/unknown.png', '.cache/thumbnails//bad']:
    forged = copy.deepcopy(plan)
    forged['candidates'][-1]['path'] = path
    saved.write_text(json.dumps(forged))
    run(*apply, code=2)
assert b'Cancelled' in menu(b'1\n2\ngradle\nno\nq\n')
assert run('scan')['total_bytes'] == plan['total_bytes']
assert b'Stored 1 files' in menu(b'2\ngradle\nyes\n1\nq\n')
assert run('scan')['total_bytes'] == 99 * 1048576
saved.write_text(json.dumps(plan))
assert run('clean','--plan',str(saved),'--dry-run',code=1)['eligible_bytes']==99*1048576
npm = home / '.npm'
npm.rename(home / 'backup')
npm.symlink_to(home / 'backup')
assert run('scan',code=1)['issues']
pip = home / plan['candidates'][1]['path']
pip.write_text('new')
result = run(*apply, code=1)
assert len(result['issues']) == 3 and result['stored_bytes']==37*1048576, result
assert pip.exists() and (home/'Documents/invoice.pdf').exists()
assert (home/'.cache/pip/personal-notes.txt').exists()
npm.unlink()
(home / 'backup').rename(npm)
assert run('clean','--yes')['stored_bytes']==24*1048576
assert run('clean','--yes')['stored_bytes']==0
print('Demo, PTY confirmation, agent workflow, forged plans, stale files and isolation passed')
ids = run('history')['batches']
assert len(ids) == 3
batch = ids[0]
run('purge', batch, code=2)
run('undo', batch, code=2)
run('undo', '../escape', '--yes', code=2)
assert run('undo', batch, '--dry-run')['bytes'] == 24*1048576
assert run('undo', batch, '--yes')['bytes'] == 24*1048576
assert run('scan')['total_bytes'] == 24*1048576
again = run('clean','--yes')
assert again['reclaimed_bytes'] == 0
batch = again['batch_id']
assert run('purge',batch,'--dry-run')['bytes'] == 24*1048576
assert run('purge',batch,'--yes')['bytes'] == 24*1048576
assert batch not in run('history')['batches']
run('undo',batch,'--yes',code=2)
print('Recovery history, undo and permanent purge passed')
assert b'undo  5 files' in menu(b'4\n1\nyes\nq\n')
assert run('scan')['total_bytes'] == 37*1048576
assert b'Cancelled' in menu(b'5\n1\nno\nq\n')
assert len(run('history')['batches']) == 1
assert b'purge  1 files' in menu(b'5\n1\nyes\nq\n')
assert not run('history')['batches']

# Discovery never turns arbitrary files into cleanup candidates.
assert b'Home inventory' in menu(b'6\nq\n')
inventory = run('discover','--top','50')
assert inventory['totals']['eligible_bytes'] == 37*1048576
assert any('standalone application' in f['reason'] and f['decision']=='review' for f in inventory['largest'])
assert inventory['categories']['downloads']['logical_bytes'] == 42*1048576
assert inventory['categories']['media']['eligible_bytes'] == 0
assert inventory['categories']['development']['eligible_bytes'] == 0
assert inventory['skipped_links'] == 2
assert all(f['reason'] for f in inventory['largest'])
saved.write_text(json.dumps(inventory))
run(*apply,code=2)

# A policy can narrow cleanup, never authorize purge or bypass validation.
restricted = run('scan', *args)
assert restricted['total_bytes'] == 4*1048576
saved.write_text(json.dumps(restricted))
original = json.loads(policy.read_text())
policy.write_text(json.dumps({**original, 'allow_downloads':False}))
run(*apply, *args, code=2)
assert run('scan', *args)['total_bytes'] == 1048576
policy.write_text(json.dumps(original))
moved = run(*apply, *args)
assert moved['stored_bytes'] == 4*1048576
assert run('discover')['categories']['recovery']['eligible_bytes'] == 0
assert run('undo', moved['batch_id'], '--yes')['bytes'] == moved['stored_bytes']
assert (home / 'Downloads/studio-installer.AppImage').exists()
print('Discovery, policy enforcement, budget and recovery checks passed')

assert all(c['impact']['keep_if'] for c in plan['candidates'])
assert run('scan','--provider','go-build')['candidates'][0]['impact']['may_require_download'] is False
assert run('scan','--provider','electron')['candidates'][0]['impact']['may_require_download'] is True
system = subprocess.run([exe,'discover','--system','--json'],env=env,capture_output=True,timeout=60)
report = json.loads(system.stdout)
assert system.returncode == (0 if report['complete'] else 1)
assert report['scope']=='system' and report['cleanup_supported'] is False
assert any(l['path']=='/var/log' and l['risk']=='high' for l in report['locations'])
saved.write_text(json.dumps(report))
run(*apply,code=2)
run('discover','--system','--policy',str(policy),code=2)
print('System discovery and recovery tradeoffs passed')

snapshot = run('explore')
assert not snapshot['cleanup_supported'] and not snapshot['duplicates']
assert snapshot['project_artifacts'][0]['path']=='Projects/atlas/target'
assert snapshot['possible_leftovers'][0]['risk']=='high'
assert snapshot['entries']['Projects/atlas/target']['logical_bytes']==28*1048576
copies=run('explore','--duplicates')['duplicates']
assert len(copies)==1 and copies[0]['redundant_logical_bytes']==2097152
assert set(copies[0]['paths'])=={'Desktop/brochure-copy.pdf','Documents/brochure.pdf'}
run('explore','--min-bytes','0','--duplicates',code=2)
saved.write_text(json.dumps(snapshot))
run(*apply,code=2)
out=menu(b'8\n1\nu\np\na\nd\nyes\nq\nq\n')
assert all(x in out for x in (b'Cargo.toml', b'OldStudio', b'1 duplicate groups', b'brochure-copy.pdf')), out
