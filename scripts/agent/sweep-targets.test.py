import contextlib
import importlib.util
import io
import os
import tempfile
import time
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("sweep_targets", Path(__file__).with_name("sweep-targets.py"))
sweep = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sweep)

HOUR = 3600


def build(root, relative, age_hours, now, size=4096, layout="lock"):
    unit = root / relative
    if layout == "lock":
        (unit / "build" / "pkg").mkdir(parents=True)
        (unit / ".cargo-lock").write_text("")
        payload = unit / "build" / "pkg" / "libthing.rlib"
    else:
        (unit / "deps").mkdir(parents=True)
        (unit / ".fingerprint").mkdir()
        payload = unit / "deps" / "libthing.rlib"
    payload.write_bytes(b"x" * size)
    stamp = now - age_hours * HOUR
    for path in sorted(unit.rglob("*"), reverse=True) + [unit]:
        os.utime(path, (stamp, stamp))
    return unit


class Sweep(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.now = time.time()

    def tearDown(self):
        self.dir.cleanup()

    def test_finds_builds_in_both_cargo_layouts_and_dev_apps(self):
        target = self.root / "wt" / "target"
        new = build(target, "agent/debug", 1, self.now)
        old = build(target, "release", 1, self.now, layout="deps")
        app = target / "page-colors-app" / "Ardia.app"
        app.mkdir(parents=True)
        self.assertCountEqual(sweep.units(target), [new, old])
        self.assertEqual(sweep.apps(target), [target / "page-colors-app"])

    def test_idle_builds_go_and_fresh_or_busy_ones_stay(self):
        target = self.root / "wt" / "target"
        idle = build(target, "a/debug", 5, self.now)
        fresh = build(target, "b/debug", 1, self.now)
        busy = build(target, "c/debug", 9, self.now)
        lines = [f"123 rustc --out-dir {busy}/build/pkg/out"]
        doomed = sweep.plan([target], self.now, 3 * HOUR, 10**12, lines, set())
        self.assertEqual([b["path"] for b in doomed], [idle])
        self.assertNotIn(fresh, [b["path"] for b in doomed])

    def test_a_cargo_target_dir_marks_every_build_under_it_busy(self):
        target = self.root / "wt" / "target"
        busy = build(target, "sync/debug", 9, self.now)
        roots = sweep.busy_roots([f"9 cargo build CARGO_TARGET_DIR={target}/sync HOME=/x"], set())
        self.assertEqual(sweep.plan([target], self.now, 0, 0, [], roots), [])
        self.assertTrue(sweep.in_use(busy, [], roots))
        self.assertTrue(sweep.in_use(busy, [], sweep.busy_roots([], {str(self.root / "wt")})))
        self.assertFalse(sweep.in_use(busy, [], sweep.busy_roots([], {str(self.root / "other")})))

    def test_over_the_cap_the_least_recently_built_idle_builds_go_first(self):
        target = self.root / "wt" / "target"
        oldest = build(target, "a/debug", 2, self.now, size=1 << 20)
        middle = build(target, "b/debug", 1.5, self.now, size=1 << 20)
        newest = build(target, "c/debug", 0.1, self.now, size=1 << 20)
        cap = int(1.5 * (1 << 20))
        doomed = [b["path"] for b in sweep.plan([target], self.now, 3 * HOUR, cap, [], set())]
        self.assertEqual(doomed, [oldest, middle])
        self.assertNotIn(newest, doomed)

    def test_a_built_app_waits_out_the_idle_time_even_over_the_cap(self):
        target = self.root / "wt" / "target"
        bundle = target / "dev-app" / "Ardia Dev.app" / "Contents"
        bundle.mkdir(parents=True)
        (bundle / "ardia").write_bytes(b"x" * (1 << 20))
        stamp = self.now - 1 * HOUR
        for path in [*sorted((target / "dev-app").rglob("*"), reverse=True), target / "dev-app"]:
            os.utime(path, (stamp, stamp))
        doomed = [b["path"] for b in sweep.plan([target], self.now, 3 * HOUR, 0, [], set())]
        self.assertEqual(doomed, [])
        later = [b["path"] for b in sweep.plan([target], self.now + 3 * HOUR, 3 * HOUR, 0, [], set())]
        self.assertEqual(later, [target / "dev-app"])

    def test_a_target_left_without_builds_goes_unless_a_build_is_writing_to_it(self):
        target = self.root / "wt" / "target"
        (target / "gpui-ubo").mkdir(parents=True)
        busy_roots = {str(target)}
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(sweep.tidy(target, False, [], busy_roots), 0)
            self.assertTrue(target.exists())
            sweep.tidy(target, False, [], set())
        self.assertFalse(target.exists())

    def test_published_release_folders_go_after_a_day(self):
        tree = self.root / "wt"
        old = tree / "dist/ardios/0.1.1"
        new = tree / "dist/ardios/0.1.4"
        for folder, age in ((old, 30), (new, 2)):
            folder.mkdir(parents=True)
            stamp = self.now - age * HOUR
            os.utime(folder, (stamp, stamp))
        self.assertEqual(sweep.old_releases(tree, self.now), [old])

    def test_a_dry_run_deletes_nothing(self):
        target = self.root / "wt" / "target"
        idle = build(target, "a/debug", 5, self.now)
        with contextlib.redirect_stdout(io.StringIO()) as out:
            sweep.remove(idle, True, "idle")
        self.assertTrue(idle.exists())
        self.assertIn("would remove", out.getvalue())


if __name__ == "__main__":
    unittest.main()
