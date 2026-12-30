// Pictures and files of the board. What is in them is kept on this device (IndexedDB) before the board shows them. What a
// board shows, and how much fits, is decided in crates/model/src/files.rs.

let say = () => {}, show = () => {};

// ---- On the device -------------------------------------------------------------------------------

let opened = null;
const store = () => opened ??= new Promise((yes, no) => {
  const open = indexedDB.open('kracked-bengkel', 1);
  open.onupgradeneeded = () => open.result.createObjectStore('files');
  open.onsuccess = () => {
    open.result.onclose = open.result.onversionchange = () => { open.result.close(); opened = null; };
    yes(open.result);
  };
  open.onerror = () => { opened = null; no(open.error); };
});
/** One thing done in the store; its answer once it is safely done. */
async function inStore(mode, act) {
  const open = await store();
  return new Promise((yes, no) => {
    const all = open.transaction('files', mode), asked = act(all.objectStore('files'));
    all.oncomplete = () => yes(asked?.result);
    all.onerror = all.onabort = () => no(all.error);
  });
}
const key = file => `/${file}`;
const put = (file, value) => inStore('readwrite', files => files.put({ ...value, at: Date.now() }, key(file)));
const get = file => inStore('readonly', files => files.get(key(file))).then(value => value ?? null, () => null);
/** Null when it isn't on this device. */
const find = get;

/** Clears away what the board hasn't shown for 30 days. */
async function tidy(shown) {
  const STAYS = 30 * 86_400_000, now = Date.now(), who = key('');
  await inStore('readwrite', files => {
    files.openCursor(IDBKeyRange.bound(who, `${who}g`)).onsuccess = ({ target: { result: at } }) => {
      if (!at) return;
      const { gone = 0 } = at.value, here = shown.has(at.key.slice(who.length));
      if (here ? gone : !gone) at.update({ ...at.value, gone: here ? 0 : now });
      else if (!here && now - gone > STAYS) at.delete();
      at.continue();
    };
  }).catch(() => {});
}

// ---- The worker that does the heavy part ----------------------------------------------------------

let worker = null, asked = 0;
const waiting = new Map();
function work(job, what) {
  if (!worker) {
    worker = new Worker(new URL('./work.js', import.meta.url));
    worker.onmessage = ({ data: { n, done, failed } }) => {
      const { yes, no } = waiting.get(n);
      waiting.delete(n);
      done ? yes(done) : no(new Error(failed));
    };
    worker.onerror = () => {
      worker = null;
      for (const { no } of waiting.values()) no(new Error('the worker stopped'));
      waiting.clear();
    };
  }
  return new Promise((yes, no) => {
    waiting.set(++asked, { yes, no });
    worker.postMessage({ n: asked, job, ...what });
  });
}

// ---- What someone brings ----------------------------------------------------------------------------

const AT_ONCE = 30;
let taking = Promise.resolve();
function take(files, x = -1, y = -1) {
  const some = [...files].slice(0, AT_ONCE);
  if (!some.length) return;
  say('busy', '', some.length, 0);
  taking = taking.then(async () => {
    const well = [], not = [];
    for (const file of some) {
      const name = file.name || 'Picture', got = await work('take', { file, name }).catch(() => ({ why: 'broken' }));
      if (got.why) { not.push({ name, why: got.why }); continue; }
      const { blob, kind, size, crc } = got;
      // First here, then on the board.
      const safe = await put(got.file, { blob, kind, size, crc }).then(() => true, () => false);
      if (safe) well.push({ file: got.file, name: got.name, bytes: size, w: got.w, h: got.h });
      else not.push({ name, why: 'device' });
    }
    if (files.length > AT_ONCE) not.push({ name: '', why: 'many' });
    say('came', JSON.stringify({ well, not }), x, y);
  });
}

function choose(accept, then, many = true) {
  const field = document.createElement('input');
  Object.assign(field, { type: 'file', multiple: many, accept });
  field.onchange = () => then(field.files);
  field.click();
}

