# Taskbar walkthrough

[All feature previews](../review/README.md) · [Light and German versions](#all-views) · [Render these examples](#render-these-examples)

These are stills from Smooth’s renderer with simulated windows, app activity and settings. Every example uses **Line**, the default under **Settings → Bar → Running apps**. The examples use the same layout and drawing code as the taskbar. The [manual checks](#manual-checks) cover interactions a still image cannot show.

## Centre the apps or the whole row

Under **Settings → Bar → Centre**, choose what stays in the middle of the display. The three strips below use the same screen width and the same four apps.

**Whole bar.** The row has equal space on either side. The wide status area pushes the apps to the left of centre.

![Whole bar centred, with the app group left of the middle](images/whole-dark.png)

**Apps.** The app group sits in the centre. The weather pill and system indicators extend outwards.

![App group centred, with weather on the left and processor and clock on the right](images/primary-dark.png)

**After dragging Processor across the apps.** The processor graph changes sides while the apps stay in place.

![Processor on the far left, with the same app group still centred](images/reorder-dark.png)

## Choose which windows appear on each screen

Enable **On every screen** and select **Main + local** under **Open apps**. The main display above includes pinned apps and all windows. In this example Calculator and one Terminal window belong to the second display. Notepad is pinned but closed. Explorer is open only on the main display.

![Second display with Start, Calculator and Terminal only](images/secondary-dark.png)

Choose **Windows** to follow the Windows taskbar preference. **All** repeats the full list everywhere. **Local only** limits each display to its own windows and keeps pins on the main display.

## Keep Settings open while testing Start

Drag the top of Settings to move it out of the way. In this example **General → What to call you** is set to **Nova**. Opening Start retains the settings page and shows **Nova** and its initial in the account button. Clearing that field restores the Windows name.

![Start on the left and Settings on the right both display the nickname Nova](images/workspace-dark.png)

## Drag to pin

Drag Paint from the pinned grid in Start and pause between Notepad and Calculator. Smooth opens a slot marked **+**. On a full bar, a narrow line marks the insertion point.

![A plus sign marks a new slot between Notepad and Calculator](images/gap-dark.png)

Release over the slot to pin the app there. The same target accepts supported shortcuts and web links.

![The Paint icon occupies the former plus slot](images/pinned-dark.png)

For a website, Smooth can display a cached icon. The fixture supplies a sample green globe for `example.org` in memory. No site was contacted to create this picture.

![A sample cached website icon in the same slot](images/cached-dark.png)

If the icon is unavailable, the [site initial appears instead](images/url-dark.png). **Settings → Privacy → Website icons** controls requests to pinned sites. With fetching enabled, the site can see the requester's IP address. The icon request omits the saved page path and query.

## Open the calendar where you clicked

With **When idle → Date** and **Floating panels** off, both the date pill on the left and the clock on the right open Home.

![The left date pill and the right clock flank the apps](images/clock-row-dark.png)

| Click the date pill | Click the clock |
| --- | --- |
| ![The calendar expands on the left, keeping the clock visible](images/home-dark.png) | ![The calendar expands on the right, keeping the date pill visible](images/clock-dark.png) |

With floating panels enabled, the calendar opens above or below the originating button on its monitor.

## Call shortcuts and device indicators

Here the call pill contains Discord’s mic and deafen buttons, followed by Microsoft Teams and TeamSpeak shortcuts. The fixture uses the fallback labels **T** and **TS**. The microphone and camera indicators sit beside the network and volume icons.

![Discord, Teams and TeamSpeak in the call pill and two active device indicators in the status pill](images/clients-dark.png)

Turn off the two indicators in **Settings → Bar → Camera and microphone**. The call controls stay available. These display switches leave device access unchanged.

![The same communication controls with both device indicators hidden](images/clients-off-dark.png)

A matching client using a device can offer a shortcut to its tray menu or window. The shortcut alone cannot confirm that a call is in progress.

## Windows and pin menus

Right-click the bar to reach Windows taskbar settings, Task view or Show or restore desktop. The right-click menus for Paint in Start and a pinned website show the available actions for those targets.

| Taskbar | Paint in Start | Website on the bar |
| --- | --- | --- |
| ![Bar menu with Windows shortcuts](images/commands-dark.png) | ![Paint menu with Pin to the bar](images/app-dark.png) | ![Website menu with Open, Unpin, Change icon and Hide](images/site-dark.png) |

## Manual checks

| Interaction | Try it | Expected result |
| --- | --- | --- |
| Precision scrolling | Scroll slowly with two fingers in a long settings page, then reverse direction. | Small movements accumulate and the list responds to the reversal. Check the Windows wheel preference as well. |
| Hidden bar | With reveal enabled, move near the edge, briefly cross it, then hold at the outermost pixel. | Only the sustained edge hover reveals the bar, after about 90 ms. |
| File handoff | Minimise a running editor. Hold a file over its app button for about 400 ms without releasing. | A single window comes forward. A group offers a window choice. Continue dragging into the destination. |
| Pin versus open | Hold a shortcut between icons, then cancel. Repeat and release on the insertion target. | The first drag preserves the old order. The second adds a pin. Hovering a closed app does not launch it. |
| Monitor targeting | Open the calendar from the second display’s clock, then from its date pill. | Home follows the selected button and stays on that display. |
| Persistent settings | Move Settings by its header, open Start and return to Settings. | The same page remains available in the chosen position. Use Close to dismiss it. |

## Render these examples

The regular [preview index](../review/screens.md) uses the built-in renderer. This walkthrough needs additional sample windows, drag positions and call states. The [render script](fixtures/Render-Examples.ps1) exports a committed revision to a new directory, applies a [demo-only patch](fixtures/examples.patch) there and renders 18 scenes in each of three variants. The patch stays out of the shipping executable.

From a Windows checkout with PowerShell 7.4 or later, Git and the [build tools](../../CONTRIBUTING.md#building), run the following from the repository root. Pick a fresh destination outside the checkout. The offline build needs the locked Cargo dependencies in the local cache.

```powershell
.\docs\examples\fixtures\Render-Examples.ps1 -Source . -Destination ..\smooth-examples
```

The PNGs are in the destination’s `images` directory. Add `-PrepareOnly` to inspect the exported code without compiling or rendering.

## All views

Open a full-resolution PNG for each variant. German uses the dark theme. The German weather summary **Teilweise bewölkt** is shortened with an ellipsis in the narrow weather pill. The full text fits in Home.

| View | Dark | Light | German |
| --- | --- | --- | --- |
| Centred apps on the main display | [Dark](images/primary-dark.png) | [Light](images/primary-light.png) | [DE](images/primary-de.png) |
| Second display | [Dark](images/secondary-dark.png) | [Light](images/secondary-light.png) | [DE](images/secondary-de.png) |
| Whole bar | [Dark](images/whole-dark.png) | [Light](images/whole-light.png) | [DE](images/whole-de.png) |
| Processor on the left | [Dark](images/reorder-dark.png) | [Light](images/reorder-light.png) | [DE](images/reorder-de.png) |
| Pin insertion | [Dark](images/gap-dark.png) | [Light](images/gap-light.png) | [DE](images/gap-de.png) |
| Paint pinned | [Dark](images/pinned-dark.png) | [Light](images/pinned-light.png) | [DE](images/pinned-de.png) |
| Website fallback | [Dark](images/url-dark.png) | [Light](images/url-light.png) | [DE](images/url-de.png) |
| Start nickname | [Dark](images/start-dark.png) | [Light](images/start-light.png) | [DE](images/start-de.png) |
| Calendar from clock | [Dark](images/clock-dark.png) | [Light](images/clock-light.png) | [DE](images/clock-de.png) |
| Calendar from date | [Dark](images/home-dark.png) | [Light](images/home-light.png) | [DE](images/home-de.png) |
| Date and clock | [Dark](images/clock-row-dark.png) | [Light](images/clock-row-light.png) | [DE](images/clock-row-de.png) |
| Bar menu | [Dark](images/commands-dark.png) | [Light](images/commands-light.png) | [DE](images/commands-de.png) |
| Start app menu | [Dark](images/app-dark.png) | [Light](images/app-light.png) | [DE](images/app-de.png) |
| Pinned website menu | [Dark](images/site-dark.png) | [Light](images/site-light.png) | [DE](images/site-de.png) |
| Call shortcuts | [Dark](images/clients-dark.png) | [Light](images/clients-light.png) | [DE](images/clients-de.png) |
| Device indicators hidden | [Dark](images/clients-off-dark.png) | [Light](images/clients-off-light.png) | [DE](images/clients-off-de.png) |
| Cached website icon | [Dark](images/cached-dark.png) | [Light](images/cached-light.png) | [DE](images/cached-de.png) |
| Settings beside Start | [Dark](images/workspace-dark.png) | [Light](images/workspace-light.png) | [DE](images/workspace-de.png) |
