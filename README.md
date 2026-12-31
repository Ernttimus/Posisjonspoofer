# Posisjonspoofer

Windows-program som simulerer GPS-posisjonen på din egen iPhone eller Android-telefon via USB. Ingen jailbreak, root eller ekstra app på telefonen.

**[Last ned programmet](https://github.com/Ernttimus/Posisjonspoofer/releases/latest)**. Windows kan advare om ukjent utgiver, fordi filen ikke er signert.

- Velg sted i kart eller satellittbilde, søk etter et sted, eller lim inn koordinater eller en Google Maps-lenke
- Bytt mellom telefonene når flere er koblet til
- Styr programmet fra telefonen over Wi-Fi (av til du slår det på)
- Ekte GPS kommer tilbake når du trykker **Ekte GPS** eller lukker programmet

## Krav

| | |
|---|---|
| PC | Windows 10 eller 11 med WebView2 (følger med Windows 11) |
| iPhone | iOS 17.4 eller nyere, utviklermodus på, og Apple-driveren som følger med iTunes |
| Android | Android 12 eller nyere, og USB-feilsøking på |

### Android

Last ned [SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools) fra Google. Lag en mappe som heter `android` ved siden av programmet, og legg disse filene i den:

```
iPhone-posisjon.exe
android\
    adb.exe
    AdbWinApi.dll
    AdbWinUsbApi.dll
```

### iPhone

Første gang, og etter at telefonen har startet på nytt, henter programmet Apples utviklerpakke fra [DeveloperDiskImage](https://github.com/doronz88/DeveloperDiskImage). Det kan ta noen minutter.

## Bygg selv

Krever [Rust](https://rustup.rs) med MSVC-verktøyene.

```
cd rust
cargo test
cargo build --release
```

Programmet havner i `rust\target\release\iPhone-posisjon.exe`.

## Personvern

- Stedssøk sendes til OpenStreetMap (Nominatim), og kartbilder hentes fra OpenStreetMap og Esri.
- Fjernkontrollen bruker en hemmelig lenke på lokalnettet uten kryptering. Alle som har lenken og er på samme nettverk, kan styre posisjonen. Ikke bruk den på åpne nettverk.

## Ansvarlig bruk

Bruk programmet bare på telefoner du eier eller har lov til å teste på. Noen apper og spill forbyr simulert posisjon i vilkårene sine.

## Takk til

[idevice](https://github.com/jkcoxson/idevice), [Leaflet](https://leafletjs.com) (se `rust/web/leaflet-LICENSE.txt`), [wry](https://github.com/tauri-apps/wry) og [OpenStreetMap](https://www.openstreetmap.org/copyright).
