# Menu and map-source parity

Match the supplied SAS.Planet 230424.10358 screenshots more closely.

## Scope

- Keep the existing top-level menu order and reproduce the photographed View, Source, Maps, Layers, Placemarks, GPS, and Settings hierarchy.
- Use SAS.Planet shortcuts in labels and input handling while retaining existing alternate shortcuts.
- Show map and overlay sources in nested named submenus rather than flat headings.
- Load simple, deterministic HTTP(S) `.zmp` sources from the user's local SAS.Planet Maps catalogue.
- Compile only straight-line URL scripts. Skip HTTP callbacks, conditionals, random subdomains, geographic expressions, and other unsupported scripts instead of constructing invalid URLs.
- Prefer English names/groups, support `asLayer`, preserve literals and zoom offsets, and avoid duplicate source IDs.
- Configure the existing local `~/Chart Software/SasPlanet_GDAYII/SasPlanet/Maps` catalogue; do not copy the external 54 GB cache.

## Non-goals

- Implementing disabled original features merely to fill out the menus.
- Supporting dynamic Aqua Maps or NVCharts request scripts in this change.
- Changing the dedicated Navionics token flow.

## C-MAP terms caveat

- C-MAP's [Site Terms](https://xstore.c-map.com/terms-of-use) describe site
  contents and service-generated data as personal, non-commercial use and
  restrict copying, distribution, or other exploitation without permission.
- The [chart-data EULA](https://www.c-map.com/legal/terms-and-conditions-eula/)
  is a separate license and should not be conflated with the Chart Explorer
  viewer terms.
- The reviewed public terms do not establish permission for SAS.Planet batch
  tile downloads, persistent offline caching, or redistribution. Do not expand
  or promote those uses without explicit provider permission.
