# Microsoft Store listing for Sidebar Dock

Copy these into Partner Center for the first submission. Later updates reuse them.

## Properties

- **Category:** Utilities & tools (subcategory: none needed)
- **Personal information:** "Yes", this product accesses personal information (location, only when the user turns on Detect location; it stays on the PC).
- **Privacy policy URL:** https://github.com/SaqibZafar/sidebar-dock/blob/main/PRIVACY.md
- **Website:** https://github.com/SaqibZafar/sidebar-dock
- **Support contact:** https://github.com/SaqibZafar/sidebar-dock/issues
- **System requirements:** Windows 10 version 2004 or later, x64. Best on Windows 11.
- **Copyright and trademark info** (Store listing page): © 2026 M Saqib Zafar. Released under the MIT License.
- **Additional license terms:** leave empty (the Store's standard license terms apply).
- **Product declarations:** leave every box unticked.

## Pricing and availability

- **Price:** Free
- **Markets:** all
- **Visibility:** Public

## Age ratings (IARC questionnaire)

Choose the category **Utility, productivity, communication, or other**. Answer **No** to every question about violence, sexual content, gambling, user-to-user communication, sharing location and digital purchases. Expected result: suitable for all ages (for example PEGI 3, ESRB Everyone).

## Store listing (English)

**Product name:** Sidebar Dock

**Short description** (shows at the top):

A sidebar for prayer times and your PC's processor, memory, apps, network and drives, at the edge of your screen.

**Description:**

Sidebar Dock is a slim column at the edge of your screen that shows the time, prayer times and how your PC is doing, at a glance.

Prayer times
- Optional: prayer times are off until you turn them on, then shown at the top of the dock
- Works anywhere: choose your country and city from more than 34,000 cities worldwide, or let Windows detect your location
- Calculated on your PC, with no internet connection
- 5 madhabs: Hanafi, Shafi'i, Maliki, Hanbali and Jafari (Shia)
- 18 calculation methods, including Karachi, Muslim World League, ISNA, Egypt, Umm al-Qura, Diyanet, JAKIM, Tehran and Jafari
- Move any time up to 30 minutes earlier or later to match your mosque
- Hijri date, adjustable by a day or two
- Reminders 5 minutes before and at each azan, chosen prayer by prayer. They slide up with a soft chime and slide away after 5 seconds.
- Times are calculated, so compare them with your local mosque's timetable.

Your PC
- Processor load, speed and every thread
- Memory and graphics use, with graphics temperature
- Apps sorted by processor or memory use. End an app in two clicks; core Windows processes are protected.
- Network speed up and down, with your local and public IP
- Free space and read and write speed for every drive, with a warning when one is nearly full

Three ways to place it
- Pinned: reserves its strip of the screen, so maximised windows stop beside it
- On desktop: cards on your wallpaper, behind your windows
- Window: a floating panel you can drag anywhere

Make it yours
- Solid, frosted glass or clear background
- Colours for the time and the date, and an accent colour for charts and switches
- Six fonts, a 12- or 24-hour clock, and seconds if you want them
- Any screen, left or right edge
- Settings are kept if you reinstall

Starts when you sign in to Windows; you can turn this off in its settings.

Light on your PC: about 25 MB of memory and well under 1% of the processor. No accounts, no ads, no tracking. Free and open source under the MIT License.

**What's new in this version:** (paste the GitHub release notes)

**Product features** (up to 20, one per line):

- Prayer times for 5 madhabs and 18 calculation methods
- Azan reminders, chosen prayer by prayer
- Adjust each prayer time to match your mosque
- Prayer times for any city, or your detected location
- Hijri date
- Processor, memory and graphics meters
- App list with processor and memory use
- End an app in two clicks
- Network speed and IP address
- Drive space and activity
- Pinned, desktop or floating window
- Frosted glass or solid background
- Clock colours, accent colour and fonts
- 12- or 24-hour clock
- Starts with Windows

**Search terms** (up to 7): prayer times, azan, namaz, sidebar, system monitor, gadgets, desktop widgets

**Screenshots:** `packaging/store/screenshot-1.png` and `screenshot-2.png` (1920 × 1080).

**Store logo:** 300 × 300 from `packaging/Assets/Square44x44Logo.targetsize-256_altform-unplated.png`, or leave the package logos to be used.

## Notes for certification

Paste this into **Submission options > Notes for certification**:

> Sidebar Dock is a desktop sidebar written in Rust. It needs runFullTrust because it is a classic Win32 program: it reserves a screen edge with the appbar API, reads processor, memory, network and disk statistics, and lists running apps so the user can end one. Ending an app always asks for confirmation, and core Windows processes are protected. The app has no account or sign-in.
>
> Location: prayer times are off on first install, and no location is read while they're off. When the user first turns prayer times on (Settings > Sections > Prayer times), the app requests the Windows location capability (Windows.Devices.Geolocation) once, which shows the Windows consent prompt. If allowed, the position is used to calculate prayer times and refreshed every 3 hours. If refused, the app uses New York City and the user can pick any of about 34,000 built-in cities (GeoNames data) by country and city, offline. The position stays on the PC and is never transmitted or shared.
>
> Settings are stored in %USERPROFILE%\.sidebardock\settings.ini and kept after uninstall so a reinstall restores them; "Reset settings" in the app deletes them. This is stated in the privacy policy.
>
> Internet: used only when the user clicks "Show public IP", which calls api.ipify.org. Prayer times and the city list work offline.
>
> It starts at sign-in through the package's startup task, which the user can turn off in its settings. To test: launch it, open settings with the gear icon, turn on Settings > Sections > Prayer times (location prompt), try Prayer times > Choose city / Detect location, and click "Show a test notification".

**Restricted capability justification for runFullTrust:**

> Classic Win32 desktop app (Desktop Bridge). It needs full trust to reserve a screen edge, read system performance counters and list running apps.
