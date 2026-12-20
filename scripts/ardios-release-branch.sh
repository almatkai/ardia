#!/usr/bin/env bash
set -euo pipefail

usage="usage: scripts/ardios-release-branch.sh <current|start|finish>
  Ardios ships from one release branch at a time, release/ardios-<x.y.z>, in version order
  (.agents/skills/ardios-release-train/SKILL.md). A release branch is open until main records its
  stable x.y.z in ardios.env.
  current  prints the open release branch: start task branches from it and open their PRs against it.
  start    opens the next one from origin/main, named after the next patch version past main's
           ardios.env, once no other release branch is open.
  finish   after the stable x.y.z is published from the open branch, merges it into main with a merge
           commit (never a squash) through a pull request, which closes the branch."

case "${1:-}" in
  -h | --help) echo "$usage"; exit 0 ;;
  current | start | finish) action="$1" ;;
  *) echo "$usage" >&2; exit 64 ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd -P)"
die() { echo "error: $*" >&2; exit 1; }
train() { python3 -I "$root/scripts/ardios-release-train.py" "$@"; }
. "$root/ardios.env"
prefix="release/ardios-"

git -C "$root" fetch -q origin --prune
env_version_on() {
  git -C "$root" show "$1:ardios.env" | sed -n 's/^ARDIOS_VERSION=//p'
}
main_version="$(env_version_on origin/main)"
release_refs="$(git -C "$root" for-each-ref --format='%(refname:lstrip=3)' "refs/remotes/origin/$prefix*")"
open_branches=()
while IFS= read -r branch; do
  [ -n "$branch" ] && open_branches+=("$branch")
done < <(train open "$main_version" <<<"$release_refs")

the_open_branch() {
  [ "${#open_branches[@]}" -gt 0 ] || die "no release branch is open: run scripts/ardios-release-branch.sh start"
  [ "${#open_branches[@]}" = 1 ] || die "more than one release branch is open (${open_branches[*]}): finish the older one first"
  printf '%s\n' "${open_branches[0]}"
}

case "$action" in
  current)
    the_open_branch
    ;;
  start)
    [ "${#open_branches[@]}" = 0 ] || die "${open_branches[*]} is still open: ship and finish it before starting the next one"
    branch="$(train branch "$(train next "$main_version")")"
    if git -C "$root" ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; then
      die "$branch already exists on origin although main records $main_version"
    fi
    git -C "$root" push -q origin "origin/main:refs/heads/$branch"
    echo "$branch"
    ;;
  finish)
    branch="$(the_open_branch)"
    version="${branch#"$prefix"}"
    shipped="$(env_version_on "origin/$branch")"
    [ "$shipped" = "$version" ] \
      || die "$branch has shipped $shipped, not the stable $version yet: run scripts/ardios-release.sh main --publish on it first"
    command -v gh >/dev/null || die "finish needs the gh CLI, signed in (gh auth login)"
    pr="$(gh pr list -R "$ARDIOS_REPO" --base main --head "$branch" --state open --json number --jq '.[0].number // empty')"
    if [ -z "$pr" ]; then
      gh pr create -R "$ARDIOS_REPO" --base main --head "$branch" --title "Ardios $version" \
        --body "Ardios $version, released from \`$branch\`." > /dev/null
      pr="$(gh pr list -R "$ARDIOS_REPO" --base main --head "$branch" --state open --json number --jq '.[0].number')"
    fi
    gh pr merge "$pr" -R "$ARDIOS_REPO" --merge
    echo "merged $branch into main (#$pr); scripts/ardios-release-branch.sh start opens the next one"
    ;;
esac
