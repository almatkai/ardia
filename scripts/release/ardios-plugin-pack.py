#!/usr/bin/env python3
"""Packs a first-party Ardios plugin with no programs into the one archive every computer installs.

  ardios-plugin-pack.py <plugin folder> <out folder>

Writes <out>/<id>-plugin-<version>-any.tar.gz with every entry under <id>/ and prints "<path> <sha256>".
The archive is the same byte for byte on every run (sorted entries, zero times and owners, fixed modes),
so the SHA-256 pinned in apps/browser/ardios-plugins.json matches the file uploaded to the release.
Dotfiles, node_modules, the top-level test, tests and mock folders and *.test.ts(x) files stay out.
"""
import gzip
import hashlib
import io
import json
import re
import sys
import tarfile
from pathlib import Path

NAME = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
VERSION = re.compile(r"^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}(-[a-z]{1,16}\.[0-9]{1,4})?$")
LEFT_OUT_AT_TOP = {"test", "tests", "mock"}
LEFT_OUT_ANYWHERE = {"node_modules"}
TEST_FILE = re.compile(r"\.test\.tsx?$")


def fail(message):
    sys.exit(f"ardios-plugin-pack: {message}")


def manifest_of(folder):
    try:
        manifest = json.loads((folder / "plugin.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"{folder}/plugin.json can't be read: {error}")
    if not isinstance(manifest, dict) or manifest.get("manifest") != 3:
        fail(f"{folder}/plugin.json isn't a manifest 3 plugin")
    plugin_id = manifest.get("id")
    version = manifest.get("version")
    if not isinstance(plugin_id, str) or not NAME.match(plugin_id):
        fail(f"{folder}/plugin.json needs an id like agent")
    if not isinstance(version, str) or not VERSION.match(version):
        fail(f"{folder}/plugin.json needs a version like 0.1.0")
    contributes = manifest.get("contributes")
    if isinstance(contributes, dict) and contributes.get("programs"):
        fail(f"{plugin_id} declares programs, so it needs a build for each computer, not one any archive")
    return plugin_id, version


def kept(relative):
    parts = relative.parts
    if any(part.startswith(".") for part in parts):
        return False
    if any(part in LEFT_OUT_ANYWHERE for part in parts):
        return False
    if parts[0] in LEFT_OUT_AT_TOP:
        return False
    return not TEST_FILE.search(parts[-1])


def entries(folder):
    found = []
    for path in sorted(folder.rglob("*")):
        relative = path.relative_to(folder)
        if path.is_symlink():
            fail(f"{relative} is a link; a plugin archive holds only folders and files")
        if kept(relative) and (path.is_dir() or path.is_file()):
            found.append(relative)
    return found


def member(name, size, folder):
    info = tarfile.TarInfo(name)
    info.mtime = 0
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    if folder:
        info.type = tarfile.DIRTYPE
        info.mode = 0o755
    else:
        info.size = size
        info.mode = 0o644
    return info


def pack(folder, out):
    plugin_id, version = manifest_of(folder)
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as archive:
        archive.addfile(member(f"{plugin_id}/", 0, True))
        for relative in sorted(entries(folder), key=lambda path: path.as_posix()):
            path = folder / relative
            name = f"{plugin_id}/{relative.as_posix()}"
            if path.is_dir():
                if any(kept(child.relative_to(folder)) for child in path.rglob("*") if child.is_file()):
                    archive.addfile(member(name + "/", 0, True))
                continue
            body = path.read_bytes()
            archive.addfile(member(name, len(body), False), io.BytesIO(body))
    zipped = io.BytesIO()
    with gzip.GzipFile(fileobj=zipped, mode="wb", mtime=0, filename="") as stream:
        stream.write(raw.getvalue())
    out.mkdir(parents=True, exist_ok=True)
    target = out / f"{plugin_id}-plugin-{version}-any.tar.gz"
    target.write_bytes(zipped.getvalue())
    return target, hashlib.sha256(zipped.getvalue()).hexdigest()


def main():
    if len(sys.argv) != 3 or sys.argv[1] in ("-h", "--help"):
        print(__doc__.strip())
        sys.exit(0 if len(sys.argv) == 2 and sys.argv[1] in ("-h", "--help") else 2)
    folder = Path(sys.argv[1]).resolve()
    if not folder.is_dir():
        fail(f"{folder} isn't a folder")
    out = Path(sys.argv[2]).resolve()
    if out == folder or folder in out.parents:
        fail(f"{out} must be outside the plugin folder, or the next pack would carry this archive inside it")
    target, sha = pack(folder, out)
    print(f"{target} {sha}")


if __name__ == "__main__":
    main()
