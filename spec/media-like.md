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

Tried on the live sites on 2026-12-26, in a scratch profile without personal accounts:

| Site | Result |
| --- | --- |
| Jellyfin, Navidrome (public demos) | reads the state, likes and takes the like back |
| YouTube, YouTube Music, SoundCloud, Bandcamp | reads the state; a press opens the site's own sign-in |
| Yandex Music | finds the button, which the site turns off until you sign in |
| Tidal | finds the button |
| Apple Music, Spotify | the player has no button until you sign in |
| Shorts, Deezer, Pandora, VK, Amazon Music | not tried |

## How it runs

`crates/ardia-app/src/media/like.rs` evaluates the adapter through `BrowserEngine::devtools_call` in the isolated world `ardia-media-like`, on macOS, Windows and Linux alike. WebKit pages use the shared page evaluator. No engine change is needed.

Only tabs whose player a visible window can show are asked: the leading sidebar session and up to four pinned tabs. They are asked every 2 s, and at once when the track changes. A page has 3 s to answer, because a busy page can stall that long after a tab switch, and one that did not answer or has no button yet is asked again after 0.25 s, 0.5 s and 1 s. A page without an adapter is asked three times and then left alone until its next track. A player that hides and comes back with the same track shows its last known heart at once.

A press fills or empties the heart at once, and the script presses the site's button only if its state differs from the wanted one. The state is read again after 0.5 s and 1.5 s more. If the site did not take it by then, the heart goes back and the tab is shown, because the site is asking for something: a sign-in, or Spotify's playlist menu when a saved song is removed. A page that does not answer, or keeps its button turned off while it saves, gets 8 s more before that; the heart stays filled meanwhile. A press that never reached the page is made again.

At the narrowest sidebar a video with Picture in Picture has no room for the heart, so it is left out there.

Watch `usage_counts.media_likes_pressed` against `usage_counts.media_likes_left_to_page`: a rising share means an adapter no longer matches its site.

## Tests

`node --test crates/ardia-app/tests/site_like.test.mjs` covers the adapters. Rust tests in `media/like/tests.rs` cover polling, presses, refusals and teardown.
