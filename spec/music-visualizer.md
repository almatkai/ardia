# Music visualizer

## Scope and settings

The passive audio data path, Glow, Dots, Breathing, Sparks, Beam, Lava, the playing-tab equalizer and the track waveform in the sidebar player are implemented.

All settings are global and opt-in:

| Key | Values | Default |
| --- | --- | --- |
| `musicVisualizer` | `off`, `glow`, `dots`, `breathing`, `sparks`, `beam`, `lava` | `off` |
| `musicVisualizerColors` | `space`, `cover`, `custom` | `space` |
| `musicVisualizerTuning` | per style: `height`, `brightness`, `sensitivity`, `detail`, `speed`, `colors`, `from`, `to` | empty |
| `playingTabEqualizer` | boolean | `false` |
| `playerTrackWave` | boolean | `false` |

Every style keeps its own adjustments in `musicVisualizerTuning`, keyed by style name, and only values that differ from the default are stored. Numbers are multipliers of the design below, so an untouched style is drawn exactly as specified.

| Knob | Range | Styles |
| --- | --- | --- |
| `height` | 0.2–2 | All; Glow shows it as Glow size |
| `brightness` | 0.2–1.6 | All |
| `sensitivity` | 0.4–1.6 | All; scales the bands before drawing |
| `detail` | 0.4–1.6 | Dot size, number of sparks, beam width, drop size |
| `speed` | 0.2–3 | Breathing, Beam, Lava |

`colors` overrides `musicVisualizerColors` for one style. `custom` draws a gradient from `from` (left, `#3d7bff`) to `to` (right, `#ff5fa8`). Out-of-range numbers and malformed colours are rejected. The equalizer, the row tint and the waveform ignore the adjustments.

Settings live in Tabs alongside the existing Picture in Picture and Playing now media controls. Turning everything off retains the ordinary player and speaker icon. `sidebarMediaControls: false` hides the card visualizer without disabling the playing-tab equalizer.

## Cross-platform audio path

macOS, Windows and Linux use the same `BrowserEngine::devtools_call` transport. Both MacEngine and DesktopEngine implement it through `wire_engine::delegate_wire_engine_methods!`. The isolated-world setup follows Reader: `Page.getFrameTree`, `Page.createIsolatedWorld` with universal access disabled, then `Runtime.evaluate` with `contextId` and `returnByValue`.

The app installs `crates/ardia-app/src/media/spectrum_tap.js` in the named `ardia-music-spectrum` world. Its read and stop functions exist only in that isolated world; they are not installed in the page's world. This avoids the platform-specific app-owned page-script injection and page-message allowlists. `crates/ardia-engine/src/page_script.js` is unchanged.

The tap chooses the largest unpaused, unmuted media element with positive volume. `captureStream()` feeds `createMediaStreamSource()` and an analyser with FFT size 2048. Video tracks of the captured stream are stopped at once, because only the sound is read. It never creates a media-element source, never connects to the destination, and never changes page playback or volume. A 30 Hz interval computes 32 logarithmic bands spanning 40 Hz–16 kHz. Silence updates the sequence once; repeated silent samples leave it unchanged. Trusted media events retap, and a trusted pointer/key gesture resumes a suspended context.

Same-origin child documents are scanned with bounded traversal (four levels, at most 32 documents), with their trusted listeners removed when detached. Cross-origin iframe/OOPIF media is not supported. DRM/EME sites, including Spotify, Netflix and Apple Music, cross-origin media without CORS, unsupported capture APIs and other unavailable audio sources fall back to a slow, low swell that drifts across the bands. It never invents beats, and it never settles into one flat level. WebKit pages do not provide this Chromium CDP tap.

Many players, Yandex Music among them, play through a `new Audio()` that never joins the document, so no document scan can see it. When a playing session has had no playing element for 500 ms the tap reports `lost`, and the app looks for media elements with `Runtime.queryObjects` on `HTMLMediaElement.prototype`, keeps only real nodes (at most 32), and hands each to the isolated world through `DOM.resolveNode`. The engine detaches its DevTools session as soon as no call is pending, which would drop every object id between steps, so one unresolved evaluation is held open until the hand-over ends. That query makes the page collect garbage, so it runs at most four times per tap, at 500 ms, 3 s, 10 s and 30 s, and the elements found are kept as weak references. A muted player is not `lost`.

