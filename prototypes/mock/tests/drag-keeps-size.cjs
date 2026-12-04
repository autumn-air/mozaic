const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1000 } });
  p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + process.argv[3] + '#layout'); await p.waitForTimeout(300);
  await p.click('.lrail [data-action="rail-flow"][data-v="fin"]'); await p.waitForTimeout(150);
  const h = await (await p.$('#world [data-tp="d"] [data-resize]')).boundingBox();
  await p.mouse.move(h.x + 4, h.y + 4); await p.mouse.down(); await p.mouse.move(h.x + 90, h.y + 70, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(150);
  const before = await p.evaluate(() => S.lay.size.d);
  const hd = await (await p.$('#world [data-tp="d"] header')).boundingBox();
  await p.mouse.move(hd.x + 60, hd.y + 10); await p.mouse.down(); await p.mouse.move(hd.x + 160, hd.y + 60, { steps: 6 }); await p.mouse.up(); await p.waitForTimeout(150);
  const after = await p.evaluate(() => [S.lay.size.d, S.lay.pos.d]);
  console.log('size before move', before, 'after', after[0], 'pos', after[1].map(Math.round));
  if (JSON.stringify(before) !== JSON.stringify(after[0])) errs.push('size changed on move');
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
