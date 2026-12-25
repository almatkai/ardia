#!/bin/sh
mode="$1"
shift
case " $* " in
  *" --version "*)
    printf '%s\n' "ardia 0.11.0"
    exit 0
    ;;
esac
case "$mode" in
  off)
    printf '%s\n' "ardia: Ardia isn't running, or Command Line isn't installed (Settings › Plugins). (hello failed: Control is off.)" >&2
    exit 2
    ;;
  broken)
    printf '%s\n' "ardia: protocol mismatch: Ardia speaks control 3, this ardia speaks 2." >&2
    exit 2
    ;;
esac
printf '%s\n' '{"profiles":[{"id":"default","name":"Personal"}],"windows":[]}'
