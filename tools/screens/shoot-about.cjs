// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge, presses
// "About", and takes screenshots in English and Japanese (issue #18): the screen as it opens,
// with another part chosen, and scrolled to the end of the list.
// usage: node shoot-about.cjs <out dir> <base url> [scale]
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });
const version = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'package.json'), 'utf8')).version;

const bridge = `
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  let next = 1;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback() { return next++; },
    async invoke(cmd) {
      if (cmd === 'plugin:event|listen') return next++;
      if (cmd === 'plugin:event|unlisten') return null;
      if (cmd === 'units') return { units: [], max: 4, full: false, can_change: true };
      if (cmd === 'start_problems') return [];
      if (cmd === 'plugin:app|version') return ${JSON.stringify(version)};
      throw new Error('not in the stand-in: ' + cmd);
    },
  };
`;

(async () => {
  const browser = await chromium.launch();
  const about = { en: 'About', ja: 'このアプリについて' };
  for (const lang of ['en', 'ja']) {
    const context = await browser.newContext({
      viewport: { width: 1200, height: 760 },
      deviceScaleFactor: scale,
      locale: lang === 'ja' ? 'ja-JP' : 'en-US',
      timezoneId: 'Asia/Tokyo',
    });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    await page.addInitScript(bridge);
    await page.goto(base);
    const shot = async (name) => {
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      await page.screenshot({ path: path.join(outDir, `${name}-${lang}@${scale}x.png`) });
    };
    await page.getByRole('button', { name: about[lang], exact: true }).waitFor();
    await shot('p12-entry');
    await page.getByRole('button', { name: about[lang], exact: true }).click();
    await page.locator('tbody tr').first().waitFor();
    await shot('p12-about');
    // Choose a part with more than one licence file, from the keyboard.
    await page.locator('tbody tr', { hasText: 'aho-corasick' }).click();
    await page.keyboard.press('ArrowDown');
    await page.locator('tbody tr', { hasText: 'aho-corasick' }).click();
    await shot('p12-about-chosen');
    await page.locator('tbody tr').last().scrollIntoViewIfNeeded();
    await page.locator('tbody tr').last().click();
    await shot('p12-about-end');
    if (errors.length) console.log(lang, errors);
    await context.close();
  }
  await browser.close();
})();
