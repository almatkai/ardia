#!/usr/bin/env python3
"""Usage: scripts/agent/sweep-targets.py [--repo DIR] [--idle-hours H] [--cap-gb GB] [--only DIR] [--dry-run]
       scripts/agent/sweep-targets.py --install [--repo DIR] | --uninstall

Deletes Cargo build output nobody is using in every worktree of this Ardia clone, so builds stop filling the disk.

A build is one profile folder (target/<name>/debug, target/release, …: the folder Cargo keeps its .cargo-lock in).
A dev app built into its own target/<name> folder counts as one too.
It goes when nothing has compiled into it for --idle-hours (default 3) and no running cargo, rustc, linker or app uses it.
If what is left still passes --cap-gb (default 60), the least recently built go first until it fits, as long as
they have sat idle for 20 minutes. A target folder left with no builds is removed whole, and so is a release's
dist/ardios/<version> folder once it is a day old: its files are on GitHub.

--only DIR sweeps that worktree alone. --dry-run prints what would go and deletes nothing.
--install runs it every hour through a LaunchAgent (dev.ardia.sweep-targets) from a copy under
~/Library/Application Support/Ardia/agent, logging to ~/Library/Logs/ardia-sweep-targets.log; --uninstall stops it.
macOS keeps background jobs out of ~/Desktop, ~/Documents and ~/Downloads unless /usr/bin/python3 has Full Disk
Access, so for a clone there the sweep after every `scripts/agent/locked cargo` run is what keeps it clean.
The Chromium build cache (~/chromium-build) and the engine cache are never touched.
"""

import argparse
import os
import plistlib
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

LABEL = "dev.ardia.sweep-targets"
INSTALL_DIR = Path.home() / "Library/Application Support/Ardia/agent"
AGENT_PLIST = Path.home() / "Library/LaunchAgents" / f"{LABEL}.plist"
LOG = Path.home() / "Library/Logs/ardia-sweep-targets.log"
UNIT_DEPTH = 3
CAP_MIN_IDLE_SECONDS = 20 * 60
DIST_IDLE_SECONDS = 24 * 3600
NEVER = ("chromium-build", "ardia-engines")


def worktrees(repo):
    shown = subprocess.run(
        ["git", "-C", str(repo), "worktree", "list", "--porcelain"],
        capture_output=True,
        text=True,
    )
    if shown.returncode != 0:
        raise SystemExit(f"can't list the worktrees of {repo}: {shown.stderr.strip()}")
    listed = shown.stdout
    return [Path(line[len("worktree "):]) for line in listed.splitlines() if line.startswith("worktree ")]


def is_unit(folder):
    if (folder / ".cargo-lock").is_file():
        return True
    return (folder / "deps").is_dir() and (folder / ".fingerprint").is_dir()


def units(target):
    found = []

    def walk(folder, depth):
        if is_unit(folder):
            found.append(folder)
            return
        if depth == UNIT_DEPTH:
            return
        try:
            children = [entry for entry in os.scandir(folder) if entry.is_dir(follow_symlinks=False)]
        except OSError:
            return
        for child in children:
            walk(Path(child.path), depth + 1)

    walk(target, 0)
    return found


def apps(target):
    found = []
    try:
        children = [Path(e.path) for e in os.scandir(target) if e.is_dir(follow_symlinks=False)]
    except OSError:
        return found
    for child in children:
        try:
            bundles = [e for e in os.scandir(child) if e.name.endswith(".app") and e.is_dir(follow_symlinks=False)]
        except OSError:
            continue
        if bundles and not units(child):
            found.append(child)
    return found


def last_built(unit):
    times = []
    parts = ("deps", ".fingerprint", "build", "incremental", ".cargo-lock", ".cargo-build-lock")
    for part in (unit, *(unit / name for name in parts)):
        try:
            times.append(part.stat().st_mtime)
        except OSError:
            pass
    return max(times, default=0.0)


def size_of(path):
    total = 0
    for root, folders, files in os.walk(path):
        for name in files:
            try:
                total += os.lstat(os.path.join(root, name)).st_blocks * 512
            except OSError:
                pass
    return total


def processes():
    shown = subprocess.run(["ps", "-axwwe", "-o", "pid=,command="], capture_output=True, text=True).stdout
    return [line.strip() for line in shown.splitlines() if line.strip()]


def cargo_cwds():
    shown = subprocess.run(
        ["lsof", "-a", "-d", "cwd", "-c", "cargo", "-Fpn"],
        capture_output=True,
        text=True,
    ).stdout
    return {line[1:] for line in shown.splitlines() if line.startswith("n")}


def busy_roots(lines, cwds):
    roots = set()
    for line in lines:
        for value in re.findall(r"CARGO_TARGET_DIR=(\S+)", line):
            roots.add(value.rstrip("/"))
    for cwd in cwds:
        roots.add(str(Path(cwd) / "target"))
    return roots


def in_use(unit, lines, roots):
    path = str(unit)
    if any(path + "/" in line or line.endswith(path) or path + " " in line for line in lines):
        return True
    return any(path == root or path.startswith(root + "/") for root in roots)


