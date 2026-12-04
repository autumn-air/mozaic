const { chromium } = require(process.argv[2]);
(async () => {
  const b = await chromium.launch(); const errs = [];
  const p = await b.newPage({ viewport: { width: 1400, height: 1300 } });
  p.on('pageerror', e => errs.push(e.message));
  const step = async (l, fn) => { try { await fn(); await p.waitForTimeout(150); } catch (e) { errs.push(l + ': ' + e.message.split('\n')[0]); } };
  await p.goto('file://' + process.argv[3] + '#at'); await p.waitForTimeout(300);
  console.log('inline plan', !!(await p.$('.at-stream .inline-plan .plan-card')));
  await step('comment', () => p.click('.inline-plan [data-action="comment"] >> nth=0', { force: true }));
  await step('approve', () => p.click('.inline-plan [data-action="approve"]'));
  console.log('approved', await p.evaluate(() => S.agent.approved));
  await (await p.$('.inline-plan')).screenshot({ path: process.argv[4] + '/r36.png' });
  console.log(errs.join('\n') || 'NO_ERRORS'); await b.close();
})();
