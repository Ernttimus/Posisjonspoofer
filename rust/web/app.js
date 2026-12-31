"use strict";
const $ = id => document.getElementById(id);
const ESRI = "https://server.arcgisonline.com/ArcGIS/rest/services/";
const PLACES = [["Oslo", 59.9139, 10.7522], ["Bergen", 60.3913, 5.3221], ["Trondheim", 63.4305, 10.3951], ["Tromsø", 69.6492, 18.9553],
  ["London", 51.5074, -0.1278], ["New York", 40.758, -73.9855], ["Tokyo", 35.6595, 139.7005]];
const isWindow = document.body.classList.contains("window");

L.Icon.Default.imagePath = "./";
const map = L.map("map", {zoomControl: isWindow}).setView([59.9139, 10.7522], 13);
map.attributionControl.setPrefix(false);
const osm = L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", {maxZoom: 19, attribution: tr("© OpenStreetMap-bidragsytere")}).addTo(map);
const satellite = L.layerGroup([
  L.tileLayer(ESRI + "World_Imagery/MapServer/tile/{z}/{y}/{x}", {maxZoom: 19, attribution: "Esri, Vantor, Earthstar Geographics, GIS User Community"}),
  L.tileLayer(ESRI + "Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}", {maxZoom: 19}),
]);
let marker = null, picked = null, busy = false, online = false, first = true;

function buttons() { $("set").disabled = !online || busy || !picked; $("reset").disabled = !online || busy; }
function say(element, state, text) { element.className = state; element.textContent = tr(text); }

/* Listen vises allerede ved én telefon, så linjen ikke hopper når den neste dukker opp. */
function phones(state) {
  const list = $("phone"), any = state.phones.some(([kind]) => kind === state.kind);
  list.hidden = !any;
  $("device").hidden = any;
  if (!any) return;
  const key = language + JSON.stringify(state.phones);
  if (list.dataset.key !== key) {
    list.replaceChildren(...state.phones.map(([kind, text]) => new Option(tr("● " + text), kind)));
    list.dataset.key = key;
  }
  list.disabled = busy || state.simulating;
  if (document.activeElement !== list) list.value = state.kind;
}

/* Vis stedet i kartet. Telefonen endres først med «Sett posisjon». */
function pick(lat, lon, zoom) {
  picked = {lat, lon: L.Util.wrapNum(lon, [-180, 180], true)};
  if (marker) marker.setLatLng([lat, lon]); else marker = L.marker([lat, lon]).addTo(map);
  if (zoom) map.setView([lat, lon], Math.max(map.getZoom(), zoom));
  buttons();
}

/* «59.91, 10.75», «59,91 10,75» eller en Google Maps-lenke. Gir null for vanlig tekst. */
function coordinates(text) {
  const n = "(-?\\d{1,3}(?:\\.\\d+)?)", c = "(-?\\d{1,3},\\d+)";
  const link = /^https?:/i.test(text.trim());
  const m = link ? text.match(new RegExp(`!3d${n}!4d${n}`)) || text.match(new RegExp(`[@=/]${n},\\+?${n}`))
    : text.match(new RegExp(`^\\s*\\(?${n}\\s*[,; ]\\s*${n}\\)?\\s*$`)) || text.match(new RegExp(`^\\s*${c}\\s*[,; ]\\s*${c}\\s*$`));
  if (!m) return null;
  const [lat, lon] = [m[1], m[2]].map(v => parseFloat(v.replace(",", ".")));
  return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? [lat, lon] : null;
}

async function call(path, body) {
  const options = {signal: AbortSignal.timeout(15000)};
  if (body) Object.assign(options, {method: "POST", body: JSON.stringify(body), headers: {"Content-Type": "application/json"}});
  const response = await fetch(path, options);
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || "Noe gikk galt.");
  return result;
}

async function refresh() {
  try {
    const state = await call("state");
    online = true;
    busy = state.status[0] === "busy";
    say($("device"), state.device[0], "● " + state.device[1]);
    phones(state);
    $("hint").hidden = !state.hint;
    $("hint").textContent = tr(state.hint || "");
    const on = state.simulating && state.device[0] !== "error";
    say($("sim"), on ? "active" : "", on ? "Simulering: på" : "Simulering: av");
    say($("status"), state.status[0], state.status[1]);
    if (first && state.target) pick(state.target[0], state.target[1], 14);
    first = false;
  } catch {
    online = false;
    $("phone").hidden = $("hint").hidden = true;
    $("device").hidden = false;
    say($("device"), "error", "● Får ikke kontakt med PC-en");
    say($("sim"), "", "");
    say($("status"), "", "Sjekk at programmet er åpent og at du er på samme Wi-Fi.");
  }
  buttons();
}

