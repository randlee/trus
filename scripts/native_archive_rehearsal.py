#!/usr/bin/env python3
"""Build a kit-shaped archive and smoke its extracted binaries without publishing."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / 'release/publish-artifacts.toml'
TIMEOUT = 120


def package_config(target):
    output = subprocess.check_output([sys.executable, str(ROOT / '.github/scripts/release_artifacts.py'),
                                      'release-package-config', '--manifest', str(MANIFEST), '--target', target], text=True)
    return json.loads(output)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def package(config, version, output):
    target = config['target']
    root_name = f"{config['project']['archive_prefix']}_{version}_{target['target']}"
    archive = output / f"{root_name}.{target['archive']}"
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp) / root_name
        (stage / 'bin').mkdir(parents=True)
        for binary in config['binaries']:
            filename = binary['name'] + ('.exe' if 'windows' in target['target'] else '')
            shutil.copy2(ROOT / 'target' / target['target'] / 'release' / filename, stage / 'bin' / filename)
            for bundled in binary.get('bundled_paths', []):
                destination = stage / bundled['destination']
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copytree(ROOT / bundled['source'], destination, dirs_exist_ok=True)
        expected = {path.relative_to(stage).as_posix(): digest(path) for path in stage.rglob('*') if path.is_file()}
        subprocess.run([sys.executable, str(ROOT / '.github/scripts/archive_verification.py'), '--manifest', str(MANIFEST),
                        '--stage-dir', str(stage), '--target', target['target']], check=True, timeout=TIMEOUT)
        if target['archive'] == 'tar.gz':
            with tarfile.open(archive, 'w:gz') as result:
                result.add(stage, arcname=root_name)
        elif target['archive'] == 'zip':
            with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED) as result:
                for path in sorted(stage.rglob('*')):
                    if path.is_file():
                        result.write(path, path.relative_to(stage.parent))
        else:
            raise ValueError(f"unsupported archive: {target['archive']}")
    return archive, root_name, expected


def unpack(archive, root_name, expected, destination):
    if archive.name.endswith('.tar.gz'):
        with tarfile.open(archive, 'r:gz') as source:
            members = source.getmembers()
            names = [member.name for member in members]
            source.extractall(destination, filter='data')
    else:
        with zipfile.ZipFile(archive) as source:
            names = source.namelist()
            source.extractall(destination)
    extracted = destination / root_name
    actual = {path.relative_to(destination).as_posix(): digest(path) for path in destination.rglob('*') if path.is_file()}
    if actual != {f'{root_name}/{path}': value for path, value in expected.items()}:
        raise ValueError('extracted archive members or bytes differ from the stage')
    return extracted, sorted(names)


def smoke(stage, target, version, root):
    suffix = '.exe' if 'windows' in target else ''
    cli, daemon = (stage / 'bin' / (name + suffix) for name in ('trus', 'trus-daemon'))
    cwd, state, scratch = (root / name for name in ('cwd', 'state', 'scratch'))
    for path in (cwd, state, scratch):
        path.mkdir()
    env = {key: os.environ[key] for key in ('SYSTEMROOT', 'WINDIR') if key in os.environ}
    env.update(HOME=str(state), USERPROFILE=str(state), LOCALAPPDATA=str(state), XDG_RUNTIME_DIR=str(state),
               TMPDIR=str(scratch), TEMP=str(scratch), TMP=str(scratch))
    for name, executable in (('trus', cli), ('trus-daemon', daemon)):
        result = subprocess.run([str(executable), '--version'], cwd=cwd, env=env, capture_output=True, timeout=TIMEOUT, check=True)
        if result.stdout != f'{name} {version}\n'.encode() or result.stderr:
            raise ValueError(f'{name}: unexpected version output: {result.stdout!r} {result.stderr!r}')
        print(f'{name}: {result.stdout.decode().strip()}')
    with tempfile.TemporaryFile() as errors:
        process = subprocess.Popen([str(daemon), '--endpoint', 'tcp:127.0.0.1:0'], cwd=cwd, env=env,
                                   stdout=subprocess.PIPE, stderr=errors, text=True)
        try:
            ready = queue.Queue()
            reader = threading.Thread(target=lambda: ready.put(process.stdout.readline()), daemon=True)
            reader.start()
            line = ready.get(timeout=TIMEOUT).strip()
            prefix = 'listening on http://'
            if not line.startswith(prefix):
                raise ValueError(f'daemon readiness missing: {line!r}')
            address = line.removeprefix(prefix)
            payload = ROOT / 'crates/daemon/release-ui'
            index = (payload / 'index.html').read_bytes()
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
            def get(path):
                with opener.open(f'http://{address}{path}', timeout=TIMEOUT) as response:
                    return response.read()
            if get('/') != index:
                raise ValueError('served HTML differs from Git payload')
            assets = sorted(path for path in (payload / 'assets').iterdir() if path.suffix in {'.js', '.css'})
            if {path.suffix for path in assets} != {'.js', '.css'}:
                raise ValueError('Git payload must include JS and CSS assets')
            for asset in assets:
                path = f'/assets/{asset.name}'
                if path.encode() not in index or get(path) != asset.read_bytes():
                    raise ValueError(f'served asset differs: {path}')
            result = subprocess.run([str(cli), '--json', '--endpoint', f'tcp:{address}', 'add', 'Pin', '--definition',
                                     str(ROOT / 'fixtures/phase-a/pairs/pin.json')], cwd=cwd, env=env,
                                    capture_output=True, timeout=TIMEOUT, check=True)
            envelope = json.loads(result.stdout)
            if result.stderr or envelope.get('ok') is not True or envelope['data']['key'] != {'name': 'Pin', 'version': '0.1'}:
                raise ValueError(f'CLI contract submission failed: {result.stdout!r} {result.stderr!r}')
            listing = json.loads(get('/trus/types'))
            if listing.get('ok') is not True or not any(row['pin'] == envelope['data'] for row in listing['data']):
                raise ValueError('CLI-submitted pin missing from contract API')
            print(f'CLI {result.stdout.decode().strip()}')
            print(f'READY {line}; HTML + {len(assets)} assets match; CLI Pin 0.1 present')
        finally:
            if process.poll() is None:
                process.terminate()
            try:
                process.wait(timeout=TIMEOUT)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=TIMEOUT)
            reader.join(timeout=TIMEOUT)
            if reader.is_alive():
                raise RuntimeError('readiness reader did not finish')
            if process.stdout:
                process.stdout.close()
    if list(cwd.iterdir()):
        raise ValueError('daemon or CLI wrote into the empty working directory')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--target', required=True)
    parser.add_argument('--version', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    archive, root_name, expected = package(package_config(args.target), args.version, output)
    with tempfile.TemporaryDirectory() as tmp:
        extracted, members = unpack(archive, root_name, expected, Path(tmp))
        (output / f'{archive.name}.members.txt').write_text('\n'.join(members) + '\n', encoding='utf-8')
        (output / f'{archive.name}.sha256').write_text(f'{digest(archive)}  {archive.name}\n', encoding='utf-8')
        print(f'ARCHIVE {archive.name} sha256={digest(archive)}')
        smoke(extracted, args.target, args.version, Path(tmp))


if __name__ == '__main__':
    main()
