// Checks reports in the browser. Nothing is sent: after the module is loaded, there is no request.
// The words are those of the command (python/xwasser/__main__.py).

const SEVERITIES = { duty: "HANDELN", reject: "ABGELEHNT", "may-reject": "ABLEHNBAR", note: "HINWEIS" };
const VERDICTS = {
  exceeded: "überschritten",
  "not-checked": "nicht geprüft",
  "no-limit": "ohne Grenzwert",
  "by-laboratory": "laut Labor",
  within: "eingehalten",
};
const PLACES = 3;
const LARGEST = 100_000_000;
const HIDDEN = /[\x00-\x1f\x7f-\x9f\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]+/g;

const box = document.getElementById("box");
const input = document.getElementById("files");
const status = document.getElementById("status");
const output = document.getElementById("output");

/** An element with children, also in lists; a string is always text, never markup. As in the command,
 *  control and direction characters are taken out: they could make a name look like another one. */
function make(name, attributes, ...children) {
  const element = document.createElement(name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  // One by one: a call with 100,000 arguments fails.
  for (const child of children.flat()) element.append(typeof child === "string" ? child.replace(HIDDEN, " ") : child);
  return element;
}

const word = (text, kind) => make("strong", { class: `word ${kind}` }, text);

function put(core, bytes) {
  const at = core.input(bytes.length);
  new Uint8Array(core.memory.buffer, at, bytes.length).set(bytes);
}

function check(core, bytes) {
  put(core, bytes);
  const length = core.check();
  return JSON.parse(new TextDecoder().decode(new Uint8Array(core.memory.buffer, core.output(), length)));
}

/** One word or two for a report, and how urgent it is. */
function brief(result) {
  if (result.error) return ["nicht lesbar", "reject"];
  if (!result.is_clean) return [SEVERITIES[result.findings[0].severity], result.findings[0].severity];
  if (!result.is_complete) return ["nicht alles geprüft", "not-checked"];
  return result.findings.length ? ["nur Hinweise", "note"] : ["nichts gefunden", "within"];
}

function row(result) {
  const parameter = result.name ?? "Unbekannter Parameter";
  const code = result.parameter ? ` (${result.parameter})` : "";
  const value = result.measured ? `: ${result.measured}` : "";
  const words = result.verdict === "by-laboratory" ? "Anforderung" : "Grenzwert";
  const limit = result.limit ? `, ${words} ${result.limit}` : "";
  const reason = result.reason ? `. ${result.reason}` : "";
  return `${parameter}${code}${value}${limit}${reason}`;
}

function sample(number, results) {
  // 2027-01-12T08:15:00+01:00 as 12.01.2027 08:15; 00:00 stands for an unknown time.
  const time = results.find((result) => result.taken_at)?.taken_at;
  const taken = time?.replace(/^(\d+)-(\d\d)-(\d\d)T(\d\d:\d\d).*/, "$3.$2.$1 $4").replace(/ 00:00$/, "");
  const parts = [make("h3", {}, `Probe ${number}${taken ? `, ${taken}` : ""}`)];
  for (const [verdict, text] of Object.entries(VERDICTS)) {
    const these = results.filter((result) => result.verdict === verdict);
    if (!these.length) continue;
    const list = make("ul", {}, these.map((result) => make("li", {}, row(result))));
    const attributes = verdict === "exceeded" || verdict === "not-checked" ? { open: "" } : {};
    parts.push(make("details", attributes, make("summary", {}, `${these.length} ${text}`), list));
  }
  return parts;
}

function report(name, result, open) {
  const summary = make("summary", {}, word(...brief(result)), ` ${name}`);
  const element = make("details", open ? { class: "report", open: "" } : { class: "report" }, summary);
  if (result.error) {
    element.append(make("p", {}, result.error));
    return element;
  }
  // The same finding is said once, with the first places.
  const same = new Map();
  for (const finding of result.findings) {
    const key = `${finding.severity} ${finding.text}`;
    if (!same.has(key)) same.set(key, []);
    same.get(key).push(finding);
  }
  const findings = [...same.values()].map((all) => {
    const [{ severity, text, source }] = all;
    const shown = all.length <= PLACES + 1 ? all : all.slice(0, PLACES);
    const places = shown.map(({ line, path }) => `${line ? `Zeile ${line}, ` : ""}${path || "(Prüfbericht)"}`);
    if (shown.length < all.length) places.push(`und an ${all.length - shown.length} weiteren Stellen`);
    const small = make("small", {}, places.join("; "));
    return make("li", {}, word(SEVERITIES[severity], severity), ` ${text} (${source}) `, small);
  });
  if (findings.length) element.append(make("ul", { class: "findings" }, findings));
  const bySample = new Map();
  for (let number = 1; number <= result.samples; number++) bySample.set(number, []);
  for (const one of result.results) bySample.get(one.sample).push(one);
  for (const [number, results] of bySample) element.append(...sample(number, results));
  if (result.results.length && !result.is_complete && !result.results.some((r) => r.verdict === "not-checked")) {
    element.append(make("p", {}, "Eine Summe wurde nicht geprüft."));
  }
  return element;
}

/** What no check of a report sees, once for all of them. */
function unseen(results) {
  const texts = new Map();
  for (const text of results.flatMap((result) => result.not_run)) texts.set(text, (texts.get(text) ?? 0) + 1);
  const some = (number) => (number < results.length ? ` (${number} von ${results.length} Berichten)` : "");
  const items = [...texts].map(([text, number]) => make("li", {}, `${text}${some(number)}`));
  return [make("h2", {}, "Was diese Prüfung nicht sieht"), make("ul", {}, items)];
}

async function run(files, module) {
  output.replaceChildren();
  if (!files.length) {
    status.textContent = "Das war keine Datei.";
    return;
  }
  status.textContent = "Wird geprüft …";
  const read = async (file) => new Uint8Array(await file.slice(0, LARGEST + 1).arrayBuffer());
  let core = new WebAssembly.Instance(module).exports;
  let list;
  const reports = [];
  for (const file of files) {
    // The official list is recognised by what is in it; its name can be changed.
    const head = await file.slice(0, 4000).text().catch(() => "");
    if (head.includes("codeliste:shapth-parameter")) {
      const bytes = await read(file);
      put(core, bytes);
      if (core.parameters()) {
        list = bytes;
        continue;
      }
    }
    reports.push(file);
  }
  const results = [];
  for (const file of reports) {
    let result, shown;
    try {
      result = check(core, await read(file));
      shown = report(file.name, result, reports.length === 1);
    } catch (error) {
      // The browser cannot read it, or out of memory. A module that stopped cannot be used again.
      result = {
        error:
          error instanceof DOMException
            ? "Das lässt sich nicht lesen. Ist es ein Ordner? Dann bitte die Dateien darin auswählen."
            : "Die Datei lässt sich hier nicht prüfen. Vielleicht ist sie zu groß für den Browser.",
      };
      shown = report(file.name, result, reports.length === 1);
      core = new WebAssembly.Instance(module).exports;
      if (list) {
        put(core, list);
        core.parameters();
      }
    }
    results.push(result);
    output.append(shown);
  }
  const readable = results.filter((result) => !result.error);
  if (readable.length) output.append(...unseen(readable));
  const act = results.filter((result) => result.error || !result.is_clean).length;
  const open = readable.filter((result) => result.is_clean && !result.is_complete).length;
  const found = readable.some((result) => result.findings.length) ? "Nur Hinweise" : "Nichts gefunden";
  const many = (number) => (number === 1 ? "1 Datei" : `${number} Dateien`);
  status.textContent = !reports.length
    ? "Das ist die Parameterliste. Bitte zusammen mit einem Prüfbericht auswählen."
    : `${many(reports.length)} geprüft${list ? ", mit Parameterliste" : ""}. ` +
      (act ? `Bei ${many(act)} ist etwas zu tun.` : `${found}${open ? ", aber nicht alles geprüft" : ""}.`);
}

async function load() {
  const loaded = await fetch(new URL("xwasser.wasm", import.meta.url));
  if (!loaded.ok) throw new Error(loaded.statusText);
  return WebAssembly.compile(await loaded.arrayBuffer());
}

const loading = load();
let last = loading;
/** One run after the other, also if files come while others are checked or the module is loading. */
function start(list) {
  const files = [...list];
  last = last
    .then(async () => run(files, await loading))
    .catch(() => {
      status.textContent = "Das hat nicht geklappt. Bitte die Seite neu laden.";
    });
}

input.addEventListener("change", () => {
  start(input.files);
  // So that the same file can be chosen again after it was corrected.
  input.value = "";
});
// The whole page takes files: a miss would open the file and leave the page.
addEventListener("dragover", (event) => event.preventDefault());
addEventListener("drop", (event) => {
  event.preventDefault();
  start(event.dataTransfer.files);
});

try {
  await loading;
  box.hidden = false;
  if (last === loading) status.textContent = "";
} catch {
  status.textContent = "Ihr Browser kann die Prüfung nicht ausführen. Der Befehl unten geht immer.";
}
