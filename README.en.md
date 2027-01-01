# Posisjonspoofer

[Norsk](README.md) | **English**

Windows program that simulates the GPS location of your own iPhone or Android phone over USB. No jailbreak, root or extra app on the phone.

**[Download Posisjonspoofer.zip](https://github.com/Ernttimus/Posisjonspoofer/releases/latest/download/Posisjonspoofer.zip)**

- Pick a place on a map or satellite image, search for a place, or paste coordinates or a Google Maps link
- Plan a route with several stops, and choose the speed or how long it should take
- Steer the location with a joystick or the arrow keys
- Save places you use often as favourites
- Simulate bad GPS: random jumps within an area, wrong place, and signal loss on Android
- Switch between phones when more than one is connected
- Control the program from your phone over Wi-Fi (off until you turn it on)
- Real GPS returns when you press **Real GPS** or close the program

The program is available in English and Norwegian. English is the default. To switch, press **Settings** at the top right.

## Requirements

| | |
|---|---|
| PC | Windows 10 or 11 with WebView2 (included in Windows 11) |
| iPhone | iOS 17.4 or later, and Apple's USB driver on the PC |
| Android | Android 12 or later |

### What are adb and the Apple driver?

The PC needs something in between to talk to the phone over USB:

| | Used for | Included? |
|---|---|---|
| `adb` | Android. Google's tool that sends the location to the phone. | Yes, in the `android` folder. Its open license allows sharing. |
| Apple's USB driver | iPhone. Lets Windows recognize and talk to the phone. | No. It belongs to Apple and must be installed once (see below). |

You only need the one for your phone.

## How to use it

### 1. Install

1. Download the zip file, right-click it and choose **Extract All**. Do not start the program from inside the zip file.
2. Open `Posisjonspoofer.exe`. The `android` folder must stay next to the program.
3. If Windows warns about an unknown publisher, that is because the file is not signed. Choose **More info** → **Run anyway** if you downloaded it from here.

### 2. Prepare the phone (first time only)

**iPhone**

1. Install Apple's USB driver on the PC. It cannot be included, because it belongs to Apple. Choose one of these:
   - Install iTunes from the Microsoft Store and open it once.
   - Without iTunes: open Terminal in Windows and run
     ```
     winget install --id Apple.AppleMobileDeviceSupport --source winget
     ```
2. Connect the iPhone to the PC with USB, unlock it and tap **Trust**.
3. Pick a place in the program and press **Set location**. If Developer Mode is off, the program makes the option visible on the phone.
4. Turn on **Settings → Privacy & Security → Developer Mode**. The phone restarts.

**Android**

1. Go to **Settings → About phone** and tap **Build number** seven times. On Samsung it is under **Software information**.
2. Turn on **USB debugging** under **Developer options**.
3. Connect the phone to the PC with USB and unlock it.
4. Check **Always allow from this computer**, and tap **Allow**.

### 3. Set a location

1. Wait until the phone appears in the status card. If more than one phone is connected, choose one from the list.
2. Find the place: click the map, search, or paste coordinates or a Google Maps link.
3. Press **Set location**. Keep the program open and the cable connected.
4. Press **Real GPS** when you are done, or close the program.

Press the star to save the place as a favourite. Press it again to delete the favourite. Favourites are stored on the PC and also show in the remote control.

The program controls one phone at a time. Press **Real GPS** before you switch.

### Plan a route

The **Route planner** tab has the selected place at the top and the route below.

1. Find a place, and press **Add to route**. Repeat for each stop. To draw instead, press the pencil and then click the map.
2. Press a stop in the list to move it up or down, or remove it. The phone moves in a straight line between the stops, so add more to follow a road.
3. Enter how many minutes it should take, or switch to **km/h** and enter the speed. The walk, cycle and drive buttons set 5, 18 and 50 km/h. You can change this along the way.
4. Choose **One way**, **There and back** or **Repeat**, and press **Start route**.

With at least three stops, you can press the chain. The stops then form a closed shape: three stops make a triangle, four a four-sided shape, and so on. The time is then for one round, and **Repeat** goes round after round.

You can pause along the way. When the route is done, the phone stays there until you press **Real GPS**. The step counter on the phone is not affected.

### Steer with the joystick

1. Set a location first, and choose the **Joystick** tab.
2. Enter the speed in km/h, or choose walk, cycle or drive.
3. Drag the stick the way you want to go, or use the arrow keys on the PC. Drag it just a little to go slower.

The phone stops when you let go. If the remote control loses contact, it stops after two seconds. Using the joystick during a route ends the route.

### Simulate bad GPS

Choose from the **GPS** menu on the map. It takes effect right away, also in the middle of a route, and goes back to **good** when you press **Real GPS**.

| Choice | What the phone gets | iPhone | Android |
|---|---|---|---|
| **Jumpy** | The location jumps to random places in an area around the right place, every 2 to 4 seconds. Choose a radius from 100 m to 10 km in the **Area** menu | Yes | Yes, with 50 m uncertainty |
| **Wrong place** | The location is 300–800 metres off, in the same direction all the time | Yes | Yes, with 500 m uncertainty |
| **Lost** | No new locations | No | Yes |

The blue dot on the map shows where the phone thinks it is. It is grey when the phone gets no location. On Android, apps may still show the last place they knew.

### Control it from your phone (optional)

Press **Settings → Remote control**, and scan the QR code with a phone on the same Wi-Fi. The PC program must stay open, and the phone that gets the new location must be connected with USB.

## If something does not work

| Problem | Try this |
|---|---|
| No phone connected | Unlock the phone, and try another cable or USB port. Some cables only charge. |
| The Apple driver does not respond | Install the driver (see above), or open iTunes. Reconnect the iPhone. |
| The android folder is missing | Extract the whole zip file, and keep the folder next to the program. |
| The Android phone does not respond | Turn on USB debugging. On Samsung, **Auto Blocker** can turn it off. If it is on, install the phone maker's USB driver. |
| Long wait on iPhone | The first time, and after the phone restarts, the program downloads Apple's developer image from [DeveloperDiskImage](https://github.com/doronz88/DeveloperDiskImage). This can take a few minutes. |
| The old place still shows after **Real GPS** | Wait a little, until the phone has found a real GPS signal. |

Turn off USB debugging when you are not using the program, and turn Auto Blocker back on if you turned it off.

## Uninstall

Press **Real GPS**, close the program and delete the folder you extracted. Also delete `%LOCALAPPDATA%\iPhone-posisjon`, which holds settings and downloaded files.

## Build it yourself

Requires [Rust](https://rustup.rs) with the MSVC tools.

```
cd rust
cargo test
cargo build --release
```

The program ends up in `rust\target\release\Posisjonspoofer.exe`. For Android you also need the `android` folder from the zip file, or `adb.exe` and the two `AdbWin*.dll` files from Google's [SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools).

## Privacy

- Place searches, and the coordinates of places you pick on the map (to show street names), are sent to OpenStreetMap (Nominatim), and map images come from OpenStreetMap and Esri.
- When an iPhone is prepared, a developer image is downloaded from GitHub, and the hardware ID (ECID) of the phone is sent to Apple for approval.
- The remote control uses a secret link on the local network without encryption. Anyone on the same network who has the link can control the location. Do not use it on open networks.

## Code signing policy

The program is not signed yet. See the [Code signing policy](CODE_SIGNING_POLICY.md) for how signing will work and which services the program contacts.

## License

The code is open source under the [MIT License](LICENSE).

## Responsible use

Only use the program on phones you own or have permission to test on. Some apps and games forbid simulated locations in their terms.

## Thanks to

[idevice](https://github.com/jkcoxson/idevice), [Leaflet](https://leafletjs.com) (see `rust/web/leaflet-LICENSE.txt`), [wry](https://github.com/tauri-apps/wry) and [OpenStreetMap](https://www.openstreetmap.org/copyright).

The zip file also contains `adb` from the Android Open Source Project, unmodified and under the Apache License 2.0. The license text is in `android/NOTICE.txt`.
