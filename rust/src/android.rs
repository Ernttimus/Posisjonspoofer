//! Android 12 og nyere, via Googles adb og telefonens innebygde testposisjon. Ingen app installeres.

use std::{
    net::TcpListener,
    path::PathBuf,
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::timeout,
};

use crate::signal::Fix;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SERVER: &str = "127.0.0.1:5037";
/// Satt når adb-tjenesten kjører. Spør vi før det, blir kommandoen hengende.
static READY: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);

/// USB-kjennetegn for Android-telefoner: Samsung, Google, Xiaomi, OnePlus, Oppo, Motorola og Sony.
const PHONES: [&str; 7] =
    ["VID_04E8&PID_68", "VID_18D1&PID_4E", "VID_2717&", "VID_2A70&", "VID_22D9&", "VID_22B8&", "VID_0FCE&"];

/// Kjører på telefonen. En Galaxy S20 fjerner av og til testposisjonen av seg selv (ukjent årsak), så hver
/// oppdatering sjekker at den er der, også når signalet er borte, og legger den inn igjen. Rydder opp selv når PC-en stopper, kabelen ryker eller det går 12 sekunder uten livstegn.
const SCRIPT: &str = r#"L="cmd location providers"; C=com.android.shell
[ "$(getprop ro.build.version.sdk)" -ge 31 ] || { echo GAMMEL; exit; }
[ "$(cmd location is-location-enabled)" = true ] || { echo STED_AV; exit; }
clean(){ trap "" HUP PIPE; for p in gps network fused; do $L remove-test-provider $p; done; appops set $C android:mock_location default; }
trap clean EXIT; trap "exit 1" HUP INT TERM PIPE
appops set $C android:mock_location allow || exit 1
add(){ $L add-test-provider $1 --supportsAltitude --supportsSpeed --supportsBearing && $L set-test-provider-enabled $1 true; }
put(){ if [ "$x" = - ]; then $L set-test-provider-enabled $1 true; else $L set-test-provider-location $1 --location $x --accuracy $a; fi; }
for p in gps network fused; do add $p || exit 1; done
echo KLAR
while read -r -t 12 x a; do for p in gps network fused; do put $p || { add $p && put $p; } || exit 1; done; echo OK; done"#;

/// adb ligger i mappen «android» ved siden av programmet.
fn adb() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?.parent()?.join("android").join("adb.exe");
    path.is_file().then_some(path)
}

fn command(arguments: &[&str]) -> Option<Command> {
    let mut command = Command::new(adb()?);
    command.args(arguments).creation_flags(CREATE_NO_WINDOW).kill_on_drop(true);
    Some(command)
}

async fn output(arguments: &[&str]) -> Option<String> {
    let work = command(arguments)?.stdin(Stdio::null()).output();
    let output = timeout(Duration::from_secs(5), work).await.ok()?.ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Start adb i bakgrunnen. Gir `true` hvis det var vi som startet den.
pub async fn start_server() -> bool {
    if TcpListener::bind(SERVER).is_err() {
        READY.store(true, Ordering::Relaxed); // porten er opptatt, så adb kjører allerede
        return false;
    }
    let Some(mut command) = command(&["start-server"]) else { return false };
    // Tjenesten arver utdata, så vi venter på selve kommandoen og ikke på at strømmen lukkes
    let command = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let started = matches!(timeout(Duration::from_secs(10), command.status()).await, Ok(Ok(status)) if status.success());
    READY.store(started, Ordering::Relaxed);
    FAILED.store(!started, Ordering::Relaxed);
    started
}

pub async fn stop_server() {
    output(&["kill-server"]).await;
}

/// Alle USB-enheter som er koblet til nå, også de som mangler driver.
fn usb_devices() -> Vec<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CM_Get_Device_ID_List_SizeW,
        CM_Get_Device_ID_ListW, CR_SUCCESS,
    };
    let filter: Vec<u16> = "USB\0".encode_utf16().collect();
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut length = 0;
    // SAFETY: filteret er nullterminert, og bufferen er så lang som Windows ber om
    let buffer = unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut length, filter.as_ptr(), flags) != CR_SUCCESS {
            return Vec::new();
        }
        let mut buffer = vec![0u16; length as usize];
        if CM_Get_Device_ID_ListW(filter.as_ptr(), buffer.as_mut_ptr(), length, flags) != CR_SUCCESS {
            return Vec::new();
        }
        buffer
    };
    buffer.split(|c| *c == 0).filter(|id| !id.is_empty()).map(String::from_utf16_lossy).collect()
}

fn is_phone(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    PHONES.iter().any(|phone| id.contains(phone))
}

pub fn phone_on_usb() -> bool {
    usb_devices().iter().any(|id| is_phone(id))
}

/// Hvorfor vi ikke finner en Android-telefon. Sier ingenting til dem som bare bruker iPhone.
pub fn hint(on_usb: bool, other_phone: bool) -> Option<&'static str> {
    explain(adb().is_some(), FAILED.load(Ordering::Relaxed), READY.load(Ordering::Relaxed), on_usb, other_phone)
}

