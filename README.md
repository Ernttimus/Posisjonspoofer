# Posisjonspoofer

**Norsk** | [English](README.en.md)

Windows-program som simulerer GPS-posisjonen på din egen iPhone eller Android-telefon via USB. Ingen jailbreak, root eller ekstra app på telefonen.

**[Last ned Posisjonspoofer.zip](https://github.com/Ernttimus/Posisjonspoofer/releases/latest/download/Posisjonspoofer.zip)**

- Velg sted i kart eller satellittbilde, søk etter et sted, eller lim inn koordinater eller en Google Maps-lenke
- Planlegg en rute med flere stopp, og velg fart eller hvor lang tid den skal ta
- Styr posisjonen med joystick eller piltastene
- Lagre steder du bruker ofte, som favoritter
- Simuler dårlig GPS: tilfeldige hopp i et område, feil sted, og bortfall på Android
- Bytt mellom telefonene når flere er koblet til
- Styr programmet fra telefonen over Wi-Fi (av til du slår det på)
- Engelsk og norsk. Programmet starter på engelsk. Trykk **Settings** øverst til høyre og velg **Norsk** for å bytte
- Ekte GPS kommer tilbake når du trykker **Ekte GPS** eller lukker programmet

## Krav

| | |
|---|---|
| PC | Windows 10 eller 11 med WebView2 (følger med Windows 11) |
| iPhone | iOS 17.4 eller nyere, og Apples USB-driver på PC-en |
| Android | Android 12 eller nyere |

### Hva er adb og Apple-driveren?

PC-en trenger et mellomledd for å snakke med telefonen over USB:

| | Brukes til | Følger med? |
|---|---|---|
| `adb` | Android. Googles verktøy som sender posisjonen til telefonen. | Ja, i mappen `android`. Lisensen er åpen og tillater deling. |
| Apples USB-driver | iPhone. Lar Windows kjenne igjen og snakke med telefonen. | Nei. Den er Apples egen og må installeres én gang (se under). |

Du trenger bare det som gjelder din telefon.

## Slik bruker du programmet

### 1. Installer

1. Last ned zip-filen, høyreklikk på den og velg **Pakk ut alle**. Programmet må ikke startes inne fra zip-filen.
2. Åpne `Posisjonspoofer.exe`. Mappen `android` må ligge ved siden av programmet.
3. Advarer Windows om ukjent utgiver, er det fordi filen ikke er signert. Velg **Mer info** → **Kjør likevel** hvis du lastet den ned herfra.

### 2. Gjør telefonen klar (bare første gang)

**iPhone**

1. Installer Apples USB-driver på PC-en. Den kan ikke følge med programmet, fordi den er Apples egen. Velg én av disse:
   - Installer iTunes fra Microsoft Store, og åpne det én gang.
   - Uten iTunes: åpne Terminal i Windows og kjør
     ```
     winget install --id Apple.AppleMobileDeviceSupport --source winget
     ```
2. Koble iPhonen til PC-en med USB, lås den opp og trykk **Stol på**.
3. Velg et sted i programmet og trykk **Sett posisjon**. Er utviklermodus av, gjør programmet valget synlig på telefonen.
4. Slå på **Innstillinger → Personvern og sikkerhet → Utviklermodus**. Telefonen starter på nytt.

**Android**

1. Gå til **Innstillinger → Om telefonen** og trykk sju ganger på **Build-nummer**. På Samsung ligger det under **Programvareinformasjon**.
2. Slå på **USB-feilsøking** under **Utvikleralternativer**.
3. Koble telefonen til PC-en med USB og lås den opp.
4. Huk av **Tillat alltid fra denne datamaskinen**, og trykk **Tillat**.

### 3. Sett posisjon

1. Vent til telefonen vises i statuskortet. Er flere telefoner koblet til, velger du i listen.
2. Finn stedet: trykk i kartet, søk, eller lim inn koordinater eller en Google Maps-lenke.
3. Trykk **Sett posisjon**. La programmet være åpent og kabelen stå i.
4. Trykk **Ekte GPS** når du er ferdig, eller lukk programmet.

Trykk på stjernen for å lagre stedet som favoritt. Trykk på den igjen for å slette favoritten. Favorittene ligger på PC-en og vises også i fjernkontrollen.

Programmet styrer én telefon om gangen. Trykk **Ekte GPS** før du bytter.

### Lag en rute

Fanen **Ruteplanlegger** har valgt sted øverst og ruten under.

1. Finn et sted, og trykk **Legg til i rute**. Gjenta for hvert stopp. Går det fortere å tegne, trykk på blyanten og så rett i kartet.
2. Trykk på et stopp i listen for å flytte det opp eller ned, eller fjerne det. Telefonen går i rett linje mellom stoppene, så legg til flere for å følge en vei.
3. Skriv hvor mange minutter det skal ta, eller bytt til **km/t** og skriv farten. Knappene for gå, sykle og kjøre setter 5, 18 og 50 km/t. Du kan endre dette underveis.
4. Velg **Én vei**, **Frem og tilbake** eller **Gjenta**, og trykk **Start rute**.

Har ruten minst tre stopp, kan du trykke på kjeden. Da blir stoppene en lukket form: tre stopp gir en trekant, fire en firkant, og så videre. Tiden gjelder da én runde, og **Gjenta** går runde etter runde.

Du kan ta pause underveis. Når ruten er ferdig, blir telefonen stående der til du trykker **Ekte GPS**. Skrittelleren på telefonen påvirkes ikke.

### Styr med joystick

1. Sett en posisjon først, og velg fanen **Joystick**.
2. Skriv farten i km/t, eller velg gå, sykle eller kjøre.
3. Dra spaken dit du vil, eller bruk piltastene på PC-en. Drar du spaken bare litt, går det saktere.

Telefonen stopper når du slipper. Mister fjernkontrollen kontakten, stopper den etter to sekunder. Bruker du joysticken under en rute, avsluttes ruten.

### Simuler dårlig GPS

Velg i menyen **GPS** på kartet. Valget virker med en gang, også midt i en rute, og går tilbake til **god** når du trykker **Ekte GPS**.

| Valg | Hva telefonen får | iPhone | Android |
|---|---|---|---|
| **Hopper** | Posisjonen hopper til tilfeldige steder i et område rundt det riktige stedet, hvert 2. til 4. sekund. Velg radius fra 100 m til 10 km i menyen **Område** | Ja | Ja, med usikkerhet på 50 m |
| **Feil sted** | Posisjonen er 300–800 meter feil, i samme retning hele tiden | Ja | Ja, med usikkerhet på 500 m |
| **Borte** | Ingen nye posisjoner | Nei | Ja |

Den blå prikken i kartet viser hvor telefonen tror den er. Den er grå når telefonen ikke får noen posisjon. På Android kan apper fortsatt vise det siste stedet de kjente til.

### Styr fra telefonen (valgfritt)

Trykk **Innstillinger → Fjernkontroll**, og skann QR-koden med en telefon på samme Wi-Fi. PC-programmet må fortsatt være åpent, og telefonen som får ny posisjon, må være koblet til med USB.

## Hvis noe ikke virker

| Problem | Prøv dette |
|---|---|
| Ingen telefon tilkoblet | Lås opp telefonen, og prøv en annen kabel eller USB-port. Noen kabler lader bare. |
| Apple-driveren svarer ikke | Installer driveren (se over), eller åpne iTunes. Koble til iPhonen på nytt. |
| Mappen «android» mangler | Pakk ut hele zip-filen, og la mappen ligge ved siden av programmet. |
| Android-telefonen svarer ikke | Slå på USB-feilsøking. På Samsung kan **Automatisk blokkering** slå den av. Er den på, installer telefonprodusentens USB-driver. |
| Lang ventetid på iPhone | Første gang, og etter omstart av telefonen, henter programmet Apples utviklerpakke fra [DeveloperDiskImage](https://github.com/doronz88/DeveloperDiskImage). Det kan ta noen minutter. |
| Gammelt sted vises etter **Ekte GPS** | Vent litt, til telefonen har funnet ekte GPS-signal. |

Slå av USB-feilsøking når du ikke bruker programmet, og slå på Automatisk blokkering igjen hvis du slo den av.

## Avinstaller

Trykk **Ekte GPS**, lukk programmet og slett mappen du pakket ut. Slett også `%LOCALAPPDATA%\iPhone-posisjon`, der innstillinger og nedlastede filer ligger.

## Bygg selv

Krever [Rust](https://rustup.rs) med MSVC-verktøyene.

```
cd rust
cargo test
cargo build --release
```

Programmet havner i `rust\target\release\Posisjonspoofer.exe`. For Android trenger du også mappen `android` fra zip-filen, eller `adb.exe` og de to `AdbWin*.dll`-filene fra Googles [SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools).

## Personvern

- Stedssøk, og koordinatene til steder du velger i kartet (for å vise gatenavn), sendes til OpenStreetMap (Nominatim), og kartbilder hentes fra OpenStreetMap og Esri.
- Når en iPhone klargjøres, hentes en utviklerpakke fra GitHub, og telefonens maskinvare-ID (ECID) sendes til Apple for godkjenning.
- Fjernkontrollen bruker en hemmelig lenke på lokalnettet uten kryptering. Alle som har lenken og er på samme nettverk, kan styre posisjonen. Ikke bruk den på åpne nettverk.

## Code signing policy

Programmet er ikke signert ennå. Se [Code signing policy](CODE_SIGNING_POLICY.md) for hvordan signeringen skal foregå, og hvilke tjenester programmet kontakter.

## Lisens

Koden er åpen under [MIT-lisensen](LICENSE).

## Ansvarlig bruk

Bruk programmet bare på telefoner du eier eller har lov til å teste på. Noen apper og spill forbyr simulert posisjon i vilkårene sine.

## Takk til

[idevice](https://github.com/jkcoxson/idevice), [Leaflet](https://leafletjs.com) (se `rust/web/leaflet-LICENSE.txt`), [wry](https://github.com/tauri-apps/wry) og [OpenStreetMap](https://www.openstreetmap.org/copyright).

Zip-filen inneholder også `adb` fra Android Open Source Project, uendret og under Apache-lisensen 2.0. Lisensteksten ligger i `android/NOTICE.txt`.
