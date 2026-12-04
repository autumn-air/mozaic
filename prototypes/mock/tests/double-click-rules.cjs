const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1000 } });
  p.on('pageerror', e => errs.push(e.message));
  const t = (k, v) => console.log(k, v);
  await p.goto('file://' + process.argv[3] + '#layout'); await p.waitForTimeout(300);
  await p.click('.lrail [data-action="rail-flow"][data-v="fin"]'); await p.waitForTimeout(200);
  await p.click('.frame-top button:has-text("List")'); await p.waitForTimeout(150);
  for (const [label, sel] of [['status', '.crow[data-crow="a"] .crow-st'], ['tag', '.crow[data-crow="c"] .type-tag'], ['row gap', '.crow[data-crow="a"]'], ['group header', '.cgroup header'], ['group name', '.cgroup header .gname']]) {
    await p.evaluate(() => { S.lay.tab = null; S.lay.tabs = []; S.ws.renaming = null; render(); });
    try { await p.dblclick(sel, { position: label === 'row gap' ? { x: 400, y: 10 } : undefined }); } catch (e) { errs.push(label + e.message.split('\n')[0]); }
    await p.waitForTimeout(150);
    t(label, await p.evaluate(() => [S.lay.tab, S.ws.renaming && S.ws.renaming.id, S.lay.renaming]));
  }
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
