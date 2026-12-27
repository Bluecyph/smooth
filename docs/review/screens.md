# Preview index

[Visual review](README.md) · [Layout and input examples](../examples/README.md) · [Contribution guide](../../CONTRIBUTING.md)

Each link opens the original-size PNG. Smooth rendered these scenes offscreen with its built-in sample data. The names, clipboard items, example code, locations and usage levels belong to the demo. Every view uses the default Line indicator. Application icons can vary by Windows installation. The empty wallpaper island in the full bar is a placeholder.

## Reproduce a view

From the repository root, build the shell and use the scene and options from the tables below. For example, to render the Bar page in German, use

```powershell
cargo build --locked -p smooth-shell
target\debug\smooth.exe --render settings-bar bar.png de dark full minimal=animated indicator=line
```

For the English views, replace `de dark` with `en dark` or `en light`. The `full` option shows the entire scrolling settings page. The `scale` option enlarges small controls. Static renders show individual states. Use `smooth.exe --try` to examine focus, dragging and animation timing.

**Known text fit issue** · The idle weather pill reserves a fixed width. The German phrase “Teilweise bewölkt” ends in an ellipsis in the [forecast](de/idle-weather.png) and the full weather bar below. The German [input list](de/microphones.png) also shortens a long sample device name. Both examples preserve the rendered text.

## Power and Sound

| Scene | English | Deutsch | Render target and options |
| --- | --- | --- | --- |
| High performance | [Dark](dark/power-performance.png) · [Light](light/power-performance.png) | [Dunkel](de/power-performance.png) | `power-performance indicator=line` |
| Power saver | [Dark](dark/power-saver.png) · [Light](light/power-saver.png) | [Dunkel](de/power-saver.png) | `power-saver indicator=line` |
| Playback | [Dark](dark/sound.png) · [Light](light/sound.png) | [Dunkel](de/sound.png) | `sound indicator=line` |
| Volume mixer | [Dark](dark/mixer.png) · [Light](light/mixer.png) | [Dunkel](de/mixer.png) | `sound-mixer indicator=line` |
| Long session list | [Dark](dark/mixer-many.png) · [Light](light/mixer-many.png) | [Dunkel](de/mixer-many.png) | `sound-mixer-many indicator=line` |
| Input devices | [Dark](dark/microphones.png) · [Light](light/microphones.png) | [Dunkel](de/microphones.png) | `inputs indicator=line` |
| No active session | [Dark](dark/mixer-empty.png) · [Light](light/mixer-empty.png) | [Dunkel](de/mixer-empty.png) | `sound-mixer-empty indicator=line` |

## Bar and idle display

| Scene | English | Deutsch | Render target and options |
| --- | --- | --- | --- |
| Current forecast | [Dark](dark/idle-weather.png) · [Light](light/idle-weather.png) | [Dunkel](de/idle-weather.png) | `pill-idle scale=1.5 indicator=line` |
| Minimal line | [Dark](dark/idle-line.png) · [Light](light/idle-line.png) | [Dunkel](de/idle-line.png) | `pill-minimal minimal=line scale=1.5 indicator=line` |
| Hover icon at rest | [Dark](dark/idle-spark.png) · [Light](light/idle-spark.png) | [Dunkel](de/idle-spark.png) | `pill-minimal minimal=animated scale=1.5 indicator=line` |
| Expanded notification | [Dark](dark/notification.png) · [Light](light/notification.png) | [Dunkel](de/notification.png) | `pill-toast scale=1.5 indicator=line` |
| Weather · Gleam border | [Dark](dark/bar-weather.png) · [Light](light/bar-weather.png) | [Dunkel](de/bar-weather.png) | `bar-idle border=gleam intensity=bright indicator=line` |
| Date · Pearl border | [Dark](dark/bar-date.png) · [Light](light/bar-date.png) | [Dunkel](de/bar-date.png) | `bar-date border=pearl indicator=line` |
| No forecast · date fallback | [Dark](dark/idle-fallback.png) · [Light](light/idle-fallback.png) | [Dunkel](de/idle-fallback.png) | `bar-offline indicator=line` |
| Minimal line · Accent border | [Dark](dark/bar-minimal.png) · [Light](light/bar-minimal.png) | [Dunkel](de/bar-minimal.png) | `bar-minimal minimal=line border=accent indicator=line` |
| Minimal stars · borders off | [Dark](dark/bar-plain.png) · [Light](light/bar-plain.png) | [Dunkel](de/bar-plain.png) | `bar-minimal minimal=animated border=off indicator=line` |
| Notification · Classic border | [Dark](dark/bar-notification.png) · [Light](light/bar-notification.png) | [Dunkel](de/bar-notification.png) | `bar-toast border=classic indicator=line` |

