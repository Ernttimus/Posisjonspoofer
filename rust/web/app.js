"use strict";
const $ = id => document.getElementById(id);
const ESRI = "https://server.arcgisonline.com/ArcGIS/rest/services/";
const PLACES = [["Oslo", 59.9139, 10.7522], ["Bergen", 60.3913, 5.3221], ["Trondheim", 63.4305, 10.3951], ["Tromsø", 69.6492, 18.9553],
  ["London", 51.5074, -0.1278], ["New York", 40.758, -73.9855], ["Tokyo", 35.6595, 139.7005]];
const isWindow = document.body.classList.contains("window");

L.Icon.Default.imagePath = "./";
const map = L.map("map", {zoomControl: isWindow}).setView([59.9139, 10.7522], 13);
map.attributionControl.setPrefix(false);
const osm = L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", {maxZoom: 19, className: "night", attribution: tr("© OpenStreetMap-bidragsytere")}).addTo(map);
const satellite = L.layerGroup([
  L.tileLayer(ESRI + "World_Imagery/MapServer/tile/{z}/{y}/{x}", {maxZoom: 19, attribution: "Esri, Vantor, Earthstar Geographics, GIS User Community"}),
  L.tileLayer(ESRI + "Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}", {maxZoom: 19}),
]);
new ResizeObserver(() => map.invalidateSize({pan: false})).observe($("map"));
let marker = null, picked = null, busy = false, online = false, first = true, simulating = false, label = "";

function buttons() {
  $("set").disabled = !online || busy || !picked;
  $("reset").disabled = $("pause").disabled = !online || busy;
  $("start").disabled = !online || busy || length(route()) < 1 || !timed();
  $("stick").className = online && simulating ? "" : "off";
  $("tip").textContent = tr(simulating ? "Dra spaken dit du vil gå." : "Sett en posisjon først.");
  $("save").disabled = !online || !here();
  $("add").disabled = !online || !here() || !!walking || way.length >= MAX_POINTS || (current >= 0 && current === way.length - 1);
  const spot = here(), saved = favorite();
  $("save").className = saved ? "round on" : "round";
  $("save").ariaLabel = $("save").title = tr(saved ? "Slett favoritt" : "Lagre sted");
  $("spot").textContent = saved ? saved.name : spot ? label || tr(current >= 0 ? `Stopp ${current + 1}` : "Punkt i kartet") : tr("Ikke valgt");
  $("coords").textContent = spot ? `${spot.lat.toFixed(5)}, ${spot.lon.toFixed(5)}` : "";
  for (const button of $("favorites").querySelectorAll("button")) button.className = favorites[button.dataset.index] === saved ? "on" : "";
  for (const button of document.querySelectorAll("[data-speed]")) {
    const field = button.closest("#driver") ? $("speed") : $("unit").value === "speed" ? $("minutes") : null;
    button.className = field && field.valueAsNumber === Number(button.dataset.speed) ? "on" : "";
  }
}
const caption = (id, text) => { $(id).querySelector("span").textContent = tr(text); };
const icon = name => { const svg = document.querySelector("#i-" + name).ownerDocument.createElementNS("http://www.w3.org/2000/svg", "svg"); svg.setAttribute("class", "icon"); svg.innerHTML = `<use href="#i-${name}"/>`; return svg; };
function say(element, state, text) { element.className = state; element.textContent = tr(text); }

/* Listen vises allerede ved én telefon, så linjen ikke hopper når den neste dukker opp. */
function phones(state) {
  const list = $("phone"), any = state.phones.some(([kind]) => kind === state.kind);
  list.hidden = !any;
  $("device").hidden = any;
  if (!any) return;
  const key = language + JSON.stringify(state.phones);
  if (list.dataset.key !== key) {
    list.replaceChildren(...state.phones.map(([kind, text]) => new Option(tr(text), kind)));
    list.dataset.key = key;
  }
  list.disabled = busy || state.simulating;
  if (document.activeElement !== list) list.value = state.kind;
}

/* Ruteplanlegger. «way» er stoppene brukeren har lagt til, «current» er stoppet som er valgt i listen (-1 er ingen),
   og «walking» er ruten telefonen går nå. Er «drawing» på, blir hvert trykk i kartet et nytt stopp. */
