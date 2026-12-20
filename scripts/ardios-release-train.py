import re
import sys

USAGE = """usage: ardios-release-train.py open <main's ARDIOS_VERSION>  (branch names on stdin, the open ones out)
       ardios-release-train.py next <ARDIOS_VERSION>              (the next release branch's version)
       ardios-release-train.py branch <version>                   (the release branch a version ships from)
  The version arithmetic behind scripts/ardios-release-branch.sh and scripts/ardios-release.sh."""

VERSION = re.compile(r"(\d+)\.(\d+)\.(\d+)(?:-nightly\.(\d+))?")
PREFIX = "release/ardios-"


def parse(text):
    match = VERSION.fullmatch(text.strip())
    if not match:
        sys.exit(f"error: {text.strip()!r} isn't x.y.z or x.y.z-nightly.n")
    major, minor, patch, nightly = match.groups()
    return (int(major), int(minor), int(patch)), nightly is not None


def is_open(branch, main_version):
    if not branch.startswith(PREFIX):
        return False
    match = VERSION.fullmatch(branch[len(PREFIX):])
    if not match or match.group(4):
        return False
    train = tuple(int(part) for part in match.groups()[:3])
    shipped, nightly = main_version
    return train > shipped or (train == shipped and nightly)


def main(argv):
    if argv[:1] in (["-h"], ["--help"]):
        print(USAGE)
        return 0
    if len(argv) != 2:
        print(USAGE, file=sys.stderr)
        return 64
    action, value = argv
    if action == "open":
        main_version = parse(value)
        branches = [line.strip() for line in sys.stdin if is_open(line.strip(), main_version)]
        branches.sort(key=lambda branch: parse(branch[len(PREFIX):])[0])
        if branches:
            print("\n".join(branches))
    elif action == "next":
        (major, minor, patch), nightly = parse(value)
        print(f"{major}.{minor}.{patch if nightly else patch + 1}")
    elif action == "branch":
        (major, minor, patch), _ = parse(value)
        print(f"{PREFIX}{major}.{minor}.{patch}")
    else:
        print(USAGE, file=sys.stderr)
        return 64
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