## Music

| Scene | English | Deutsch | Render target and options |
| --- | --- | --- | --- |
| Song at rest | [Dark](dark/spotify-title.png) · [Light](light/spotify-title.png) | [Dunkel](de/spotify-title.png) | `spotify-title scale=2 indicator=line` |
| Hover controls | [Dark](dark/spotify-hover.png) · [Light](light/spotify-hover.png) | [Dunkel](de/spotify-hover.png) | `spotify-hover scale=2 indicator=line` |
| Paused · saved | [Dark](dark/spotify-paused.png) · [Light](light/spotify-paused.png) | [Dunkel](de/spotify-paused.png) | `spotify-paused scale=2 indicator=line` |
| Window preview | [Dark](dark/spotify-preview.png) · [Light](light/spotify-preview.png) | [Dunkel](de/spotify-preview.png) | `spotify-preview indicator=line` |
| Home player | [Dark](dark/spotify-home.png) · [Light](light/spotify-home.png) | [Dunkel](de/spotify-home.png) | `spotify indicator=line` |

## Communications and limits

| Scene | English | Deutsch | Render target and options |
| --- | --- | --- | --- |
| Both device indicators | [Dark](dark/status.png) · [Light](light/status.png) | [Dunkel](de/status.png) | `status-devices scale=1.5 indicator=line` |
| Microphone only | [Dark](dark/mic.png) · [Light](light/mic.png) | [Dunkel](de/mic.png) | `mic-only indicator=line` |
| Camera only | [Dark](dark/camera.png) · [Light](light/camera.png) | [Dunkel](de/camera.png) | `camera-only indicator=line` |
| Connected to Discord | [Dark](dark/discord.png) · [Light](light/discord.png) | [Dunkel](de/discord.png) | `voice scale=2 indicator=line` |
| Muted and deafened | [Dark](dark/discord-muted.png) · [Light](light/discord-muted.png) | [Dunkel](de/discord-muted.png) | `voice-muted scale=2 indicator=line` |
| Quick settings | [Dark](dark/quick.png) · [Light](light/quick.png) | [Dunkel](de/quick.png) | `voice-quick indicator=line` |
| Icon rings | [Dark](dark/rings.png) · [Light](light/rings.png) | [Dunkel](de/rings.png) | `ai-rings scale=2 indicator=line` |
| Account details | [Dark](dark/accounts.png) · [Light](light/accounts.png) | [Dunkel](de/accounts.png) | `widget-ai indicator=line` |

## Settings

| Scene | English | Deutsch | Render target and options |
| --- | --- | --- | --- |
| Minimal and style choices | [Dark](dark/bar.png) · [Light](light/bar.png) | [Dunkel](de/bar.png) | `settings-bar full minimal=animated indicator=line` |
| Weather selected | [Dark](dark/bar-weather-settings.png) · [Light](light/bar-weather-settings.png) | [Dunkel](de/bar-weather-settings.png) | `settings-bar full indicator=line` |
| Appearance | [Dark](dark/look.png) · [Light](light/look.png) | [Dunkel](de/look.png) | `settings-look full border=gleam intensity=bright indicator=line` |
| Game Mode | [Dark](dark/game-mode.png) · [Light](light/game-mode.png) | [Dunkel](de/game-mode.png) | `settings-games full indicator=line` |
| Notifications | [Dark](dark/alerts.png) · [Light](light/alerts.png) | [Dunkel](de/alerts.png) | `settings-alerts full indicator=line` |
| Weather and accounts | [Dark](dark/weather-settings.png) · [Light](light/weather-settings.png) | [Dunkel](de/weather-settings.png) | `settings-feeds full indicator=line` |
| AI limits | [Dark](dark/ai-settings.png) · [Light](light/ai-settings.png) | [Dunkel](de/ai-settings.png) | `settings-ai full indicator=line` |
| Privacy | [Dark](dark/privacy.png) · [Light](light/privacy.png) | [Dunkel](de/privacy.png) | `settings-privacy full indicator=line` |