function listen() {
  const holds = e => e.dataTransfer?.types?.includes('Files');
  let inside = 0;
  addEventListener('dragenter', e => { if (holds(e)) { e.preventDefault(); if (!inside++) say('over', '', 1, 0); } }, true);
  addEventListener('dragleave', e => { if (holds(e) && inside && !--inside) say('over', '', 0, 0); }, true);
  addEventListener('dragover', e => {
    if (!holds(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  }, true);
  addEventListener('drop', e => {
    if (!holds(e)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    inside = 0;
    say('over', '', 0, 0);
    // A folder comes as something that can't be read.
    const folder = i => i.kind === 'file' && i.webkitGetAsEntry?.()?.isDirectory;
    const folders = [...e.dataTransfer.items ?? []].map(folder);
    take([...e.dataTransfer.files].filter((_, i) => !folders[i]), e.clientX, e.clientY);
  }, true);
  addEventListener('paste', e => {
    const { files, types } = e.clipboardData ?? {};
    // A part of a document comes as words and as a picture of them: then the words are meant.
    if (!files?.length || types.includes('text/plain')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    take(files);
  }, true);
}

// ---- A copy of everything ----------------------------------------------------------------------------

const words = text => new TextEncoder().encode(text);
/** A ZIP that only puts files behind each other: any system can open it, and nothing has to be held in memory. */
function zipped(entries) {
  const parts = [], list = [], now = new Date();
  const time = now.getHours() << 11 | now.getMinutes() << 5 | now.getSeconds() >> 1;
  const day = Math.max(0, now.getFullYear() - 1980) << 9 | now.getMonth() + 1 << 5 | now.getDate();
  let at = 0;
  for (const { name, blob, crc } of entries) {
    const called = words(name), about = new DataView(new ArrayBuffer(26));
    [[0, 20], [2, 0x0800], [4, 0], [6, time], [8, day], [22, called.length]].forEach(([i, v]) => about.setUint16(i, v, true));
    [[10, crc], [14, blob.size], [18, blob.size]].forEach(([i, v]) => about.setUint32(i, v, true));
    parts.push(Uint8Array.of(0x50, 0x4B, 3, 4), about, called, blob);
    const more = new DataView(new ArrayBuffer(14));
    more.setUint32(10, at, true);
    list.push(Uint8Array.of(0x50, 0x4B, 1, 2, 20, 0), about, more, called);
    at += 30 + called.length + blob.size;
  }
  const long = list.reduce((sum, part) => sum + part.byteLength, 0), end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054B50, true);
  end.setUint16(8, entries.length, true);
  end.setUint16(10, entries.length, true);
  end.setUint32(12, long, true);
  end.setUint32(16, at, true);
  return new Blob([...parts, ...list, end], { type: 'application/zip' });
}

/** What is in a ZIP: names, and a way to each. */
async function unzip(file) {
  const tail = new DataView(await file.slice(Math.max(0, file.size - 66_000)).arrayBuffer());
  let end = tail.byteLength - 22;
  while (end >= 0 && tail.getUint32(end, true) !== 0x06054B50) end--;
  if (end < 0) throw new Error('no zip');
  const [long, from] = [tail.getUint32(end + 12, true), tail.getUint32(end + 16, true)];
  const list = await file.slice(from, from + long).arrayBuffer(), view = new DataView(list), all = [];
  for (let i = 0; i + 46 <= list.byteLength && view.getUint32(i, true) === 0x02014B50;) {
    const [name, extra, note] = [28, 30, 32].map(o => view.getUint16(i + o, true));
    const [how, size, whole, start] = [view.getUint16(i + 10, true), view.getUint32(i + 20, true), view.getUint32(i + 24, true), view.getUint32(i + 42, true)];
    all.push({
      name: new TextDecoder().decode(new Uint8Array(list, i + 46, name)), size: whole,
      async open() {
        const head = new DataView(await file.slice(start, start + 30).arrayBuffer());
        const begin = start + 30 + head.getUint16(26, true) + head.getUint16(28, true), raw = file.slice(begin, begin + size);
        if (how === 0) return raw;
        if (how !== 8) throw new Error('packed in another way');
        return new Response(raw.stream().pipeThrough(new DecompressionStream('deflate-raw'))).blob();
      },
    });
    i += 46 + name + extra + note;
  }
  return all;
}

function hand(blob, name) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

/** The board's text and all its files in one ZIP. Tells how many it couldn't get. */
async function copy(name, text, files) {
  const board = new Blob([text]), about = await work('known', { blob: board });
  const entries = [{ name: 'board.json', blob: board, crc: about.crc }], taken = new Set();
  let without = 0;
  for (const { file, name } of files) {
    const value = await find(file);
    if (!value) { without++; continue; }
    // Two can have the same name.
    let called = name;
    for (let n = 2; taken.has(called.toLowerCase()); n++) called = name.replace(/(\.[^.]*)?$/, ` ${n}$1`);
    taken.add(called.toLowerCase());
    entries.push({ name: `files/${called}`, blob: value.blob, crc: value.crc });
  }
  hand(zipped(entries), name);
  say('copied', '', without, 0);
}

/** The text of a board someone chose, after what else is in the copy was put on this device. */
async function open(file) {
  const begins = new Uint8Array(await file.slice(0, 4).arrayBuffer());
  if (!(begins[0] === 0x50 && begins[1] === 0x4B)) return file.size < 5e7 ? file.text() : '';
  const all = await unzip(file), board = all.find(e => e.name === 'board.json');
  if (!board || board.size > 5e7) return '';
  for (const entry of all.filter(e => e.name.startsWith('files/') && e.size > 0 && e.size <= 10_000_000).slice(0, 5000)) {
    const blob = await entry.open(), about = await work('known', { blob });
    if (about.size > 10_000_000) continue;
    await put(about.file, { blob: new Blob([blob], { type: about.kind || 'application/octet-stream' }), kind: about.kind, size: about.size, crc: about.crc });
  }
  return (await board.open()).text();
}

// ---- What the app calls ---------------------------------------------------------------------------------

globalThis.bengkelFiles = {
  /** `then(what, words, x, y)` hears of everything that happens here, `seen(file, w, h, rgba)` gets the pixels. */
  begin(then, seen) {
    [say, show] = [then, seen];
    listen();
  },
  choose: () => choose('', files => take(files)),
  async pixels(file, side) {
    const value = await find(file).catch(() => null);
    const got = value && await work('pixels', { blob: value.blob, side }).catch(() => null);
    // 0 tall: it isn't here. 1 tall and nothing in it: nobody can read it.
    show(file, got?.w ?? 0, got?.h ?? (value ? 1 : 0), new Uint8Array(got?.data ?? 0));
  },
  async save(file, name) {
    const value = await find(file).catch(() => null);
    value ? hand(value.blob, name) : say('not', '', 0, 0);
  },
  tidy: files => void tidy(new Set(files.split(','))),
  copy: (name, text, files) => void copy(name, text, files.split('\n').map(line => ({ file: line.slice(0, 64), name: line.slice(65) }))).catch(() => say('copied', 'failed', 0, 0)),
  open: then => choose('.json,.zip,application/json,application/zip', ([file]) => file && void open(file).catch(() => '').then(then), false),
};
