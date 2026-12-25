# Like in the media player

The open sidebar player and the pinned-tab hover player show a heart when the playing site has a like for the track. It is outlined when the track is not liked and filled when it is; a press likes the track or takes the like back. A site without a like, or one whose button cannot be found, shows no heart.

Media Session has no like action, so each site has a small adapter in `crates/ardia-app/src/media/site_like.js`. It reads the state of the site's own button and presses that button, so it needs no API key and uses the account signed in on the page.

## Sites

| Site | What the heart does | Where the button comes from |
| --- | --- | --- |
| YouTube, Shorts | Like | `aria-pressed` on the like button |
| YouTube Music | Like | `aria-pressed` in the player bar |
| Yandex Music | Like | like icon in the player bar, any language |
| Spotify | Liked Songs | `add-button` in the now playing bar |
| SoundCloud | Like | player badge |
| Deezer | Favourite | heart icon beside the track |
| Tidal | Favourite | footer player |
| Pandora | Thumbs up | thumbs up button |
| Apple Music | Favourite | favourite button in the player |
| VK | My music | by label (English, Russian) inside the player |
| Amazon Music | Like or library | by label (English, Russian) inside the player |
| Bandcamp, custom domains too | Wishlist; bought music shows no heart | album or track page |
| Jellyfin, Navidrome | Favourite | found by their player on any address |

The adapters were written from public sources (WebNowPlaying, Web Scrobbler and the Apple Music and Bandcamp bundles). VK and Amazon Music have no public reference, so they match labels only.

## How it runs

`crates/ardia-app/src/media/like.rs` evaluates the adapter through `BrowserEngine::devtools_call` in the isolated world `ardia-media-like`, on macOS, Windows and Linux alike. WebKit pages use the shared page evaluator. No engine change is needed.

Only tabs whose player a visible window can show are asked: the leading sidebar session and up to four pinned tabs. They are asked every 2 s, and at once when the track changes. A page without an adapter is asked three times and then left alone until its next track.

A press fills or empties the heart at once, and the script presses the site's button only if its state differs from the wanted one. The state is read again after 0.5 s and 1.5 s more. If the site did not take it, the heart goes back and the tab is shown, because the site is asking for something: a sign-in, or Spotify's playlist menu when a saved song is removed.

At the narrowest sidebar a video with Picture in Picture has no room for the heart, so it is left out there.

Watch `usage_counts.media_likes_pressed` against `usage_counts.media_likes_left_to_page`: a rising share means an adapter no longer matches its site.

## Tests

`node --test crates/ardia-app/tests/site_like.test.mjs` covers the adapters. Rust tests in `media/like/tests.rs` cover polling, presses, refusals and teardown.