fn explain(has_adb: bool, failed: bool, ready: bool, on_usb: bool, other_phone: bool) -> Option<&'static str> {
    let relevant = on_usb || !other_phone;
    if !has_adb {
        relevant.then_some("Android: Mappen «android» mangler. Legg den ved siden av programmet, og åpne programmet på nytt.")
    } else if failed {
        relevant.then_some("Android: adb kunne ikke starte. Sjekk om antivirus blokkerer «android»-mappen, og åpne programmet på nytt.")
    } else {
        (ready && on_usb).then_some(
            "Android: Telefonen er koblet til, men svarer ikke. Slå på USB-feilsøking. Er den på, mangler PC-en trolig telefonens USB-driver.",
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct Device {
    pub serial: String,
    pub ready: bool,
}

fn parse_devices(text: &str) -> Option<Device> {
    let devices: Vec<Device> = text
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (serial, state) = (words.next()?, words.next()?);
            matches!(state, "device" | "unauthorized" | "authorizing")
                .then(|| Device { serial: serial.into(), ready: state == "device" })
        })
        .collect();
    let ready = devices.iter().position(|device| device.ready).unwrap_or(0);
    devices.into_iter().nth(ready)
}

pub async fn device() -> Option<Device> {
    if !READY.load(Ordering::Relaxed) {
        return None;
    }
    parse_devices(&output(&["devices"]).await?)
}

/// Navn og Android-versjon. Bare lesing.
pub async fn describe(serial: &str) -> Option<String> {
    let script = "settings get global device_name; getprop ro.product.model; getprop ro.build.version.release";
    let text = output(&["-s", serial, "shell", script]).await?;
    let mut lines = text.lines().map(str::trim);
    let (name, model, version) = (lines.next()?, lines.next()?, lines.next()?);
    Some(format!("{} (Android {version})", if name.is_empty() || name == "null" { model } else { name }))
}

fn line(fix: Option<Fix>) -> String {
    fix.map_or_else(|| "-\n".into(), |Fix { place: (lat, lon), accuracy }| format!("{lat:.7},{lon:.7} {accuracy:.0}\n"))
}

pub struct Session {
    child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
}

impl Session {
    pub async fn open() -> Result<Self, String> {
        let device = device().await.ok_or("Fant ingen Android-telefon. Koble den til med USB og lås den opp.")?;
        if !device.ready {
            return Err("Lås opp telefonen, velg «Tillat alltid» for USB-feilsøking, og prøv igjen.".into());
        }
        let failed = || "Kunne ikke starte adb.".to_owned();
        let mut child = command(&["-s", &device.serial, "shell", "-T", SCRIPT])
            .ok_or_else(failed)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| failed())?;
        let input = child.stdin.take().ok_or_else(failed)?;
        let output = BufReader::new(child.stdout.take().ok_or_else(failed)?).lines();
        let mut session = Self { child, input, output };
        match session.answer().await.as_deref() {
            Some("KLAR") => Ok(session),
            Some("GAMMEL") => Err("Programmet krever Android 12 eller nyere.".into()),
            Some("STED_AV") => Err("Slå på Posisjon på telefonen, og prøv igjen.".into()),
            _ => Err("Telefonen tillot ikke testposisjon. Sjekk at USB-feilsøking er på, og prøv igjen.".into()),
        }
    }

    async fn answer(&mut self) -> Option<String> {
        let line = timeout(Duration::from_secs(10), self.output.next_line()).await.ok()?.ok()??;
        Some(line.trim().to_owned())
    }

    /// Uten posisjon får telefonen bare et livstegn. Testposisjonen er fortsatt på, så ekte GPS slipper ikke til.
    pub async fn set(&mut self, fix: Option<Fix>) -> Result<(), String> {
        let sent = self.input.write_all(line(fix).as_bytes()).await.is_ok();
        if sent && self.answer().await.as_deref() == Some("OK") {
            return Ok(());
        }
        Err("Mistet kontakten med telefonen, eller en annen app for falsk GPS tok over.".into())
    }

    /// Avslutt og vent til telefonen har ryddet opp.
    pub async fn close(self) {
        let Self { mut child, input, .. } = self;
        drop(input);
        let _ = timeout(Duration::from_secs(4), child.wait()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_only_when_it_helps() {
        let text = |a, f, r, u, o| explain(a, f, r, u, o).unwrap_or("");
        assert!(text(false, false, false, false, false).contains("mangler"));
        assert!(text(false, false, false, true, true).contains("mangler"));
        assert_eq!(text(false, false, false, false, true), "", "bare iPhone");
        assert!(text(true, true, false, true, false).contains("antivirus"));
        assert_eq!(text(true, false, false, true, false), "", "adb starter fortsatt");
        assert!(text(true, false, true, true, false).contains("USB-feilsøking"));
        assert_eq!(text(true, false, true, false, false), "");
    }

    #[test]
    fn writes_what_the_script_reads() {
        assert_eq!(line(Some(Fix { place: (59.5, -10.25), accuracy: 50.0 })), "59.5000000,-10.2500000 50\n");
        assert_eq!(line(None), "-\n");
    }

    #[test]
    fn recognises_phones_on_usb() {
        assert!(is_phone(r"USB\VID_04E8&PID_6860\RF000"));
        assert!(!is_phone(r"USB\VID_04E8&PID_61F5\S000"), "Samsung-disk");
        assert!(!is_phone(r"USB\VID_05AC&PID_12A8\000"), "iPhone");
    }

    #[test]
    #[ignore = "krever en PC med USB-enheter: cargo test -- --ignored"]
    fn lists_usb_devices() {
        assert!(!usb_devices().is_empty());
    }

    #[test]
    fn prefers_a_phone_that_is_ready() {
        let list = "List of devices attached\nAAA\tunauthorized\nBBB\tdevice\nCCC\toffline\n\n";
        assert_eq!(parse_devices(list), Some(Device { serial: "BBB".into(), ready: true }));
        assert_eq!(parse_devices("List of devices attached\nAAA\tunauthorized\n"), Some(Device { serial: "AAA".into(), ready: false }));
        assert_eq!(parse_devices("List of devices attached\nCCC\toffline\n\n"), None);
        assert_eq!(parse_devices(""), None);
    }
}
