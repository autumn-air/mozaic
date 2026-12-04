const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1000 } });
  p.on('pageerror', e => errs.push(e.message));
  const step = async (l, fn) => { try { await fn(); await p.waitForTimeout(150); } catch (e) { errs.push(l + ': ' + e.message.split('\n')[0]); } };
  await p.goto('file://' + process.argv[3] + '#layout'); await p.waitForTimeout(300);
  await p.click('.lrail [data-action="rail-flow"][data-v="fin"]'); await p.waitForTimeout(200);
  const rect = sel => p.$eval(sel, e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; });
  const wraps = async gid => { const f = await rect(`[data-gid="${gid}"]`); const ms = await p.evaluate(g => S.lay.groups.find(x => x.id === g).members, gid); for (const k of ms) { const r = await rect(`#world [data-tp="${k}"]`); if (r[0] < f[0] - 1 || r[1] < f[1] - 1 || r[2] > f[2] + 1 || r[3] > f[3] + 1) return `${k} escapes ${gid}: panel ${r.map(Math.round)} frame ${f.map(Math.round)}`; } return true; };
  console.log('g1 wraps', await wraps('g1'));
  console.log('g1 color', await p.evaluate(() => S.lay.groups[0].color), 'ws', await p.evaluate(() => flowById(S.ws.sel).color));
  await step('accept sugg', () => p.click('[data-action="g-accept"]'));
  const cols = await p.evaluate(() => S.lay.groups.map(g => g.color));
  console.log('colors differ', cols, new Set(cols).size === cols.length);
  await step('color menu', async () => { await p.click('[data-gid="g1"] > header', { button: 'right', position: { x: 200, y: 10 } }); await p.hover('.ctx-menu button:has-text("Color")'); await p.click('.ctx-menu button:has-text("Pink")'); });
  console.log('recolored', await p.evaluate(() => S.lay.groups[0].color));
  await step('normalize', () => p.evaluate(() => normalizeSizes()));
  await p.waitForTimeout(300);
  const boxes = await p.evaluate(() => {
    const r = e => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom]; };
    const out = S.lay.groups.filter(g => !g.collapsed).map(g => ['g:' + g.id, r(document.querySelector(`[data-gid="${g.id}"]`))]);
    wsPanels(S.ws.sel).map(p => p[0]).filter(k => !groupOf(k)).forEach(k => out.push(['p:' + k, r(document.querySelector(`#world [data-tp="${k}"]`))]));
    return out;
  });
  const ov = []; for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) { const [, a] = boxes[i], [, c] = boxes[j]; if (a[0] < c[2] - 1 && a[2] > c[0] + 1 && a[1] < c[3] - 1 && a[3] > c[1] + 1) ov.push(boxes[i][0] + 'x' + boxes[j][0]); }
  console.log('overlaps after normalize', ov.length ? ov : 'none');
  for (const g of await p.evaluate(() => S.lay.groups.map(g => g.id))) console.log(g, 'wraps', await wraps(g));
  await p.screenshot({ path: process.argv[4] + '/r21a.png' });
  await step('unlink g2', () => p.evaluate(() => { S.lay.groups = S.lay.groups.filter(g => g.id === 'g1'); render(); }));
  await step('box touching g1 + b', async () => {
    const f = await rect('[data-gid="g1"]'), pb = await rect('#world [data-tp="b"]');
    const x0 = f[2] - 20, y0 = f[3] + 20, x1 = pb[0] + 40, y1 = pb[1] + 40;
    await p.keyboard.down('Meta'); await p.mouse.move(x0, y0); await p.mouse.down(); await p.mouse.move(x1, y1, { steps: 6 }); await p.mouse.up(); await p.keyboard.up('Meta');
  });
  console.log('groups after box', await p.evaluate(() => S.lay.groups.map(g => g.id + ':' + g.members.join(''))));
  await p.screenshot({ path: process.argv[4] + '/r21b.png' });
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
