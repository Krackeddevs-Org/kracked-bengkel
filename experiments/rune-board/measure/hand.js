// Runs inside the page: one or two "fingers", moved once per frame, and how evenly frames were drawn.
async () => {
  const canvas = document.querySelector('[data-rune-canvas]'), W = innerWidth, H = innerHeight, X = W / 2, out = [];
  const fire = (type, id, x, y) => { const e = new PointerEvent(type, { pointerId: id, pointerType: 'touch', isPrimary: id === 11, clientX: x, clientY: y, screenX: x, screenY: y, bubbles: true, cancelable: true, composed: true, button: type === 'pointermove' ? -1 : 0, buttons: type === 'pointerup' ? 0 : 1, pressure: type === 'pointerup' ? 0 : .5, width: 20, height: 20 }); Object.defineProperty(e, 'getCoalescedEvents', { value: () => [e] }); canvas.dispatchEvent(e); };
  const frame = () => new Promise(requestAnimationFrame), rest = ms => new Promise(r => setTimeout(r, ms));
  const scale = () => { const e = [...document.querySelectorAll('[data-rune-a11y] *')].find(e => e.getAttribute('aria-label') === 'Note'); return e ? Math.round(e.getBoundingClientRect().width / 3.4) : 0; };
  const run = async (name, ms, fingers) => { // fingers(t) gives [[x, y], ...]
    window.__boardFrames = []; const raf = []; let t0 = await frame(); fingers(0).forEach((p, i) => fire('pointerdown', 11 + i, ...p)); let t = 0; while (t < ms) { const now = await frame(); raf.push(now); t = now - t0; fingers(t).forEach((p, i) => fire('pointermove', 11 + i, ...p)); } fingers(ms).forEach((p, i) => fire('pointerup', 11 + i, ...p));
    const f = window.__boardFrames, g = f.slice(1).map((x, i) => x - f[i]).sort((a, b) => a - b), q = k => +(g[Math.min(g.length - 1, Math.floor(g.length * k))] || 0).toFixed(1); const step = raf.slice(1).map((x, i) => x - raf[i]).sort((a, b) => a - b)[Math.floor(raf.length / 2)];
    await rest(900); out.push(`${name.padEnd(26)} drawn ${(1000 * (f.length - 1) / (f.at(-1) - f[0])).toFixed(0)}/s  gap ms p50 ${q(.5)} p95 ${q(.95)} p99 ${q(.99)} max ${q(1)}  over 25 ms ${(100 * g.filter(x => x > 25).length / g.length).toFixed(1)}%  screen step ${step.toFixed(1)}  board at ${scale()}%`); };
  const swipe = t => [[X + 85 * Math.sin(t / 230), 120 + 130 * (1 - Math.cos(t / 260))]];
  const two = (from, to, ms) => t => { const k = Math.min(1, t / ms), d = from + (to - from) * k; return [[X - d / 2, H / 2 - 40], [X + d / 2, H / 2 - 40]]; };
  const wave = (far, near) => t => { const d = near + (far - near) * (.5 + .5 * Math.cos(t / 330)); return [[X - d / 2, H / 2 - 40], [X + d / 2, H / 2 - 40]]; };
  await run('swipe at 100%', 5000, swipe); await run('pinch in and out', 7000, wave(320, 110)); await run('(zooming out)', 700, two(320, 60, 700)); await run('swipe, whole board', 5000, swipe); await run('pinch, whole board', 7000, wave(110, 320));
  return out.join('\n') + `\npage zoom ${visualViewport.scale.toFixed(2)}, canvas ${[...document.querySelectorAll('canvas')].map(c => c.width + 'x' + c.height)}`;
}