let favorites = [], target = null;
const MAX_POINTS = 200;
let way = [], current = -1, drawing = false, joined = false, walking = null;
const closed = () => joined && way.length > 2;
const route = () => closed() ? [...way, way[0]] : way;
const chosen = name => document.querySelector(`input[name=${name}]:checked`).value;
const near = (a, b) => Math.abs(a.lat - b.lat) < 1e-6 && Math.abs(a.lon - b.lon) < 1e-6;
const inStick = () => chosen("mode") === "stick";
const line = L.polyline([], {color: "#0a5fd0", weight: 5, opacity: .8, interactive: false}).addTo(map);
const ends = L.layerGroup().addTo(map);
const dot = L.circleMarker([0, 0], {radius: 9, color: "#fff", weight: 3, fillColor: "#0a84ff", fillOpacity: 1, interactive: false});
const zone = L.circle([0, 0], {radius: 1, color: "#e8710a", weight: 2, dashArray: "6 6", fillOpacity: .1, interactive: false}); // her hopper posisjonen
const circle = L.circle([0, 0], {radius: 1, color: "#0a84ff", weight: 1, fillOpacity: .15, interactive: false});
const length = points => points.slice(1).reduce((sum, point, i) => sum + map.distance(points[i], point), 0);

/* Brukeren velger tid eller fart, og vi regner ut den andre. Er en rute i gang, gjelder det den. */
const track = () => !walking ? route() : walking.closed ? [...walking.points, walking.points[0]] : walking.points;
const other = () => length(track()) / 1000 * 60 / $("minutes").valueAsNumber; // km/t fra minutter, og omvendt
const minutes = () => $("unit").value === "speed" ? other() : $("minutes").valueAsNumber;
const timed = () => minutes() >= .01 && minutes() <= 1440;
function clock(value) { const seconds = Math.round(value * 60); return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0") + " min"; }
function pace() { if (walking && timed()) send("pace", {minutes: minutes()}); }

/* Nummererte punkter. Er de koblet sammen, blir det en form. Et trykk på punkt 1 kobler også sammen. */
function drawWay(points, ring) {
  line.setLatLngs(ring ? [...points, points[0]] : points).setStyle({fill: ring, fillOpacity: .15});
  ends.clearLayers();
  points.forEach((point, i) => {
    const mark = !walking && i === current ? " chosen" : "";
    const kind = i === 0 ? " first" : i === points.length - 1 && !ring ? " last" : "";
    const connects = i === 0 && drawing && !walking && !ring && points.length > 2;
    const number = L.marker(point, {icon: L.divIcon({className: "number" + kind + mark, html: String(i + 1), iconSize: [26, 26]}), interactive: !walking, keyboard: false, zIndexOffset: -i});
    number.on("click", () => { if (connects) { joined = true; render(); } else select(i); });
    ends.addLayer(number);
  });
}
/* Stoppene som en liste. Mens en rute går, viser listen den. */
function listStops() {
  const points = walking ? walking.points.map(([lat, lon]) => way.find(stop => near(stop, {lat, lon})) || {lat, lon, name: ""}) : way;
  const list = $("stops"), key = language + !!walking + JSON.stringify(points), focused = list.contains(document.activeElement) && document.activeElement;
  if (list.dataset.key !== key) {
    list.dataset.key = key;
    list.after($("order"));
    list.replaceChildren(...points.map((stop, i) => {
      const row = document.createElement("li"), button = document.createElement("button"), number = document.createElement("i"), name = document.createElement("b"), place = document.createElement("small");
      button.type = "button";
      button.disabled = !!walking;
      number.textContent = i + 1;
      name.textContent = stop.name || tr(`Stopp ${i + 1}`);
      place.textContent = `${stop.lat.toFixed(5)}, ${stop.lon.toFixed(5)}`;
      button.append(number, name, place);
      button.onclick = () => { select(i); map.panTo(stop); };
      row.append(button);
      return row;
    }));
  }
  list.hidden = !points.length;
  [...list.children].forEach((row, i) => { row.className = !walking && i === current ? "on" : ""; });
  const row = list.children[current], order = $("order");
  order.hidden = !row || !!walking; // knappene står på stoppet som er valgt
  if (row && !walking) {
    list.scrollTop = Math.min(row.offsetTop, Math.max(list.scrollTop, row.offsetTop + row.offsetHeight - list.clientHeight));
    $("up").disabled = current < 1;
    $("down").disabled = current >= way.length - 1;
    if (order.parentElement !== row) row.append(order);
    if (focused) { focused.focus({preventScroll: true}); if (document.activeElement !== focused) row.firstChild.focus({preventScroll: true}); }
  }
}
/* Gatenavn for steder uten navn, ett om gangen. Tegnes det fort, får resten bare nummer. */
const streets = new Map(), waiting = [];
let asking = false;
const spotKey = ({lat, lon}) => language + lat.toFixed(5) + "," + lon.toFixed(5);
function nameStreet(spot) {
  const key = spotKey(spot);
  if (streets.has(key)) return useStreet(spot, streets.get(key));
  if (waiting.length < 10 && !waiting.some(other => spotKey(other) === key)) waiting.push({lat: spot.lat, lon: spot.lon});
  askStreets();
}
function useStreet(spot, name) {
  if (!name) return;
  for (const stop of way) if (!stop.name && near(stop, spot)) stop.name = name;
  if (!label && picked && near(picked, spot)) label = name;
  render();
}
async function askStreets() {
  if (asking) return;
  asking = true;
  while (waiting.length) {
    const spot = waiting[0], key = spotKey(spot);
    try {
      const name = await call("street?" + new URLSearchParams({lat: spot.lat, lon: spot.lon, language}));
      streets.set(key, name);
      waiting.shift();
      useStreet(spot, name);
    } catch { waiting.shift(); /* Uten nett vises bare koordinatene */ }
  }
  asking = false;
}
function select(i) {
  current = i;
  picked = {lat: way[i].lat, lon: way[i].lon};
  label = way[i].name;
  render();
}
function addStop(lat, lon, name) {
  if (walking || way.length >= MAX_POINTS) return;
  way.push({lat, lon: L.Util.wrapNum(lon, [-180, 180], true), name});
  select(way.length - 1);
  if (!name) nameStreet(way[current]);
}
function move(step) {
  [way[current], way[current + step]] = [way[current + step], way[current]];
  select(current + step);
}

/* Vis det som hører til fanen: ruteplanlegger eller joystick. */
function render() {
  const plan = !inStick();
  $("planner").hidden = !plan;
  document.body.classList.toggle("steer", !plan);
  $("drawing").hidden = $("trip").hidden = !!walking;
  $("add").hidden = !plan;
  listStops();
  $("driver").hidden = $("stick").hidden = !inStick();
  if (inStick()) map.keyboard.disable(); else map.keyboard.enable();
  $("start").hidden = !plan || !!walking;
  $("pause").hidden = !walking;
  const ring = closed();
  if (walking) drawWay(walking.points, walking.closed); else drawWay(plan ? way : [], plan && ring);
  if (marker) { if (picked && (current < 0 || !plan)) marker.setLatLng(picked).addTo(map); else marker.remove(); }
  $("draw").className = drawing ? "round on" : "round";
  $("map").classList.toggle("drawing", drawing && plan && !walking);
  if (walking) {
    caption("pause", walking.paused ? "Fortsett" : "Pause");
    $("pause").querySelector("use").setAttribute("href", walking.paused ? "#i-play" : "#i-pause");
  }
  $("join").disabled = way.length < 3;
  $("join").className = ring ? "round on" : "round";
  $("join").ariaLabel = $("join").title = tr(ring ? "Koble fra" : "Koble sammen");
  $("per").textContent = tr(ring ? "min/runde" : chosen("trip") === "once" ? "minutter" : "min én vei");
  $("single").textContent = tr(ring ? "Én runde" : "Én vei");
  const back = document.querySelector("input[name=trip][value=return]");
  back.parentElement.hidden = ring;
  if (ring && back.checked) document.querySelector("input[name=trip][value=once]").checked = true;
  const shape = {3: "Trekant", 4: "Firkant"}[way.length] || way.length + "-kant";
  const meters = length(track()), time = $("unit").value === "speed" ? meters / 1000 * 60 / $("minutes").valueAsNumber : minutes(), speed = meters / 1000 / (time / 60);
  const far = meters < 1000 ? Math.round(meters) + " m" : (meters / 1000).toFixed(2) + " km";
  const ready = meters >= 1 && time > 0 && isFinite(time);
  $("way").textContent = tr(walking ? "Ruten er i gang" : drawing && way.length < 2 ? "Trykk i kartet for å legge til stopp."
    : !way.length ? "Velg et sted og legg det til, eller tegn i kartet." : way.length < 2 ? "Legg til minst ett stopp til." : ring ? shape : `${way.length} stopp`);
  $("motion").hidden = meters < 1;
  $("planner").className = ready ? "card ready" : "card";
  $("far").textContent = meters >= 1 ? far : "–";
  $("pace").textContent = ready ? tr(`${speed.toFixed(1)} km/t`) : "–";
  $("took").textContent = ready ? clock(time) : "–";
  $("clear").disabled = !way.length;
  buttons();
}

/* Følg ruten som er i gang, også når den ble startet fra en annen enhet. */
function tour(state) {
  const before = walking;
  walking = state.walk;
  if (walking && !before) document.querySelector("input[name=mode][value=plan]").checked = true;
  if (!walking && before && state.simulating && !inStick()) label = "", pick(state.target[0], state.target[1]);
  if (JSON.stringify(before) !== JSON.stringify(walking)) render();
}

/* Den blå prikken er det telefonen tror. Grå betyr at den ikke får noen posisjon. */
function signal(state) {
  const list = $("signal"), bad = state.signal !== "good", android = state.kind === "android";
  if (document.activeElement !== list) list.value = state.signal;
  list.className = bad ? "busy" : "";
  list.lastElementChild.disabled = list.lastElementChild.hidden = !android;
  const area = $("area"), jumpy = state.signal === "jumpy", center = state.simulating ? state.target : picked;
  area.hidden = !jumpy;
  if (document.activeElement !== area) area.value = state.radius;
  if (jumpy && center) zone.setLatLng(center).setRadius(state.radius).addTo(map); else zone.remove();
  if (!state.simulating || !(walking || bad || inStick())) { dot.remove(); circle.remove(); return; }
  if (state.seen) dot.setLatLng(state.seen.place); else if (!map.hasLayer(dot)) dot.setLatLng(state.target);
  dot.setStyle({fillColor: state.seen ? "#2b6be6" : "#8e8e93"}).addTo(map);
  if (android && bad && !jumpy && state.seen) circle.setLatLng(state.seen.place).setRadius(state.seen.accuracy).addTo(map); else circle.remove();
}

/* Vis stedet i kartet. Telefonen endres først med «Sett posisjon». */
function pick(lat, lon, zoom) {
  picked = {lat, lon: L.Util.wrapNum(lon, [-180, 180], true)};
  current = way.findIndex(stop => near(stop, picked));
  if (!marker) marker = L.marker([lat, lon]);
  if (zoom) map.setView([lat, lon], Math.max(map.getZoom(), zoom));
  target = null;
  render();
  if (!label && !favorite()) nameStreet(picked);
}

/* Favoritter ligger på PC-en, så vinduet og fjernkontrollen har de samme. */
const here = () => picked || target;
const favorite = () => here() && favorites.find(f => near(f, here()));
function listFavorites(list) {
  favorites = list;
  const rows = list.map((f, i) => {
    const button = document.createElement("button"), name = document.createElement("span");
    button.type = "button";
    button.dataset.index = i;
    name.textContent = f.name;
    button.append(icon("star"), name);
    button.onclick = () => { label = f.name; pick(f.lat, f.lon, 15); };
    return button;
  });
  $("favorites").hidden = !rows.length;
  $("favorites").replaceChildren(...rows);
  buttons();
}
async function loadFavorites() { try {
    const list = await call("favorites");
    if (first || JSON.stringify(list) !== JSON.stringify(favorites)) listFavorites(list);
  } catch { /* Prøves igjen */ } }
async function keep() {
  try {
    listFavorites(await call("favorites/add", {name: $("name").value, ...here()}));
    $("naming").close();
  } catch (error) { $("trouble").textContent = tr(error.message); $("trouble").hidden = false; }
}

/* Joystick. «pull» er hvor langt spaken er dratt mot øst og nord, fra -1 til 1. */
let pull = [0, 0], steering = false;
const keys = new Set();
const ARROWS = {ArrowUp: [0, 1], ArrowDown: [0, -1], ArrowLeft: [-1, 0], ArrowRight: [1, 0]};
function drag(x, y) {
  const size = Math.max(1, Math.hypot(x, y));
  pull = [x / size, y / size];
  $("knob").style.transform = `translate(${pull[0] * 40}px, ${-pull[1] * 40}px)`;
  if (pull[0] || pull[1]) steer();
}
async function steer() {
  if (steering || !simulating || !online) return;
  steering = true;
  picked = null;
  label = ""; // nå er telefonen et annet sted enn nålen
  current = -1;
  render();
  for (let round = 0, moving = true; moving; round++) {
    const speed = Math.min(1000, Math.max(0, $("speed").valueAsNumber || 0)) / 3.6;
    moving = !!(pull[0] || pull[1]);
    try { await call("steer", {north: pull[1] * speed, east: pull[0] * speed}); } catch (error) {
      headline("error", "Feil", error.message);
      break; // telefonen stopper selv etter to sekunder
    }
    if (round % 3 === 2) await refresh();
    await new Promise(done => setTimeout(done, 150));
  }
  steering = false;
  refresh();
}
function release() { keys.clear(); drag(0, 0); }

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

let rounds = 0;
async function refresh() {
  try {
    const state = await call("state");
    online = true;
    busy = state.status[0] === "busy";
    say($("device"), state.device[0], state.device[1]);
    phones(state);
    simulating = state.simulating;
    tour(state);
    signal(state);
    if (inStick() && steering && map.hasLayer(dot)) map.panInside(dot.getLatLng(), {paddingTopLeft: [60, 60], paddingBottomRight: [60, 170]});
    $("hint").hidden = !state.hint;
    $("hint").textContent = tr(state.hint || "");
    const kind = state.device[0] === "error" && state.status[0] === "active" ? "error" : state.status[0];
    headline(kind, {active: walking && walking.paused ? "Pause" : "Simulering på", busy: "Jobber …", error: "Stoppet"}[kind] || "Simulering av", state.status[1]);
    if (first && state.target) pick(state.target[0], state.target[1], 14);
    target = state.simulating && state.target ? {lat: state.target[0], lon: state.target[1]} : null;
    if (first || ++rounds % 10 === 0) loadFavorites();
    first = false;
  } catch {
    online = false;
    $("phone").hidden = $("hint").hidden = true;
    $("device").hidden = false;
    say($("device"), "error", "Får ikke kontakt med PC-en");
    headline("error", "Ingen kontakt", "Sjekk at programmet er åpent og at du er på samme Wi-Fi.");
  }
  buttons();
}

async function send(path, body) {
  busy = true;
  buttons();
  try { await call(path, body); } catch (error) {
    headline("error", "Feil", error.message);
    await new Promise(done => setTimeout(done, 2000));
  }
  refresh();
}

/* Det store statuskortet. */
function headline(kind, title, text) {
  $("state").className = "card " + kind;
  $("sim").textContent = tr(title);
  $("status").textContent = tr(text);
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
    button.onclick = () => { $("hits").hidden = true; label = name.split(",")[0]; pick(lat, lon, zoom); };
    return button;
  }));
  $("hits").hidden = false;
}

