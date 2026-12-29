// What the web version of HexaWrite needs from the browser. Called from src/ui/web.rs.
// Files never leave the computer: they are read and written in the page itself.

export function pick_file(kinds, done) {
  const i = document.createElement("input");
  i.type = "file";
  i.accept = kinds;
  i.style.display = "none";
  i.onchange = async () => {
    const f = i.files[0];
    i.remove();
    if (!f) return;
    // Without content, the app says that the file cannot be opened.
    const b = await f.arrayBuffer().catch(() => undefined);
    done(f.name, b && new Uint8Array(b));
  };
  i.oncancel = () => i.remove();
  document.body.append(i);
  i.click();
}

export function download(name, bytes) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}

export const is_mac = () => /Mac|iPhone|iPad/.test(navigator.userAgent);

export const less_motion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function get_setting(key) {
  try { return localStorage.getItem(key) ?? undefined; } catch { return undefined; }
}
export function set_setting(key, value) {
  try { localStorage.setItem(key, value); } catch { /* private window or full */ }
}

// Title, and a warning before a tab with unsaved work closes.
let dirty = false;
export function set_state(title, unsaved) {
  document.title = title;
  dirty = unsaved;
}
addEventListener("beforeunload", (e) => {
  if (dirty) e.preventDefault();
});

// Unsaved work, one entry per tab. Each open tab holds a lock with its name, so
// an entry without a lock was left by a tab that did not close normally.
const id = crypto.randomUUID();
const db = new Promise((ok, no) => {
  const r = indexedDB.open("hexawrite", 1);
  r.onupgradeneeded = () => r.result.createObjectStore("work");
  r.onsuccess = () => ok(r.result);
  r.onerror = () => no(r.error);
});
async function work(mode, run) {
  try {
    const s = (await db).transaction("work", mode).objectStore("work");
    return await new Promise((ok, no) => {
      const r = run(s);
      r.onsuccess = () => ok(r.result);
      r.onerror = () => no(r.error);
    });
  } catch (e) {
    console.warn("Crash recovery is not available:", e);
  }
}
export const store_work = (bytes) => void work("readwrite", (s) => s.put({ time: Date.now(), bytes }, id));
export const clear_work = () => void work("readwrite", (s) => s.delete(id));
export const discard_work = (key) => void work("readwrite", (s) => s.delete(key));

/** Returns [key, time, bytes, key, time, bytes, ...] for work left behind. */
export async function left_work() {
  if (!navigator.locks) return [];
  navigator.locks.request("hexawrite-" + id, () => new Promise(() => {}));
  const held = new Set((await navigator.locks.query()).held.map((l) => l.name));
  const out = [];
  for (const key of (await work("readonly", (s) => s.getAllKeys())) ?? []) {
    if (held.has("hexawrite-" + key)) continue;
    const w = await work("readonly", (s) => s.get(key));
    if (w) out.push(key, new Date(w.time).toLocaleString(), w.bytes);
  }
  return out;
}

// Shortcuts that belong to the app and not to the browser.
addEventListener("keydown", (e) => {
  const k = e.key.toLowerCase();
  const own = (e.ctrlKey || e.metaKey) ? "sodeyzbiufhpkljrn0178=+-".includes(k) : k === "f1" || k === "f3" || k === "tab";
  if (own) e.preventDefault();
}, true);
// The app has its own menu.
addEventListener("contextmenu", (e) => e.preventDefault());
