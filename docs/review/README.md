# Smooth 0.6.0 · Visual review

[Fixes](#fixes) · [Quality of life](#quality-of-life) · [Organization](#organization) · [Layout and input examples](../examples/README.md) · [All previews](screens.md)

Smooth rendered these views using its built-in demo profile. **Line is the default running-app indicator and stays selected in every preview.** Open any image at full size, or use the [preview index](screens.md) for the dark, light and German versions of each scene.

[![A taskbar with a weather pill, a centered app row, icon rings and Gleam borders](dark/bar-weather.png)](dark/bar-weather.png)

## Fixes

### Power mode follows the plan

On some Windows systems, the Mode selector stayed on Balanced when a fixed power plan was active. The highlighted choice now follows that plan. Balanced-based plans keep the Windows mode selector.

| High performance | Power saver |
| --- | --- |
| [![Performance is selected above the checked High performance plan](dark/power-performance.png)](dark/power-performance.png) | [![Efficiency is selected above the checked Power saver plan](light/power-saver.png)](light/power-saver.png) |

### A consistent resting height

Weather, the minimal line and the small star icon use the same height as the other islands. The stars animate only while pointed at. A [notification](dark/notification.png) can still expand [above the row](dark/bar-notification.png).

| Weather | Minimal line | Animate on hover |
| --- | --- | --- |
| [![Weather and today's high and low](dark/idle-weather.png)](dark/idle-weather.png) | [![Thin accent line](dark/idle-line.png)](dark/idle-line.png) | [![Small stars at rest](dark/idle-spark.png)](dark/idle-spark.png) |

Choose [Date](light/bar-date.png) for a permanent calendar label. If Weather has no forecast, [the date fills its place](dark/idle-fallback.png). Long descriptions can still end in an ellipsis, as in the [German forecast](de/idle-weather.png).

See [Start, calendar and pointer checks](../examples/README.md) for the nickname fallback, opening a calendar on the clicked display, precision scrolling and edge reveal.

## Quality of life

### Spotify controls on hover

| Song | Hover | Paused and saved |
| --- | --- | --- |
| [![Cover, song title and waveform](dark/spotify-title.png)](dark/spotify-title.png) | [![Pause, Next and an empty heart between the same cover and waveform](dark/spotify-hover.png)](dark/spotify-hover.png) | [![Play, Next and a filled heart](dark/spotify-paused.png)](dark/spotify-paused.png) |

After 140 ms of hover, the text crossfades to three controls over 220 ms at normal speed. The cover and waveform stay in place. A brief trip over the edge gets a 75 ms grace period. Turning off Windows animations skips the fade and the grace period.

The cover opens [Home](dark/spotify-home.png), where Previous remains available. The [window preview](light/spotify-preview.png) also has a heart. Hover can check saved status. Only a click requests an add to Liked Songs, and a filled heart leaves the song saved. This requires a matching desktop Spotify session and compatible controls.

### Sound without scrolling past devices

| Playback | Volume mixer | Microphone |
| --- | --- | --- |
| [![Playback devices below the tab row](dark/sound.png)](dark/sound.png) | [![Application sliders directly below Volume mixer](dark/mixer.png)](dark/mixer.png) | [![Separate input buttons for three microphones](dark/microphones.png)](dark/microphones.png) |

The tabs stay visible [above long lists](de/mixer-many.png) and [when nothing is playing](light/mixer-empty.png). **Win+Ctrl+V** opens Volume mixer directly when Smooth handles the shortcut. Muting a Windows input affects every app using it.

### Keep Discord in the background

| Connected | Muted and deafened |
| --- | --- |
| [![Discord with microphone and headphone buttons](dark/discord.png)](dark/discord.png) | [![Both buttons marked in red](dark/discord-muted.png)](dark/discord-muted.png) |

Discord's two buttons act on the call without bringing its window forward. Click the Discord icon to bring it forward deliberately. The same controls appear in [Quick settings](light/quick.png). Other supported desktop apps, including [Teams and TeamSpeak](../examples/README.md#call-shortcuts-and-device-indicators), get shortcuts to a tray menu or window when Windows reports device activity. A shortcut alone does not establish that a call is active.

## Organization

### Separate device use from call controls

[![Microphone and camera indicators beside the network and speaker icons](dark/status.png)](dark/status.png)

**Settings → Bar → Camera and microphone** controls the [microphone](light/mic.png) and [camera](light/camera.png) indicators independently. Hiding them changes visibility only. The microphone opens input controls, and the camera opens Windows camera privacy settings. Use **Bar → Islands → Call controls** to show the separate communications pill.

### See limits by account

| On the bar | In the panel |
| --- | --- |
| [![Claude and Codex rings with individual usage levels](dark/rings.png)](dark/rings.png) | [![Session and weekly limits, including reset times](dark/accounts.png)](dark/accounts.png) |

Each account assigned to the bar gets one ring. Hover for the percentage and next known reset. Click to see all periods. [AI limits](light/ai-settings.png) lets you choose used or remaining, the relevant period and which accounts appear. Codex uses the installed ChatGPT icon when available.

### Keep related settings together

Drag Settings by the top handle. It stays open while you try Start or another panel. A card grows to show dependent choices and shrinks when they no longer apply.

| Setting | What to look for |
| --- | --- |
| [Bar · Weather](dark/bar-weather-settings.png) → [Minimal](dark/bar.png) | Minimal style appears inside When idle. Open apps, disk display and bar visibility also stay with their parent settings. |
| [Appearance](light/look.png) | Five border choices and an intensity control when a border is enabled. |
| [Game Mode](dark/game-mode.png) | Choose which screen hides the bar, edge reveal, persistence across screens, shortcuts, alerts, sounds and live activity. |
| [Notifications](dark/alerts.png) · [Weather and accounts](light/weather-settings.png) | Duration sits with Show in the pill. Town results appear below the search field when choosing a location. |
| [Privacy](light/privacy.png) | [Website icons](../examples/README.md#drag-to-pin) are on by default. Smooth requests icons over HTTPS from the pinned site, which can see the user's IP address. The request omits the saved page path and query. Turn off Website icons to skip these requests. |

<details>
<summary>Compare the Appearance and Game Mode pages</summary>

| Appearance | Game Mode |
| --- | --- |
| [![Gleam border preview with intensity set to Bright](light/look.png)](light/look.png) | [![Full-screen visibility, shortcut and alert settings](dark/game-mode.png)](dark/game-mode.png) |

</details>

<details>
<summary>Compare the five border options with Line selected</summary>

**Gleam** · Bright intensity

[![Highlight around each pill, with a forecast in the idle pill](dark/bar-weather.png)](dark/bar-weather.png)

**Pearl** · Date

[![Pearl borders with the date visible](dark/bar-date.png)](dark/bar-date.png)

**Accent** · Minimal line

[![Accent outlines with a minimal idle line](dark/bar-minimal.png)](dark/bar-minimal.png)

**Off** · Small stars at rest

[![Borderless islands with the idle stars](dark/bar-plain.png)](dark/bar-plain.png)

**Classic** · Notification

[![Classic borders during an expanded notification](dark/bar-notification.png)](dark/bar-notification.png)

</details>

**Settings → Bar → Running apps** also offers Dots, Glow and Tile. Selecting Glow reveals choices for the bar accent, icon colour and inverted icon colour.

For app centering, monitor filtering, moving islands across the app row, drag-and-drop and Windows menu actions, see the [layout and input examples](../examples/README.md).