The app starts a tap only when an enabled feature can use a playing session and a browser window showing that session's UI is visible; the waveform's recording is the one exception (see Track waveform). The card and the waveform use the sidebar-selected session. The equalizer listens to every playing tab of the window, at most the four most recently started, so each playing tab shows its own bars; a playing tab beyond that keeps its speaker icon. Polls run about every 33 ms, never overlap, and ignore unchanged sequence numbers. A lost context gets one reinstall; persistent failure stops polling until the feature/session is restarted. A read that times out because the page is busy is skipped, and only 25 in a row count as failure. Cancellation interrupts pending work and runs the isolated stop function. A replacement run waits for the old run's teardown, preventing an old stop from stopping a new tap.

Samples go into a per-coordinator `SpectrumBook`, never `ardia_state`, persistence or sync. Per-tab channels notify only their mounted visualizer views. Payloads accept exactly 32 integers in 0–255 or an unavailable marker. Consent-gated telemetry contains tap/unavailable counts only, never samples, URLs, titles, artwork or reason text.

## Renderer seam

`crates/ardia-ui/src/media/visualizer/` owns the renderer seam:

- `SpectrumChannel` supplies raw non-persisted samples and lifecycle state.
- `Smoothing::step(Spectrum, now, reduced)` produces a fixed-size `VisualizerFrame`: smoothed bands, held/falling peaks, average, opacity, fallback, frame-request and Reduce Motion (`still`) state, and `seconds`, the motion-clock time that slow movement reads.
- `VisualizerPalette` supplies the five colour stops.
- `VisualizerSurface` selects a card style, the equalizer or a row tint.
- `RenderOptions` carries the surface, the palette and the style's adjustments (`Tuning`).
- `SparkPool` is the only per-style state. It lives in the view and steps from `VisualizerFrame::seconds`.
- `paint(options, frame, sparks, bounds, window)` paints only; later styles add a match arm and painter without changing capture, polling, storage or smoothing.

Animation time comes from `sidebar::motion_clock`. Attack/release is time-based; peaks hold for 150 ms and then fall. Stopping fades light over 400 ms, after which the view stops requesting frames. Reduce Motion latches a static average tint while playback continues and requests no animation frames.

Glow uses seven overlapping soft GPUI box shadows inside and around the player, with bass on the left and highs on the right. Its paint mask bounds the light to roughly 50 points around the card and the sidebar width. Glow layers are inserted before tab-list and player content in both shared/floating and per-profile/docked layouts. The rising styles live in `styles.rs` and start just above the card. They never leave the sidebar's width or rise past the top of its page area:

| Style | Light |
| --- | --- |
| Dots | 14 columns of 7 pt dots, 13 pt apart, up to 24 rows at normal height. Alpha is `0.85 * (1 - row / rows)^1.6`. A lighter dot marks each column's falling peak. The card itself stays unlit. |
| Breathing | One height across the sidebar from overall loudness plus a slow breath (period about 4.8 s), eased with `tanh` so loud music keeps moving instead of pinning to a ceiling. Bass lights the card. |
| Sparks | Horizon and card light, plus sparks thrown by the top 40% of the bands from anywhere along the width, so the left edge is never empty. The pool holds 64 at the normal amount, at most 103, and drops new sparks when full. |
| Beam | Horizon and card light, weighted by a Gaussian beam that sweeps edge to edge and back in about 18 s. |

The horizon light is a row of at most 75 vertical strips, ten gradient quads each, over band levels blurred across neighbours. Its falloff eases in and out on both sides of the brightest point, so no line shows at the horizon, and it ends behind the card. Sparks and Beam reuse Glow's card light. The sidebar clips everything below the player's footer, so each card light is lifted until its blur fades out above that clip (`clear_of`); without this a light under the player ends in a straight horizontal line. A frame paints at most 885 quads and shadows with the usual sparks, 963 with the most, and allocates nothing of its own.

Protected audio gives every band the same gentle level: Sparks throws no sparks and Beam keeps its slow sweep over the dim light. With Reduce Motion on, all four rising styles show Glow's static card tint.

The equalizer draws each bar against that band's own recent quietest and loudest levels (forgotten over about 1.6 s, and never a range under 0.18), because loud mastered music otherwise pins all four bars to the top. It uses four rounded bars in place of the playing tab's unmuted speaker glyph, retaining the original mute control, and a soft tint behind its row content. Bars and tint take the most vivid colour of the tab's icon (the yellow of Yandex Music's star, not its black backdrop); a black-and-white icon uses the text colour, and a tab without an icon image uses the visualizer's palette. While the pointer is on the row the bars give way to the speaker icon, so the mute button is plain to see.

The Space ladder starts at the effective window space/page colour hue, then adds 6 degrees per stop, with saturation `[78, 82, 86, 90, 95]%` and lightness `[46, 56, 65, 76, 89]%`. Near-grey spaces stay low saturation. Cover palettes use `page_palette::extract` and `PageColors::picked`, cached with bounded artwork entries and evicted with them. Missing or neutral artwork falls back to Space.

