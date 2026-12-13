# Boosts

Customize websites with CSS, JavaScript, fonts, colors and hidden elements. Boosts stay local and apply across profiles.

## Install

From the repo root:

```sh
mkdir -p ~/.config/ardia/plugins
ln -s "$PWD/extras/plugins/boosts" ~/.config/ardia/plugins/boosts
```

Enable Boosts in Settings › Plugins › Plugin Access after reviewing its access. Open Boost in the right dock rail. “Boost This Site” (⇧⌥⌘B) points you there.

## Editor

Choose This Site to edit the active website. Use Save to apply changes.

- **CSS:** write styles for the site.
- **JS:** write JavaScript. Turn it on only for code you trust.
- **Look:** set the font, colors and inversion.
- **Zaps:** hide page elements and remove saved selectors.
- **All Boosts:** search saved sites, turn boosts on or off, edit them or delete them. Recent edits appear first. Large lists show the first 200 matches.

Editor returns to the open draft. Edit in All Boosts opens that site's boost, even if another site is active. Changing the active tab follows the new site.

JavaScript is off by default and off after every import, including replacements. Its text is kept. JavaScript runs in an isolated world unless you turn on “Run in page”. JavaScript changes take effect on the next navigation.

## Zap

Choose “Zap an Element…” in Zaps or run the “Zap Element” command. Click the element to hide. Press Esc to cancel. The selector is saved immediately. A boost that is off stays off. If an isolated picker is unavailable, a notification explains page-world compatibility mode.

## Export and import

Open All Boosts and choose Export…. It writes `~/Downloads/ardia-boosts-YYYY-MM-DD.json`. Existing names get `-2`, `-3`, and so on. A notification shows the full path. Exports include your saved code; keep them private.

Choose Import…, enter a JSON file path and click Import. The last export path from this session is prefilled. Imports replace boosts with the same site. Counts show added, replaced and skipped entries. JavaScript is always off for imported boosts. Missing or unreadable files change nothing. Transfer files are limited to 8 MiB.

## Test

```sh
node --test extras/plugins/boosts/test/*.test.ts
node apps/browser/src/conventions.test.mjs
```
