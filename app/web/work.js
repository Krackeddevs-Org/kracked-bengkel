// The heavy part of pictures and files, away from the page so that the board never stands still: names them after what is
// in them, makes large pictures smaller, and turns a picture into pixels of the size it is seen in.
const LARGEST = 10_000_000; // as in crates/model/src/files.rs
const SIDE = 2560; // the longer side of a kept picture, in pixels
const PICTURES = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/gif': 'gif', 'image/webp': 'webp', 'image/avif': 'avif' };

/** What a picture is, from its first bytes: its name can say anything. */
function pictureKind(bytes) {
  const words = (from, to) => String.fromCharCode(...bytes.subarray(from, to));
  if (bytes[0] === 0x89 && words(1, 8) === 'PNG\r\n\x1a\n') return 'image/png';
  if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) return 'image/jpeg';
  if (/^GIF8[79]a$/.test(words(0, 6))) return 'image/gif';
  if (words(0, 4) === 'RIFF' && words(8, 12) === 'WEBP') return 'image/webp';
  if (words(4, 8) === 'ftyp' && /^avi[fs]$/.test(words(8, 12))) return 'image/avif';
  return null;
}

const TABLE = Uint32Array.from({ length: 256 }, (_, n) => { for (let i = 0; i < 8; i++) n = n >>> 1 ^ (n & 1 && 0xEDB88320); return n >>> 0; });
function crc(bytes) {
  let sum = -1;
  for (let i = 0; i < bytes.length; i++) sum = sum >>> 8 ^ TABLE[(sum ^ bytes[i]) & 255];
  return ~sum >>> 0;
}

/** Its name, and what else has to be known of it. */
async function known(blob) {
  const all = new Uint8Array(await blob.arrayBuffer());
  const sum = new Uint8Array(await crypto.subtle.digest('SHA-256', all));
  return { file: [...sum].map(b => b.toString(16).padStart(2, '0')).join(''), kind: pictureKind(all) ?? '', size: all.length, crc: crc(all) };
}

/** Draws it in another size, and gives the drawing. */
function drawn(source, w, h) {
  const canvas = new OffscreenCanvas(w, h), pen = canvas.getContext('2d', { willReadFrequently: true });
  Object.assign(pen, { imageSmoothingEnabled: true, imageSmoothingQuality: 'high' });
  pen.drawImage(source, 0, 0, w, h);
  return [canvas, pen];
}

async function smaller(bitmap, kind, part) {
  const [w, h] = [bitmap.width, bitmap.height].map(v => Math.max(1, Math.round(v * part)));
  const [canvas, pen] = drawn(bitmap, w, h);
  // Safari has no WebP to write and answers with a PNG instead: fine for drawings, far too large for photos.
  let blob = await canvas.convertToBlob({ type: 'image/webp', quality: .86 });
  if (blob.type !== 'image/webp' && (!/png|webp/.test(kind) || blob.size > LARGEST)) {
    // What was see-through turns white.
    Object.assign(pen, { globalCompositeOperation: 'destination-over', fillStyle: '#fff' });
    pen.fillRect(0, 0, w, h);
    blob = await canvas.convertToBlob({ type: 'image/jpeg', quality: .88 });
  }
  return { blob, w, h };
}

/** Something someone brought: ready to be kept, or why it can't be. */
async function take({ file, name }) {
  if (file.size === 0) return { why: 'empty' };
  const kind = pictureKind(new Uint8Array(await file.slice(0, 16).arrayBuffer()));
  let bitmap = null;
  // Some browsers can also open what a phone's camera makes (HEIC). What none can open is kept as any other file.
  if ((kind || /^image\/(?!svg)/.test(file.type)) && file.size < 100_000_000) bitmap = await createImageBitmap(file).catch(() => null);
  let kept = { blob: file, w: bitmap?.width ?? 0, h: bitmap?.height ?? 0 }, called = name;
  if (bitmap) {
    const part = Math.min(1, SIDE / Math.max(bitmap.width, bitmap.height));
    // A photo is always written anew: that takes away where and with what it was taken. What may move stays as it is.
    const photo = !kind || kind === 'image/jpeg';
    if (kind !== 'image/gif' && (photo || part < 1 || file.size > 2_000_000)) {
      const made = await smaller(bitmap, kind ?? '', part);
      if (photo || part < 1 || made.blob.size < file.size) kept = made;
    }
    bitmap.close();
    // Its ending says what it is now.
    if (kept.blob !== file) called = `${name.replace(/\.[^.]{1,8}$/, '') || 'Picture'}.${PICTURES[kept.blob.type]}`;
  }
  if (kept.blob.size > LARGEST) return { why: 'large' };
  const about = await known(kept.blob);
  return { ...about, blob: new Blob([kept.blob], { type: about.kind || 'application/octet-stream' }), w: bitmap ? kept.w : 0, h: bitmap ? kept.h : 0, name: called };
}

/** Its pixels, with the longer side no longer than `side`. */
async function pixels({ blob, side }) {
  const whole = await createImageBitmap(blob);
  const part = Math.min(1, side / Math.max(whole.width, whole.height));
  const [w, h] = [whole.width, whole.height].map(v => Math.max(1, Math.round(v * part)));
  const [, pen] = drawn(whole, w, h);
  whole.close();
  return { w, h, data: pen.getImageData(0, 0, w, h).data.buffer };
}

const JOBS = { take, pixels, known: ({ blob }) => known(blob) };
onmessage = async ({ data: { n, job, ...what } }) => {
  try {
    const done = await JOBS[job](what);
    postMessage({ n, done }, done.data ? [done.data] : []);
  } catch (e) {
    postMessage({ n, failed: String(e?.message ?? e) });
  }
};
