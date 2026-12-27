# Smooth taskbar changes for review

[Visual guide](docs/review/README.md) · [Taskbar walkthrough](docs/examples/README.md) · [Preview index](docs/review/screens.md) · [Hands-on checks](docs/examples/README.md#manual-checks)

![Centred apps with a line under each running app](docs/examples/images/primary-dark.png)

This series starts at [Smooth 0.6.0](https://github.com/fursonek/smooth/tree/f8599a83c7216d11eca02cb884f4af203839281f). The first four fixes are small starting points for review. Later commits build on shared layout and settings changes. Read the series in order when testing the full set.

## Changes in commit order

| Commit | Area | What to look for |
| --- | --- | --- |
| `057e4f0` | Fix | [Start](docs/examples/README.md#keep-settings-open-while-testing-start) uses the configured nickname and falls back to the Windows name. |
| `7814fec` | Fix | [Power](docs/review/README.md#power-mode-follows-the-plan) follows fixed plans and refreshes its mode after external changes. |
| `0bc93ed` | Fix | Keep fractional touchpad movement and respect Windows wheel preferences. |
| `276f691` | Fix | Cover a returning Explorer taskbar promptly while replacement is enabled. |
| `71ad539` | Quality of life | Add [Windows task view and desktop commands](docs/examples/README.md#windows-and-pin-menus) to the bar menu. |
| `35251c8` | Quality of life | Add the current Spotify desktop track to Liked Songs from [Home](docs/review/dark/spotify-home.png) or a [preview](docs/review/light/spotify-preview.png). |
| `647dcb7` | Quality of life | Preserve shortcut arguments and resolve [website icons](docs/examples/README.md#drag-to-pin) with a cache and a privacy switch. |
| `9b07120` | Quality of life | Follow Windows display rules or specify where [pins and open windows](docs/examples/README.md#choose-which-windows-appear-on-each-screen) belong. |
| `c469db2` | Appearance | Match resting pill heights. Add [weather, date and minimal idle states](docs/review/README.md#a-consistent-resting-height), borders and running-app indicators. Default to **Line** and retain saved choices. |
| `351e68e` | Quality of life | Add [input selection, device mute and Discord controls](docs/review/README.md#keep-discord-in-the-background) that leave Discord in the background. |
| `30d39dc` | Fix and options | Require a sustained hover at the screen edge. Choose [Game Mode](docs/review/dark/game-mode.png) behaviour per feature and keep other displays accessible. |
| `ee64b5c` | Fix | Keep Settings open and movable. Open [the calendar](docs/examples/README.md#open-the-calendar-where-you-clicked) on the button and display that received the click. |
| `281a439` | Quality of life | [Centre the apps](docs/examples/README.md#centre-the-apps-or-the-whole-row), drag islands across them, hover to restore a window and drop Start items, links or shortcuts between pins. |
| `e5220c0` | Organisation | Show [one ring per AI account](docs/review/README.md#see-limits-by-account). Use the installed ChatGPT icon for Codex when available. |
| `be40694` | Organisation | Separate [communication shortcuts](docs/examples/README.md#call-shortcuts-and-device-indicators) from optional microphone and camera indicators in the status area. |
| `cee736b` | Organisation | Keep the [volume mixer](docs/review/README.md#sound-without-scrolling-past-devices) above long lists. Open it directly with **Win+Ctrl+V** when Smooth handles the shortcut. |
| `c6e1866` | Organisation | [Expand related choices](docs/review/README.md#keep-related-settings-together) inside their parent settings card. |
| `1c07849` | Fix | Keep playback controls bound to the same Windows media session across refreshes and reject stale clicks. |
| `62c6658` | Quality of life | [Crossfade the track title into playback controls](docs/review/README.md#spotify-controls-on-hover). Keep the cover still and respect reduced motion. |
| `4459dc1` | Fix | Show the selected running-app effect alone in [Bar settings](docs/review/dark/bar.png). |

## Integration details

- **Web pins.** The saved URL stays in the local profile. Website icons are enabled by default. An HTTPS request to the pinned host can reveal the user’s IP address to that host. The icon request omits the page path, query and credentials. **Settings → Privacy → Website icons** disables fetching.
- **Calls.** Device mute affects other apps using that input. Discord mute and deafen use the desktop client’s accessibility controls. When call controls are enabled, Smooth checks for Discord roughly every four seconds and every 950 ms during a detected call. Review this polling against [Smooth’s idle guidelines](docs/DESIGN.md). Teams, TeamSpeak and other supported clients offer shortcuts. Device activity alone cannot confirm a call.
- **Spotify.** Reading saved status is passive. A click on the heart can briefly restore a minimised Spotify window to reach its Add button. Smooth checks the current song and leaves saved tracks in the library.
- **Screenshots.** The 56 scenes use sample data in English dark, English light and German dark. The German forecast and a long sample input name can end in an ellipsis. The [extra examples](docs/examples/README.md#render-these-examples) use a separate demo patch.

## Verification on Windows

Formatting, Clippy with warnings treated as errors and 369 tests passed. The test run excluded two interactive checks that minimise windows or bring the Run dialog to the front. To reproduce the run with cached dependencies, use

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline -- --include-ignored --skip show_desktop_minimizes_and_restores_a_window --skip the_run_window_comes_to_the_front
```

In three 30-second samples, an isolated debug copy using `--try` and the minimal idle pill used 1.28 seconds of CPU time with call controls off and 1.34–2.50 seconds with them on. These short samples do not establish a performance difference. Repeat with an optimised build on the target hardware before drawing conclusions.

Use the [contribution guide](CONTRIBUTING.md) and [manual checklist](docs/examples/README.md#manual-checks) for a live pass. Check focus with Discord, Spotify and Settings, then test the real monitor arrangement, touchpad, file handoff, Explorer restart and game transitions. The rendered examples illustrate the expected states. They cannot verify those interactions.
