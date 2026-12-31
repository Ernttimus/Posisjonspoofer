"use strict";
/* Alt skrives på norsk i koden. Her står den engelske teksten. */
const ENGLISH = {
  "Søk etter sted, eller lim inn koordinater": "Search for a place, or paste coordinates",
  "Søk": "Search",
  "Fjernkontroll": "Remote control",
  "Satellitt": "Satellite",
  "Kart": "Map",
  "Kobler til …": "Connecting …",
  "Velg telefon": "Choose phone",
  "Sett posisjon": "Set location",
  "Ekte GPS": "Real GPS",
  "QR-kode til fjernkontrollen": "QR code for the remote control",
  "Koble iPhonen til samme Wi-Fi som PC-en.": "Connect the iPhone to the same Wi-Fi as the PC.",
  "Skann koden med Kamera, og åpne lenken i Safari.": "Scan the code with Camera, and open the link in Safari.",
  "Trykk Del → Legg til på Hjem-skjerm.": "Tap Share → Add to Home Screen.",
  "Spør Windows om nettverkstilgang, velger du Tillat for private nettverk. Alle på nettverket som har lenken, kan styre posisjonen. Ikke del den.":
    "If Windows asks about network access, choose Allow for private networks. Anyone on the network who has the link can control the location. Do not share it.",
  "Lenke": "Link",
  "Slå av": "Turn off",
  "Lukk": "Close",
  "Innstillinger": "Settings",
  "Språk": "Language",
  "© OpenStreetMap-bidragsytere": "© OpenStreetMap contributors",
  "Simulering: på": "Simulation: on",
  "Simulering: av": "Simulation: off",
  "Får ikke kontakt med PC-en": "Cannot reach the PC",
  "Sjekk at programmet er åpent og at du er på samme Wi-Fi.": "Check that the program is open and that you are on the same Wi-Fi.",
  "Noe gikk galt.": "Something went wrong.",
  "Fant ingen koordinater i lenken. Bruk den fulle lenken fra adressefeltet.": "Found no coordinates in the link. Use the full link from the address bar.",
  "Søker …": "Searching …",
  "Ingen treff. Prøv et annet navn, eller legg til by.": "No results. Try another name, or add a city.",
  "Søket feilet. Prøv igjen.": "The search failed. Try again.",

  "Lås opp iPhonen, trykk «Stol på», og prøv igjen.": "Unlock the iPhone, tap “Trust”, and try again.",
  "Lås opp iPhonen og prøv igjen.": "Unlock the iPhone and try again.",
  "iPhonen svarer ikke. Lås den opp, koble kabelen til på nytt og prøv igjen.": "The iPhone is not responding. Unlock it, reconnect the cable and try again.",
  "Fant ingen iPhone. Koble den til med USB og lås den opp.": "Found no iPhone. Connect it with USB and unlock it.",
  "Ingen telefon tilkoblet (av, eller kabelen er ute)": "No phone connected (off, or the cable is unplugged)",
  "Apple-driveren svarer ikke. Åpne iTunes eller installer driveren.": "The Apple driver is not responding. Open iTunes or install the driver.",
  "Slå på utviklermodus på iPhonen: Innstillinger → Personvern og sikkerhet → Utviklermodus. Telefonen starter på nytt. Prøv så igjen.":
    "Turn on Developer Mode on the iPhone: Settings → Privacy & Security → Developer Mode. The phone restarts. Then try again.",
  "Kobler til. Lås opp iPhonen …": "Connecting. Unlock the iPhone …",
  "Kobler til. Lås opp telefonen …": "Connecting. Unlock the phone …",
  "Denne versjonen krever iOS 17.4 eller nyere. Oppdater iPhonen.": "This version requires iOS 17.4 or later. Update the iPhone.",
  "Gjør klar iPhonen. Første gang kan ta noen minutter …": "Preparing the iPhone. The first time can take a few minutes …",
  "Kunne ikke laste ned utviklerpakken. Sjekk internett og prøv igjen.": "Could not download the developer image. Check the internet connection and try again.",
  "Telefonen brøt forbindelsen. Prøver igjen …": "The phone dropped the connection. Trying again …",
  "Mistet kontakten med iPhonen.": "Lost contact with the iPhone.",
  "Ekte GPS er tilbake.": "Real GPS is back.",
  "iPhone (lås opp og trykk «Stol på»)": "iPhone (unlock it and tap “Trust”)",
  "Android (lås opp og velg «Tillat alltid»)": "Android (unlock it and choose “Always allow”)",
  "Android-telefon": "Android phone",
  "Ser etter telefon …": "Looking for a phone …",
  "Søk eller trykk i kartet for å velge sted.": "Search or click the map to choose a place.",
  "Et øyeblikk …": "One moment …",

  "Fant ingen Android-telefon. Koble den til med USB og lås den opp.": "Found no Android phone. Connect it with USB and unlock it.",
  "Lås opp telefonen, velg «Tillat alltid» for USB-feilsøking, og prøv igjen.": "Unlock the phone, choose “Always allow” for USB debugging, and try again.",
  "Kunne ikke starte adb.": "Could not start adb.",
  "Programmet krever Android 12 eller nyere.": "The program requires Android 12 or later.",
  "Slå på Posisjon på telefonen, og prøv igjen.": "Turn on Location on the phone, and try again.",
  "Telefonen tillot ikke testposisjon. Sjekk at USB-feilsøking er på, og prøv igjen.": "The phone did not allow a test location. Check that USB debugging is on, and try again.",
  "Mistet kontakten med telefonen, eller en annen app for falsk GPS tok over.": "Lost contact with the phone, or another fake GPS app took over.",
  "Android: Mappen «android» mangler. Legg den ved siden av programmet, og åpne programmet på nytt.":
    "Android: The “android” folder is missing. Put it next to the program, and open the program again.",
  "Android: adb kunne ikke starte. Sjekk om antivirus blokkerer «android»-mappen, og åpne programmet på nytt.":
    "Android: adb could not start. Check whether antivirus is blocking the “android” folder, and open the program again.",
  "Android: Telefonen er koblet til, men svarer ikke. Slå på USB-feilsøking. Er den på, mangler PC-en trolig telefonens USB-driver.":
    "Android: The phone is connected but not responding. Turn on USB debugging. If it is on, the PC is probably missing the phone's USB driver.",

  "Fjernkontrollen kunne ikke starte. Er programmet åpent to ganger?": "The remote control could not start. Is the program open twice?",
  "Finnes ikke.": "Not found.",
  "For mye data.": "Too much data.",
  "Ugyldig posisjon.": "Invalid location.",
  "Trykk «Ekte GPS» før du bytter telefon.": "Press “Real GPS” before you switch phones.",
  "Ukjent telefon.": "Unknown phone.",
  "Ukjent språk.": "Unknown language.",
  "Programmet er opptatt. Prøv igjen om litt.": "The program is busy. Try again in a moment.",
  "Ugyldig søk.": "Invalid search.",
  "Søket feilet. Sjekk at PC-en har internett.": "The search failed. Check that the PC has internet access.",
};
/* Tekster der noe settes inn underveis. */
const PATTERNS = [
  [/^● (.*)$/s, (_, rest) => "● " + tr(rest)],
  [/^Tilkoblet: (.*)$/s, (_, name) => "Connected: " + tr(name)],
  [/^Simulerer (.*)\. La PC-programmet stå åpent\.$/, (_, place) => `Simulating ${place}. Keep the PC program open.`],
  [/^Noe gikk galt med iPhonen: (.*)$/s, (_, error) => "Something went wrong with the iPhone: " + error],
];

/* Vinduet husker valget i programmet, fjernkontrollen i nettleseren. Engelsk er standard. */
const root = document.documentElement;
let language = root.dataset.language || localStorage.getItem("language") || "en";

function tr(text) {
  if (language !== "en" || !text) return text;
  if (Object.hasOwn(ENGLISH, text)) return ENGLISH[text];
  for (const [pattern, translate] of PATTERNS) if (pattern.test(text)) return text.replace(pattern, translate);
  return text;
}

/* Husk den norske teksten på alt som står fast på siden, så språket kan byttes frem og tilbake. */
const fixed = [];
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
while (walker.nextNode()) {
  const node = walker.currentNode, text = node.data.trim();
  if (Object.hasOwn(ENGLISH, text)) fixed.push(value => { node.data = value; }, text);
}
for (const name of ["placeholder", "aria-label", "alt"]) {
  for (const element of document.querySelectorAll(`[${name}]`)) fixed.push(value => element.setAttribute(name, value), element.getAttribute(name));
}
function translatePage() {
  root.lang = language;
  for (let i = 0; i < fixed.length; i += 2) fixed[i](tr(fixed[i + 1]));
}
translatePage();
