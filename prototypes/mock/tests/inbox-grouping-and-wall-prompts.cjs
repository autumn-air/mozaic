const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1000 } });
  p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + process.argv[3] + '#layout'); await p.waitForTimeout(300);
  await p.click('.lrail [data-action="rail-flow"][data-v="fin"]'); await p.waitForTimeout(200);
  await p.click('[data-action="inbox-toggle"]'); await p.waitForTimeout(150);
  console.log('groups', await p.$$eval('.notif-pop .np-group', es => es.map(e => e.querySelector('.np-head').textContent + ' :: ' + e.querySelectorAll('.sig-row').length)));
  await p.screenshot({ path: process.argv[4] + '/r48.png', clip: { x: 900, y: 80, width: 480, height: 400 } });
  await p.keyboard.press('Escape');
  console.log('fin canvas has prompt', !!(await p.$('.gsugg')));
  await p.click('[data-action="wall"]'); await p.waitForTimeout(150);
  await p.dblclick('[data-wall-peek="0"] .name'); await p.waitForTimeout(150);
  console.log('peek has prompt', !!(await p.$('.gsugg')), 'peek has picker', !!(await p.$('.inc-picker')));
  await p.hover('.lrail [data-v="fin"]'); await p.waitForTimeout(200);
  console.log('rail hover still single list', await p.$$eval('.notif-pop .np-group', es => es.length), await p.$$eval('.notif-pop .sig-row', es => es.length));
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