def plan(targets, now, idle_seconds, cap_bytes, lines, roots):
    builds = []
    for target in targets:
        for unit in units(target):
            builds.append({"path": unit, "built": last_built(unit), "busy": in_use(unit, lines, roots), "app": False})
        for app in apps(target):
            builds.append({"path": app, "built": last_built(app), "busy": in_use(app, lines, roots), "app": True})
    doomed = [b for b in builds if not b["busy"] and now - b["built"] >= idle_seconds]
    kept = [b for b in builds if b not in doomed]
    for build in kept:
        build["size"] = size_of(build["path"])
    left = sum(build["size"] for build in kept)
    for build in sorted(kept, key=lambda b: b["built"]):
        if left <= cap_bytes:
            break
        if build["app"] or build["busy"] or now - build["built"] < CAP_MIN_IDLE_SECONDS:
            continue
        doomed.append(build)
        left -= build["size"]
    return doomed


def human(size):
    for unit in ("B", "KB", "MB", "GB"):
        if size < 1024 or unit == "GB":
            return f"{size:.1f} {unit}" if unit != "B" else f"{size} B"
        size /= 1024
    return f"{size} B"


def remove(path, dry_run, why):
    size = size_of(path)
    print(f"{'would remove' if dry_run else 'removed'} {path} ({human(size)}, {why})", flush=True)
    if not dry_run:
        shutil.rmtree(path, ignore_errors=True)
    return size


def tidy(target, dry_run, lines, roots):
    if not target.is_dir() or units(target) or in_use(target, lines, roots):
        return 0
    return remove(target, dry_run, "no builds left")


def old_releases(worktree, now):
    dist = worktree / "dist/ardios"
    if not dist.is_dir():
        return []
    return [
        Path(entry.path)
        for entry in os.scandir(dist)
        if entry.is_dir(follow_symlinks=False) and now - entry.stat().st_mtime >= DIST_IDLE_SECONDS
    ]


def sweep(args):
    repo = Path(args.repo).resolve()
    trees = [Path(args.only).resolve()] if args.only else worktrees(repo)
    trees = [tree for tree in trees if not any(part in NEVER for part in tree.parts)]
    targets = [tree / "target" for tree in trees if (tree / "target").is_dir()]
    now = time.time()
    lines = processes()
    roots = busy_roots(lines, cargo_cwds())
    freed = 0
    for build in plan(targets, now, args.idle_hours * 3600, args.cap_gb * 1024**3, lines, roots):
        hours = (now - build["built"]) / 3600
        freed += remove(build["path"], args.dry_run, f"idle {hours:.1f} h")
    for target in targets:
        freed += tidy(target, args.dry_run, lines, roots)
    for tree in trees:
        for release in old_releases(tree, now):
            freed += remove(release, args.dry_run, "published release files")
    print(f"{time.strftime('%Y-%m-%d %H:%M')} {'would free' if args.dry_run else 'freed'} {human(freed)}", flush=True)


def install(args):
    INSTALL_DIR.mkdir(parents=True, exist_ok=True)
    copy = INSTALL_DIR / "sweep-targets.py"
    shutil.copy2(__file__, copy)
    copy.chmod(0o755)
    LOG.parent.mkdir(parents=True, exist_ok=True)
    AGENT_PLIST.parent.mkdir(parents=True, exist_ok=True)
    with open(AGENT_PLIST, "wb") as out:
        plistlib.dump(
            {
                "Label": LABEL,
                "ProgramArguments": ["/usr/bin/python3", "-I", str(copy), "--repo", str(Path(args.repo).resolve())],
                "StartInterval": 3600,
                "RunAtLoad": True,
                "LowPriorityIO": True,
                "Nice": 10,
                "StandardOutPath": str(LOG),
                "StandardErrorPath": str(LOG),
            },
            out,
        )
    domain = f"gui/{os.getuid()}"
    subprocess.run(["launchctl", "bootout", f"{domain}/{LABEL}"], capture_output=True)
    subprocess.run(["launchctl", "bootstrap", domain, str(AGENT_PLIST)], check=True)
    print(f"installed {LABEL}: sweeps {Path(args.repo).resolve()} every hour, log {LOG}")
    guarded = [Path.home() / name for name in ("Desktop", "Documents", "Downloads")]
    if any(Path(args.repo).resolve().is_relative_to(folder) for folder in guarded):
        print("macOS lets it into this clone only once /usr/bin/python3 has Full Disk Access (System Settings)")


def uninstall():
    subprocess.run(["launchctl", "bootout", f"gui/{os.getuid()}/{LABEL}"], capture_output=True)
    AGENT_PLIST.unlink(missing_ok=True)
    (INSTALL_DIR / "sweep-targets.py").unlink(missing_ok=True)
    print(f"removed {LABEL}")


def main(argv=None):
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--repo", default=str(Path(__file__).resolve().parents[2]))
    parser.add_argument("--idle-hours", type=float, default=float(os.environ.get("ARDIA_SWEEP_IDLE_HOURS", 3)))
    parser.add_argument("--cap-gb", type=float, default=float(os.environ.get("ARDIA_SWEEP_CAP_GB", 60)))
    parser.add_argument("--only")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--install", action="store_true")
    parser.add_argument("--uninstall", action="store_true")
    parser.add_argument("-h", "--help", action="store_true")
    args = parser.parse_args(argv)
    if args.help:
        print(__doc__)
        return 0
    if args.uninstall:
        uninstall()
        return 0
    if args.install:
        install(args)
        return 0
    sweep(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
