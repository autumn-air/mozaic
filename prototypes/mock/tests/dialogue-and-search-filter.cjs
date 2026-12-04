const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1400 } });
  p.on('pageerror', e => errs.push(e.message));
  const t = (k, v) => console.log(k, v);
  await p.goto('file://' + process.argv[3] + '#at'); await p.waitForTimeout(300);
  await p.click('#at-inline');
  for (const q of ['why is the build slow', 'and what about tests', 'thanks']) { await p.keyboard.type('@'); await p.keyboard.type(q); await p.keyboard.press('Enter'); await p.waitForTimeout(80); await p.keyboard.press('Backspace'); }
  await p.keyboard.type('@another'); await p.keyboard.press('Enter'); await p.waitForTimeout(80);
  t('dialogues', await p.$$eval('.at-agent.dialogue', es => es.map(e => e.querySelectorAll('.msg.you').length)));
  await p.screenshot({ path: process.argv[4] + '/r55a.png', fullPage: true });
  await p.keyboard.press('Backspace');
  await p.keyboard.type('ls'); await p.keyboard.press('Enter'); await p.keyboard.type('@after shell'); await p.keyboard.press('Enter'); await p.waitForTimeout(80);
  t('dialogues after shell', await p.$$eval('.at-agent.dialogue', es => es.map(e => e.querySelectorAll('.msg.you').length)));
  await p.keyboard.press('Backspace');
  await p.keyboard.type('?'); await p.keyboard.type('npm');
  await p.waitForTimeout(100);
  t('visible blocks', await p.$$eval('.at-stream [data-blk]', es => es.filter(e => e.offsetParent).map(e => e.dataset.blk)));
  t('chapters', await p.$$eval('.at-stream .chapter', es => es.map(e => e.querySelector('b').textContent)));
  t('search line', await p.$eval('.search-line', e => e.textContent));
  t('dialogues visible', await p.$$eval('.at-agent.dialogue', es => es.filter(e => e.offsetParent).length));
  await p.screenshot({ path: process.argv[4] + '/r55b.png', fullPage: true });
  for (let i = 0; i < 4; i++) await p.keyboard.press('Backspace');
  t('restored chapters', await p.$$eval('.at-stream .chapter', es => es.length));
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