async function send(path, body) {
  busy = true;
  buttons();
  try { await call(path, body); } catch (error) {
    say($("status"), "error", error.message);
    await new Promise(done => setTimeout(done, 2000));
  }
  refresh();
}

function note(text) {
  const p = document.createElement("p");
  p.textContent = tr(text);
  $("hits").replaceChildren(p);
  $("hits").hidden = false;
}
function show(places, zoom) {
  $("hits").replaceChildren(...places.map(([name, lat, lon]) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = name;
    button.onclick = () => { $("hits").hidden = true; pick(lat, lon, zoom); };
    return button;
  }));
  $("hits").hidden = false;
}

async function search() {
  const text = $("q").value.trim();
  if (!text) return;
  const direct = coordinates(text);
  if (direct) { $("hits").hidden = true; $("q").blur(); return pick(direct[0], direct[1], 15); }
  if (/^https?:/i.test(text)) return note("Fant ingen koordinater i lenken. Bruk den fulle lenken fra adressefeltet.");
  $("q").blur();
  $("go").disabled = true;
  note("Søker …");
  const center = map.getCenter().wrap();
  try {
    const hits = await call("search?" + new URLSearchParams({q: text, lat: center.lat, lon: center.lng, language}));
    if (hits.length) show(hits, 16); else note("Ingen treff. Prøv et annet navn, eller legg til by.");
  } catch (error) { note(error.name === "Error" ? error.message : "Søket feilet. Prøv igjen."); }
  $("go").disabled = false;
}

map.on("click", event => { $("hits").hidden = true; pick(event.latlng.lat, event.latlng.lng); });
map.on("dragstart", () => { $("hits").hidden = true; });
$("form").onsubmit = event => { event.preventDefault(); search(); };
$("q").onfocus = () => { if (!$("q").value) show(PLACES, 12); };
document.addEventListener("keydown", event => { if (event.key === "Escape") $("hits").hidden = true; });
$("phone").onchange = () => { $("phone").blur(); send("device", $("phone").value); };
$("set").onclick = () => send("set", picked);
$("reset").onclick = () => send("reset", {});
$("view").onclick = () => {
  const on = map.hasLayer(satellite);
  map.removeLayer(on ? satellite : osm).addLayer(on ? osm : satellite);
  viewLabel();
};
function viewLabel() { $("view").textContent = tr(map.hasLayer(satellite) ? "Kart" : "Satellitt"); }

$("language").value = language;
$("gear").onclick = () => $("settings").showModal();
$("done").onclick = () => $("settings").close();
$("language").onchange = async () => {
  const credit = tr("© OpenStreetMap-bidragsytere");
  language = $("language").value;
  if (map.hasLayer(osm)) map.attributionControl.removeAttribution(credit).addAttribution(tr("© OpenStreetMap-bidragsytere"));
  osm.options.attribution = tr("© OpenStreetMap-bidragsytere");
  $("hits").hidden = true;
  translatePage();
  viewLabel();
  if (isWindow) { try { await call("language", language); } catch { /* Valget gjelder til programmet lukkes */ } }
  else localStorage.setItem("language", language);
  refresh();
};

if (isWindow) {
  $("remote").onclick = async () => {
    let result;
    try { result = await call("remote/on", {}); } catch (error) { result = {error: error.message}; }
    $("problem").hidden = !result.error;
    $("problem").textContent = tr(result.error || "");
    $("on").hidden = $("off").hidden = !!result.error;
    if (!result.error) { $("qr").src = "qr.svg?" + Date.now(); $("link").value = result.url; }
    $("panel").showModal();
  };
  $("off").onclick = async () => { try { await call("remote/off", {}); $("panel").close(); } catch { refresh(); } };
  $("close").onclick = () => $("panel").close();
}

(async function loop() {
  if (!document.hidden) await refresh();
  setTimeout(loop, 1000);
})();
