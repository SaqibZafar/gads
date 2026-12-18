# Privacy policy for Sidebar Dock

Last updated: 18 December 2026 (version 0.6.0)

Sidebar Dock runs entirely on your PC. It has no accounts, no ads, no analytics and no telemetry. It never sends personal information to the developer or to anyone else. The only personal information it handles is your location, and only if you turn on location detection; it stays on your PC (see Location below).

## What it reads on your PC

To draw its meters, Sidebar Dock reads processor, memory, graphics, network, drive and running-app statistics from Windows. These figures are shown on screen and kept in memory only while the program runs. They are never saved or sent anywhere.

## Location

Prayer times depend on where you are. You choose how Sidebar Dock knows that:

Prayer times are off when Sidebar Dock is first installed, and no location is read while they're off.

- **The first time you turn prayer times on**, Sidebar Dock asks Windows for your location once. Windows shows its own permission prompt. If you allow it, your position is used and refreshed every few hours. If you refuse, Sidebar Dock uses New York City until you pick your own city, and it doesn't ask again.
- **Choose city**: you pick a country and city from a list built into the program. No location data is read.
- **Detect location**: Sidebar Dock asks Windows for your PC's position when you turn it on and then every few hours. You can withdraw permission at any time in Windows Settings > Privacy & security > Location, or by switching to Choose city.

Your position is used only on your PC, to calculate prayer times and to show the nearest city's name. It is saved in the settings file below so the times stay right after a restart. Sidebar Dock never sends your location to the developer or to anyone else, and never shares it with other users. Looking up the nearest city uses the built-in list, with no internet connection.

## What it stores

Your settings, such as the dock's position, colours, your chosen or detected location, and the prayer-time method, are saved in a small file on your PC: `%USERPROFILE%\.sidebardock\settings.ini`. It is never sent anywhere.

The file is kept when you uninstall, so reinstalling Sidebar Dock brings your settings back. To delete it, click **Reset settings** in the dock's settings before uninstalling, or delete the `.sidebardock` folder in your user folder.

## When it uses the internet

Sidebar Dock connects to the internet only when you click **Show public IP**. It then asks [api.ipify.org](https://www.ipify.org) for your public IP address and shows the answer. That service sees your IP address, as any website you visit does. Nothing else is sent.

Prayer times, and the city list, work on your PC with no internet connection.

## Third-party data

The built-in city list comes from [GeoNames](https://www.geonames.org), used under the Creative Commons Attribution 4.0 license. It is part of the program; Sidebar Dock does not contact GeoNames.

## Contact

Questions about this policy: open an issue at https://github.com/SaqibZafar/sidebar-dock/issues
