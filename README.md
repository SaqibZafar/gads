# Sidebar Dock

A light, always-on dock for Windows 11. It shows prayer times, processor, memory, graphics, running apps, network and drive activity in one column at the edge of your screen.

It is a native program written in Rust and drawn with Direct2D. There is no browser, web view or separate runtime inside: one file, about 1.3 MB including a list of 34,000 cities.

![Sidebar Dock on the desktop, pinned, and its settings](docs/screenshot.png)

Sidebar Dock was called Gads up to version 0.3.0. Running the new version moves an old Gads install over, settings included.

## What it does

| Section | Shows |
|---|---|
| **Prayer times** | Countdown to the next azan, all six times, the sun's position, and a sky that changes through the day |
| **Processor** | Load, live clock speed, one minute of history, and every thread |
| **Memory and graphics** | Memory in use, graphics load and temperature |
| **Apps** | Every process grouped by app, sortable by processor or memory use, with a button to end one |
| **Network** | Download and upload speed, session totals, local address, and public address on request |
| **Drives** | Free space, plus live read and write speed for each drive |

You can turn any section off in settings.

### Three ways to place it

- **Pinned:** reserves a strip at the left or right edge of a screen, the way the taskbar does. Maximised windows stop at the dock instead of covering it.
- **On desktop:** separate cards that sit on your wallpaper, behind your windows.
- **Window:** a floating panel that stays on top.

Drag the dock by its clock to pull it off an edge. Drop it at an outer edge of your screens to pin it again.

### Background

Choose **Solid**, **Frosted** (blurred glass) or **Clear**. Frosted and Clear have light, medium and dark tints.

### Clock and text

Pick colours for the time and the date, an accent colour for charts, bars and switches, and a font: Geist (built in), Segoe UI, Bahnschrift, Cascadia Mono, Georgia or Consolas. The clock can be 12- or 24-hour and can show seconds.

## Install

