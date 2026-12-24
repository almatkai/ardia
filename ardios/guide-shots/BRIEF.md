# Screenshots for the Ardios install guide

You are taking real screenshots of a first-time install of Ardios, a macOS browser, as a newcomer would see it. They replace the drawn illustrations in `ardios/install-guide.html` (four A4 pages, steps 1 to 5 plus updating). Save every file into this folder, `ardios/guide-shots/`, with the exact names below.

## Where to do it

Use a Mac account that has never run Ardios or Ardia: a fresh macOS virtual machine (for example Tart's `ghcr.io/cirruslabs/macos-tahoe-vanilla`), or a new Standard user account on a test Mac. Never do it in the owner's own account: Ardios opens the same data folder as the owner's browser (`~/Library/Application Support/Ardia GPUI`), and the Gatekeeper prompts only appear once per copy, so a used account can't show them.

Set up the account before capturing:

- Language English (United States), Appearance **Light**, default wallpaper, Dock and menu bar visible.
- No notifications on screen (turn on Do Not Disturb).
- Nothing personal in frame: no real names, Apple ID, email addresses, contacts or other apps' windows. A test account's name in the Finder sidebar or System Settings is fine; anything else gets cropped out.
- Safari as the browser, not signed in to GitHub.

## Ground rules

- Click **Done** on the "Not Opened" alert. Never click **Move to Trash**.
- Change no security setting other than the single **Open Anyway** for Ardios. Don't turn off Gatekeeper and don't run `xattr`, `spctl` or `sudo` for the main flow; the point is to show the normal path.
- Never show a typed password. Capture the password prompt empty, then type it after the screenshot.
- The Gatekeeper alerts appear only once per downloaded copy. Capture shots 06 to 09 in one pass. If you miss one, quit Ardios, eject the Ardios disk, delete `/Applications/Ardios.app` and the `.dmg` in Downloads, empty the Trash, download again from step 02, and repeat.

## How to capture

- Window shots: press ⌘⇧4, then Space, then click the window. Hold ⌥ while clicking to leave out the window shadow: these shots use **no shadow**.
- Region shots (menus, the menu bar, a part of a page): ⌘⇧4 and drag. Use ⌘⇧5 › Options › Show Floating Thumbnail off so the thumbnail isn't in the next shot.
- Keep the Retina resolution (2x PNG). Don't scale, annotate, add arrows or blur; the guide adds its own highlights.
- After each shot, rename the file from the Desktop into this folder with the name below.

## The shots, in order

| File | What to show | How to get there |
| --- | --- | --- |
| `01-about-this-mac.png` | The About This Mac window with the **Chip** line (Apple M-series) and the macOS version visible. | Apple menu › About This Mac. Window shot. |
| `02-release-page.png` | Safari on the newest Ardios release, scrolled so the release title (with its **Latest** badge) and the expanded **Assets** list are both visible, with `Ardios-<version>-macos-arm64.dmg`, `Ardios-<version>-macos-arm64.zip` and `Ardios-Install-Guide.pdf` in it. | Open `https://github.com/almatkai/ardia/releases/latest`. If Assets is folded, click it. Crop to Safari's content area, keeping the address bar. |
| `03-download-finished.png` | Safari's Downloads popover showing the finished `.dmg`. | Click the `.dmg` in Assets, wait for the download to finish, click the Downloads button in Safari's toolbar. Region shot of the popover and the toolbar button. |
| `04-disk-image-window.png` | The **Ardios** disk-image window: the meadow background with the Ardios icon on the left, the arrow, and the Applications folder on the right. | Double-click the `.dmg` in Safari's Downloads popover and wait for the window to open. Window shot. |
| `05-applications-folder.png` | Finder on **Applications** with **Ardios** selected among the other apps. | Drag Ardios onto the Applications folder in the disk-image window, wait for the copy, close that window, then open Applications in Finder and select Ardios. Window shot. |
| `06-not-opened.png` | The alert **"Ardios" Not Opened**, "Apple could not verify…", with **Done** and **Move to Trash**. | Double-click Ardios in Applications. Window shot of the alert only. Then click **Done**. |
| `07-privacy-security.png` | System Settings › **Privacy & Security**, scrolled down to **Security**, showing **"Ardios" was blocked to protect your Mac.** and the **Open Anyway** button. The sidebar with Privacy & Security selected stays in frame. | Apple menu › System Settings…, click Privacy & Security in the sidebar, scroll to the bottom. Window shot. |
| `08-open-anyway-alert.png` | The second alert, **Open "Ardios"?**, with **Open Anyway** and **Cancel**. | Click **Open Anyway** in 07. Window shot of the alert. |
| `09-password-prompt.png` | The password or Touch ID prompt that follows, with the field empty. | Click **Open Anyway** in 08. Window shot, then type the password and continue. |
| `10-first-launch.png` | Ardios's first window right after it opens. | Wait for Ardios to finish opening. Window shot. If it starts with a welcome or onboarding screen, take that one as `10-first-launch.png` and the browser window after it as `10b-first-window.png`. |
| `11-check-for-updates.png` | The **Ardios** menu open from the menu bar, showing **About Ardios** and **Check for Updates…**, the pointer on Check for Updates. | Click **Ardios** in the menu bar. Region shot of the menu bar's left end and the open menu. Press Esc afterwards. |
| `12-up-to-date.png` | What Check for Updates shows when Ardios is already the newest version. | Ardios › Check for Updates…. Shot of the alert or panel that appears. |
| `13-update-channel.png` | Ardios Settings › **General**, scrolled to **Updates**, showing automatic updates and **Update channel** (Stable / Nightly). | Ardios › Settings… (⌘,), General, scroll to Updates. Window shot. |

Optional, only when a newer Ardios has been published after the one installed:

| File | What to show | How to get there |
| --- | --- | --- |
| `14-update-ready.png` | The update offer or the **Update** button Ardios shows when a new version is downloaded. | Ardios › Check for Updates…, or wait for the automatic check. Shot of whatever appears. |
| `15-after-update.png` | About Ardios after the update, showing the new version. | Install the update, let Ardios restart, then Ardios › About Ardios. |

## When you're done

Write `ardios/guide-shots/NOTES.md` with one line per file: the macOS version and Ardios version shown, and anything that looked different from this brief (a different button label, an extra step, a missing button). A step that didn't match is the most useful thing in that file: the guide's text is rewritten from it.
