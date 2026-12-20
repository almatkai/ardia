---
name: ardios-release-train
description: The rule for where work lands and how Ardios ships in the almatkai/ardia fork — one release branch at a time, release/ardios-<x.y.z>, versions strictly in order, every finished task merged into it. Use before starting any task branch, opening or merging a PR, or cutting an Ardios nightly or stable release, and whenever the owner says "ship", "release", "nightly", "put it in the release", "в релиз", "закинь в релиз", or asks where finished work should go.
---

# Ardios release train

Ardios, the owner's fork of Ardia (`almatkai/ardia`, bundle `dev.ardia.browser`), ships from **one release branch at a time**. Versions go out strictly in order, and everything that's finished goes into the open release branch.

## The rules

1. **One open release branch: `release/ardios-<x.y.z>`.**
   - `x.y.z` is the next patch version after the stable version main records in `ardios.env`.
   - `scripts/ardios-release-branch.sh current` prints the open branch.
   - A branch stays open until main records its stable `x.y.z`.
   - Never open a second one, never skip a version, never reuse one.
2. **Task branches start from the open release branch.**
   ```sh
   base="$(scripts/ardios-release-branch.sh current)"
   git fetch origin && git worktree add -b <type>/<name> ../ardia-<name> "origin/$base"
   ```
3. **PRs target the open release branch, never `main`.**
   - Push the branch and open a draft PR the same day, so the owner's contribution graph stays green:
     `gh pr create -R almatkai/ardia --base "$base" --draft`.
   - Never use the T3 PR tool here: it opens the PR on upstream `ardia-browser/ardia`.
4. **Finished work goes into the release branch.** When the owner says a task is done, or asks to put it in the release:
   - mark the PR ready (`gh pr ready <n> -R almatkai/ardia`);
   - merge it with a merge commit, `gh pr merge <n> -R almatkai/ardia --merge`. **Never squash**: the commits must keep their own dates.

   Don't merge anything the owner hasn't called finished. A PR still on `main` or on another base is retargeted first, with `gh pr edit <n> -R almatkai/ardia --base "$base"`.
5. **Releases go out of the open release branch only, at origin's tip.** `scripts/ardios-release.sh … --publish` refuses any other branch, a release branch that isn't the open one, and a local branch behind or ahead of origin.
   - Nightlies: `scripts/ardios-release.sh nightly --publish` gives `x.y.z-nightly.1`, `.2`, … in order.
   - Stable: `scripts/ardios-release.sh main --publish` gives `x.y.z`.
   - Both commit the new `ardios.env` to the release branch and push it.
   - Publishing reaches every installed Ardios through Sparkle, so publish only when the owner asks for that release.
6. **After the stable release, close the train and open the next one.**
   ```sh
   scripts/ardios-release-branch.sh finish
   scripts/ardios-release-branch.sh start
   ```
   - `finish` merges the release branch into `main` through a PR, with a merge commit.
   - `start` opens `release/ardios-<x.y.z+1>` from the new `main`.
   - Then retarget every PR that is still open onto the new branch.

## Before you answer "where does this go?"

Run `scripts/ardios-release-branch.sh current`. If it says no branch is open, run `start` with the owner's OK. If it says more than one is open, stop and tell the owner which ones, oldest first. The older one ships and finishes before anything else.

## Version arithmetic

`scripts/ardios-release-train.py` holds the arithmetic both scripts use:
- `next` gives the next train's version;
- `branch` gives the branch a version ships from;
- `open` filters the branches that are open.

Change it there, not in either script.
