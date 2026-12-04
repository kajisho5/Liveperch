// Opens the built page (site/, issue #36) and takes screenshots in English and Japanese, at a
// desktop and a phone width: the top after the cache animation has played, and the whole page.
// It fails if the page fetches anything from another host.
// usage: node shoot-site.cjs <out dir> <base url> [scale]
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });
const origin = new URL(base).origin;

(async () => {
  const browser = await chromium.launch();
  const outside = [];
  for (const [width, height, tag] of [[1440, 900, 'desktop'], [390, 844, 'phone']]) {
    for (const lang of ['en', 'ja']) {
      const context = await browser.newContext({
        viewport: { width, height },
        deviceScaleFactor: scale,
        locale: lang === 'ja' ? 'ja-JP' : 'en-US',
        hasTouch: tag === 'phone',
        isMobile: tag === 'phone',
      });
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', (e) => errors.push(String(e)));
      page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
      page.on('request', (r) => { if (new URL(r.url()).origin !== origin) outside.push(r.url()); });
      await page.goto(new URL(lang === 'ja' ? 'ja/' : '', base).href, { waitUntil: 'networkidle' });
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(3000);
      const name = (n) => path.join(outDir, `site-${tag}-${n}-${lang}@${scale}x.png`);
      await page.screenshot({ path: name('top') });
      // Scroll through once so the lazily loaded picture arrives, then take the whole page with
      // the finished animation (a full-page capture resizes the view, which restarts it).
      for (let y = 0; y < (await page.evaluate(() => document.body.scrollHeight)); y += height / 2) {
        await page.evaluate((top) => window.scrollTo(0, top), y);
        await page.waitForTimeout(100);
      }
      await page.evaluate(() => window.scrollTo(0, 0));
      await page.waitForLoadState('networkidle');
      await page.screenshot({ path: name('full'), fullPage: true, animations: 'disabled' });
      const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
      if (wide) errors.push('the page is wider than the screen');
      if (errors.length) console.log(tag, lang, errors);
      await context.close();
    }
  }
  await browser.close();
  if (outside.length) {
    console.log('fetched from another host:', [...new Set(outside)]);
    process.exit(1);
  }
})();