1. Download `SidebarDock.exe` from the [latest release](https://github.com/SaqibZafar/sidebar-dock/releases/latest).
2. Run it. The dock appears at the right edge of your right-most screen.
3. To keep it, click the gear, then **Install on this PC**.

Installing needs no administrator rights. It copies the program to `%LOCALAPPDATA%\Programs\SidebarDock`, adds a Start menu entry, and starts Sidebar Dock when you sign in. You can turn off starting at sign-in from the same settings page.

The program is not code-signed, so Windows may warn about an unknown publisher the first time you run it.

**To remove it,** use **Uninstall** in the dock's settings, or Windows **Settings > Apps**.

## Using it

| To do this | Do this |
|---|---|
| Open settings | Click the gear |
| Change the mode | Click the icon beside the gear, or right-click the dock |
| Sort apps | Click **CPU** or **Memory** above the list |
| End an app | Click **×** on its row, then **End** |
| Move the dock | Drag it by the clock |

Ending an app closes all of its processes immediately, so unsaved work in it is lost. Core Windows processes have no **×**.

## Prayer times

Times are calculated on your PC, with no internet connection.

- **Off until you want it:** prayer times start off. The first time you turn them on, Windows asks once for your location. Refuse and it uses New York City until you pick your city.
- **Location:** choose a country and city from 34,000 cities worldwide (every city of 15,000 people or more), or turn on **Detect location** to use Windows location services. Detection runs when you turn it on and every 3 hours after; your position stays on your PC.
- **Methods:** 18 in all: Karachi, Muslim World League, North America (ISNA), Egypt, Umm al-Qura, Gulf region, Dubai, Kuwait, Qatar, Singapore, Malaysia (JAKIM), Indonesia (Kemenag), Turkey (Diyanet), France (UOIF), Russia, Moonsighting Committee, Tehran and Jafari (Qum).
- **Madhab:** Hanafi, Shafi'i, Maliki, Hanbali or Jafari (Shia). Hanafi sets Asr when a shadow is twice an object's height; the others when it equals the height. Choosing Jafari switches to a Shia method, and choosing a Shia method switches the madhab to Jafari.
- **Adjust each time:** move any time up to 30 minutes earlier or later, so it matches your local mosque.
- **High latitudes:** where the sun never sinks far enough for Fajr or Isha, such as London in summer, those times use a share of the night instead.
- **First run:** the method, madhab and city start from your Windows region: the country's largest city. In Pakistan, for example, that means Karachi method, Hanafi and Lahore. You can change all of them in settings.
- **Hijri date:** adjustable by up to two days either way.

### Reminders

Sidebar Dock can remind you 5 minutes before each azan and again when it starts. Choose which prayers get reminders, including sunrise if you want one. A reminder plays a short chime once, slides up, stays for 5 seconds, then slides away. Point at it to keep it open, or click it to close it.

- **Pinned or Window mode:** the reminder slides up over the bottom of the dock, at the dock's full width.
- **On desktop mode:** the reminder slides up in the bottom-right corner of the screen.

Use **Show a test notification** in settings to see one. Low-disk warnings appear the same way.

The Karachi method adds a few safety minutes, as many Pakistani timetables do: 1 to Fajr and sunrise, 4 to Dhuhr and 3 to Maghrib. Times are shown in your PC's time zone, so pick a city in that zone. Compare them with your local mosque before relying on them.

## Performance

Measured on a Ryzen 7 5800X with the dock pinned and every section on:

| | |
|---|---|
| Memory | 23–27 MB |
| Processor | 0.1–0.2% |

Most readings update every second or two. Sampling and drawing stop while a full-screen app covers the dock.

## Privacy

Sidebar Dock has no telemetry and no accounts. It connects to the internet only when you click **Show public IP**, which asks [api.ipify.org](https://www.ipify.org) for your address. Settings are stored in `%USERPROFILE%\.sidebardock\settings.ini` and are kept after uninstalling, so a reinstall restores them. **Reset settings** deletes them. If you turn on **Detect location**, your position comes from Windows and stays on your PC. See the full [privacy policy](PRIVACY.md).

## Build from source

You need 64-bit Windows, [Rust](https://rustup.rs), and the Visual Studio C++ build tools with the Windows SDK.

```powershell
git clone https://github.com/SaqibZafar/sidebar-dock.git
cd sidebar-dock
cargo build --release
```

The program is created at `target\release\SidebarDock.exe`. Run the tests with `cargo test`. One of them starts a copy of `ping.exe` and ends it, to check the **End** button's logic.

### Source layout

| File | Contents |
|---|---|
| `src/main.rs` | Window, modes, edge pinning, input, tray icon and notifications |
| `src/ui.rs` | Layout and everything drawn on the dock |
| `src/gfx.rs` | Direct2D and text drawing |
| `src/data.rs` | System readings and ending processes |
| `src/prayer.rs` | Prayer times and the Hijri calendar |
| `src/places.rs` | The built-in world city list and nearest-city lookup |
| `tools/make_cities.py` | Rebuilds `assets/cities.bin` from GeoNames downloads |
| `src/sys.rs` | Settings, install and uninstall, start at sign-in, app icons, public IP lookup |
| `packaging/` | Microsoft Store package: manifest, logos, `build-msix.ps1`, listing text and screenshots |
| `.github/workflows/release.yml` | Builds, releases and sends updates to the Store when a version tag is pushed |

### Releasing

Raise `version` in `Cargo.toml`, commit, then tag and push:

```powershell
git tag v0.7.0
git push origin v0.7.0
```

The workflow refreshes `assets/contributors.txt` from GitHub's public contributors list (shown at the bottom of the settings screen), tests and builds the program, makes a GitHub release with `SidebarDock.exe` and `SidebarDock.msix`, and submits the package to the Microsoft Store once the Store settings are filled in. Its header lists them.

To build the Store package by hand: `.\packaging\build-msix.ps1 -IdentityName <name> -Publisher <CN=...> -PublisherName <name>`, with the values from Partner Center's **Product identity** page.

## Known limits

- Built and tested on Windows 11. Windows 10 is untested.
- Drag a window over the pinned dock by hand and it slides behind it. Only maximised and snapped windows are kept clear.
- Frosted uses an undocumented Windows feature, so a future Windows update could change how it looks.
- Some apps that run as administrator can't be ended, because Sidebar Dock runs without those rights.

## License

Sidebar Dock is released under the [MIT License](LICENSE).

The bundled typeface is [Geist](https://github.com/vercel/geist-font), used under the [SIL Open Font License](assets/Geist-OFL.txt).

The city list is derived from [GeoNames](https://www.geonames.org) data, used under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See [assets/GeoNames-NOTICE.txt](assets/GeoNames-NOTICE.txt).