## Lava

GPUI has no app-facing custom fragment shader or metaball primitive, so Lava (`styles::paint_lava`) approximates merging with soft GPUI box shadows: one wide base light on the card's top edge, the shared card light at 60% strength, and for each of seven drops spread from bass (left) to highs (right) a round drop plus a smaller neck light partway back to the card. Overlapping blurs read as drops joining each other and the card. That is a fixed 22 lights per frame. Louder bands make a drop bigger and lift it higher; each drop has its own slow rise and fall from fixed per-drop phases and speeds on `frame.seconds`. A drop's colour comes from the palette by height: the bass shade at the card, lighter higher up. Drop centres stay within 110 points of the card and only the sidebar stage clips them, so a soft edge is never cut into a straight line; they sit behind the tab list. Like the other rising styles, Reduce Motion shows the static card light instead.

## Several players

Other sessions rest as a stack beneath the card: up to three 5-point edges, each 6 points narrower per side than the one above, cut off where the card begins so nothing shows through it. Hovering opens the card and the edges grow into full rows below it in the same movement; a row click makes that session lead. Rows take clicks only once the card has settled, and while the pointer rests on the card's play button the stack stays closed so the button does not move away. Glow follows the card, because it is the card's own light. Every other style stays where it rests: the opening card slides over it, and dots and sparks under the card are not drawn, so they never show through its text.

## Track waveform

With `playerTrackWave` on and a known duration, the sidebar player's top row grows by 18 points (a 16-point waveform plus a 2-point gap) and every dependent layout follows it: `player_height`, the reserved shared slot, the visualizer layer, the controls, volume pill, chips, close button and hover zone. The remaining time moves into the title row, right-aligned on the title, and the trailing control (time left while playing, play while paused) is hidden: hovering opens the card, which has its own play button. Live streams and calls hide the waveform and keep the existing layout.

The app cannot know the whole track in advance, so it records loudness as playback passes. Recording belongs to the tap, not to the drawn waveform: with `playerTrackWave` on, the four most recently started playing tracks of a known length are recorded even while their window is covered or on another desktop, another profile is in front, or the music tab itself is showing, so coming back never leaves a flat stretch. A tap that nothing draws is read every 125 ms instead of 33 ms. A thread-local `WaveBook` keeps at most 12 tracks, each a fixed 200-slot buffer keyed by a hash of the tab, title, artist and duration, and evicts the least recently used track. Only the slot under the playhead records, once per spectrum sample. Unrecorded parts draw a flat baseline. Analyser levels are decibels, which squeeze a mastered track into a narrow band, so heights are drawn against the loudest recorded slot with a 2.5 power curve.

The shape is drawn as rounded 2-point bars with 1.5-point gaps, snapped to device pixels, and the loudest slot reaches 80% of the 16 points, so loud music reads as bars rather than one solid block. Loudness is a weighted mean (65% bass, 35% the rest), so it never saturates and every recorded slot keeps its own height. The played part uses the palette on a gradient that brightens towards the playhead; the unplayed part is white at 22% (black at 16% in light mode). The playhead is a white dot with a soft palette glow that swells slightly with bass, and columns within about 3% of the playhead mix in the live spectrum. Hovering opens the card, and an open card already has its own seek bar and times, so the waveform and the title-row time fade out in the first 30% of the opening and their 18 points close up: an open card looks the same with and without the waveform. The waveform always spans to the card's right inset; the title row makes room for the close button on hover. It is a picture only: seeking belongs to the open card's bar. Reduce Motion keeps the waveform but drops the pulse and the live region.

## Verification

Run the standalone tap tests with `node --test crates/ardia-app/tests/spectrum_tap.test.mjs`. Rust tests cover settings, bounded samples, single-flight CDP polling, cancellation/reinstallation, lifecycle triggers, smoothing, palettes and real GPUI player/row integration. Keep `CARGO_TARGET_DIR` under this checkout's `target/` and use `gpui_platform/runtime_shaders` when Metal build tools are unavailable.

A real before/after video and owner UI approval are required before landing. Unit tests and mock CDP transport do not establish live-site audio compatibility or cross-platform visual parity.

## Settings cards

Settings → Tabs has its own Music visualizer group. Every style, Off included, is a picture card with a miniature player and the shipped painter running over a built-in 104 BPM pattern, so a card shows what the sidebar will draw. No page audio is read for the cards. Cards ask for frames only while they are visible, and with Reduce Motion each holds one lit frame. Cards use the user's own adjustments and custom colours, and the rows under them edit the selected style only.