async function search() {
  const text = $("q").value.trim();
  if (!text) return;
  const direct = coordinates(text);
  if (direct) { $("hits").hidden = true; $("q").blur(); label = ""; return pick(direct[0], direct[1], 15); }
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

map.on("click", event => {
  $("hits").hidden = true;
  const {lat, lng} = event.latlng;
  label = "";
  if (drawing && !inStick() && !walking) addStop(lat, lng, ""); else pick(lat, lng);
});
$("mode").onchange = () => {
  if (inStick()) document.activeElement.blur(); // ellers bytter piltastene fane
  render();
};
$("trip").onchange = $("minutes").oninput = render;
$("minutes").onchange = pace;
$("unit").onchange = () => {
  const value = other();
  if (isFinite(value) && value > 0) $("minutes").value = Math.max(.1, Math.round(value * 10) / 10);
  render();
};
$("add").onclick = () => { const spot = here(), saved = favorite(); addStop(spot.lat, spot.lon, saved ? saved.name : label); };
$("draw").onclick = () => {
  drawing = !drawing;
  if (drawing && !way.length && picked) addStop(picked.lat, picked.lon, label); else render();
};
$("up").onclick = () => move(-1);
$("down").onclick = () => move(1);
$("remove").onclick = () => {
  way.splice(current, 1);
  if (way.length) select(Math.min(current, way.length - 1)); else { current = -1; render(); }
};
$("clear").onclick = () => { way = []; current = -1; joined = false; render(); };
$("start").onclick = () => {
  const points = way.map(({lat, lon}) => ({lat, lon}));
  send("walk", {points, minutes: minutes(), trip: chosen("trip"), closed: closed()});
};
$("pause").onclick = () => send("pause", {});
map.on("dragstart", () => { $("hits").hidden = true; });
$("form").onsubmit = event => { event.preventDefault(); search(); };
$("q").onfocus = () => { if (!$("q").value) show(PLACES, 12); };
document.addEventListener("keydown", event => { if (event.key === "Escape") $("hits").hidden = true; });
$("phone").onchange = () => { $("phone").blur(); send("device", $("phone").value); };
$("signal").onchange = $("area").onchange = event => {
  event.target.blur();
  const order = {signal: $("signal").value, radius: Number($("area").value) || 500};
  if (order.signal === "jumpy") {
    const center = map.hasLayer(zone) ? zone.getLatLng() : walking ? dot.getLatLng() : picked && L.latLng(picked);
    if (center) map.fitBounds(center.toBounds(order.radius * 2), {padding: [10, 10]});
  }
  send("signal", order);
};
$("join").onclick = () => { joined = !joined; render(); };
$("set").onclick = () => send("set", picked);
$("reset").onclick = () => send("reset", {});
$("view").onclick = () => {
  const on = map.hasLayer(satellite);
  map.removeLayer(on ? satellite : osm).addLayer(on ? osm : satellite);
  viewLabel();
};
function viewLabel() { caption("view", map.hasLayer(satellite) ? "Kart" : "Satellitt"); }

for (const button of document.querySelectorAll("[data-speed]")) button.onclick = () => {
  if (button.closest("#driver")) { $("speed").value = button.dataset.speed; return buttons(); }
  $("unit").value = "speed";
  $("minutes").value = button.dataset.speed;
  render();
  pace();
};
$("speed").oninput = buttons;
$("save").onclick = async () => {
  const old = favorite();
  if (old) { try { listFavorites(await call("favorites/remove", old)); } catch (error) { headline("error", "Feil", error.message); } return; }
  $("name").value = label;
  $("trouble").hidden = true;
  $("naming").showModal();
};
$("keep").onclick = keep;
$("drop").onclick = () => $("naming").close();
$("name").onkeydown = event => { if (event.key === "Enter") keep(); };

const stick = $("stick");
function pointer(event) {
  const box = stick.getBoundingClientRect();
  drag((event.clientX - box.x - box.width / 2) / 40, -(event.clientY - box.y - box.height / 2) / 40);
}
stick.onpointerdown = event => { if (simulating && online) { stick.setPointerCapture(event.pointerId); pointer(event); } };
stick.onpointermove = event => { if (stick.hasPointerCapture(event.pointerId)) pointer(event); };
stick.onlostpointercapture = release;
addEventListener("blur", release);
document.addEventListener("keydown", event => {
  if (!inStick() || !ARROWS[event.key] || event.target.matches("input, select") || document.querySelector("dialog[open]")) return;
  event.preventDefault();
  keys.add(event.key);
  pushKeys();
});
document.addEventListener("keyup", event => { if (keys.delete(event.key)) pushKeys(); });
function pushKeys() { const held = [...keys].map(key => ARROWS[key]); drag(held.reduce((sum, [x]) => sum + x, 0), held.reduce((sum, [, y]) => sum + y, 0)); }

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
  listFavorites(favorites);
  render();
  if (isWindow) { try { await call("language", language); } catch { /* Valget gjelder til programmet lukkes */ } }
  else localStorage.setItem("language", language);
  refresh();
};

if (isWindow) {
  $("remote").onclick = async () => {
    $("settings").close();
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

render();
(async function loop() {
  if (!document.hidden) await refresh();
  setTimeout(loop, 1000);
})();
