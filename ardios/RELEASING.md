# Releasing Ardios

Ardios ships on two lanes from the one open release branch, `release/ardios-<x.y.z>` (`scripts/ardios-release-branch.sh current`; the rules are in `.agents/skills/ardios-release-train/SKILL.md`). Both platforms update themselves from the `ardios-appcast` release on `almatkai/ardia`.

| Lane | Version | Who gets it | GitHub release |
| --- | --- | --- | --- |
| `main` (stable) | `0.1.3` | everyone; the default for a new install | `ardios-v0.1.3`, marked Latest |
| `nightly` | `0.1.4-nightly.1` | installs whose Settings › General › Updates › Update channel is **Nightly** | `ardios-v0.1.4-nightly.1`, a prerelease |

A stable install never takes a nightly build. A nightly install also takes each stable release that is newer than its build, so switching to Nightly never strands anyone on an older version.

## Cutting a release

1. On the Mac, from a clean checkout of the open release branch at origin's tip:

   ```sh
   scripts/ardios-release.sh nightly --publish   # or: main --publish
   ```

   It picks the next version, signs the Sparkle update, adds it to `appcast.xml`, and records the version in `ardios.env`.

2. On the Windows PC, check out that same release branch and `git pull`, then add Windows to the release:

   ```powershell
   scripts\ardios-release-windows.ps1 -Publish
   ```

   Without `-Lane`, it builds the version `ardios.env` records. It uploads `Ardios-<version>-windows-x64-setup.exe` to the release, and `windows-update-stable.feed` and/or `windows-update-nightly.feed` to `ardios-appcast`.

A Windows-only release runs `scripts\ardios-release-windows.ps1 -Lane nightly -Publish` (or `-Lane main`) instead. It picks the next patch version itself, or takes `-Version <x.y.z>`, and pushes the bump to `ardios.env` on the release branch. It never marks a new stable release Latest: the Mac does that when it adds its DMG. Both scripts refuse to publish from any branch but the version's release branch at origin's tip, and a new version only from the open one.

Both scripts build and stop without `--publish` / `-Publish`, so a dry run is the same command without the flag.

## Keys

| Platform | Public half | Private half |
| --- | --- | --- |
| macOS (Sparkle) | `ARDIOS_PUBLIC_ED_KEY` in `ardios.env` | the release Mac's keychain, account `ardios` |
| Windows | `ARDIOS_WINDOWS_PUBLIC_KEY` in `ardios.env` and `ardios/windows-update.pem` | `%APPDATA%\Ardios\windows-update-key.pem` on the release PC |

Losing a private key strands every install on that platform: back it up somewhere offline. Installed builds trust only the public key compiled into them.

## Checking an update on Windows

The app checks 10 seconds after launch and then on its schedule. Its update state is in `%LOCALAPPDATA%\Ardia\update-settings.json`: `ACUpdateChannel` is the chosen lane, and `ACUpdateScheduledCheckFailures` counts failed checks. A ready update shows a "Relaunch to update to x.y.z" button in the window; pressing it quits Ardios, runs the installer and reopens Ardios. Quitting any other way leaves the update waiting, and the next check offers it again; `%LOCALAPPDATA%\Programs\Ardia\Ardia.build.json` then shows the new version. Run `Ardia.exe` with `ARDIA_LOG=info` and stderr redirected to see `[updater]` lines.
