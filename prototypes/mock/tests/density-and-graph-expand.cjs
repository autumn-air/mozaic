const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1000 } });
  p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + process.argv[3] + '#at'); await p.waitForTimeout(300);
  const seq = [];
  for (let i = 0; i < 4; i++) { seq.push(await p.$eval('.density-btn', e => e.textContent + '/' + e.title)); await p.click('.density-btn'); await p.waitForTimeout(120); }
  console.log('cycle', seq);
  await p.evaluate(() => { location.hash = '#layout'; }); await p.waitForTimeout(300);
  await p.evaluate(() => { S.ws.view = 'home'; S.ws.homeLayout = 'pool'; S.ws.poolView = 'graph'; render(); });
  await p.click('[data-action="graph-all"][data-v="open"]'); await p.waitForTimeout(120);
  console.log('expanded', await p.evaluate(() => Object.values(S.graphOpen).filter(Boolean).length), 'panel nodes', await p.$$eval('#gworld .gnode.panel', es => es.length));
  await p.screenshot({ path: process.argv[4] + '/r47.png' });
  await p.click('[data-action="graph-all"][data-v="close"]'); await p.waitForTimeout(120);
  console.log('collapsed', await p.evaluate(() => Object.values(S.graphOpen).filter(Boolean).length), 'panel nodes', await p.$$eval('#gworld .gnode.panel', es => es.length));
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
