// Opens reports the core wrote (`cargo run -p liveperch-core --example history`) in Chromium,
// says whether the browser asked for anything, and takes screenshots on screen and as printed
// (issue #16).
// usage: node shoot-report.cjs <out dir> <scale> <report.html>...
//
// For each report: `<name>@<scale>x.png` (the page on screen), `<name>-print@<scale>x.png` (as
// printed, with "For" left empty), `<name>-for@<scale>x.png` (with a made-up name typed into
// "For"), and `<name>.pdf` (printed on A4, to see where the pages break).
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [outDir, scaleArg, ...reports] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

(async () => {
  const browser = await chromium.launch();
  let asked = 0;
  for (const report of reports) {
    const name = path.basename(report, '.html');
    const context = await browser.newContext({ viewport: { width: 900, height: 800 }, deviceScaleFactor: scale });
    const page = await context.newPage();
    const requests = [];
    page.on('request', (r) => {
      // The page itself is the only thing it may ask for; fonts inside it are `data:`.
      if (r.url() !== 'file://' + path.resolve(report) && !r.url().startsWith('data:')) requests.push(r.url());
    });
    const blocked = [];
    page.on('console', (m) => { if (m.type() === 'error') blocked.push(m.text()); });
    await page.goto('file://' + path.resolve(report));
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(outDir, `${name}@${scale}x.png`), fullPage: true });

    await page.emulateMedia({ media: 'print' });
    await page.screenshot({ path: path.join(outDir, `${name}-print@${scale}x.png`), fullPage: true });
    await page.pdf({ path: path.join(outDir, `${name}.pdf`), format: 'A4', printBackground: true, preferCSSPageSize: true });

    await page.emulateMedia({ media: 'screen' });
    await page.click('.for');
    await page.keyboard.type(name.endsWith('-ja') ? 'サンプル会場A 御中' : 'Example Live, Sample Venue A');
    await page.evaluate(() => document.activeElement?.blur?.());
    await page.emulateMedia({ media: 'print' });
    await page.screenshot({ path: path.join(outDir, `${name}-for@${scale}x.png`), fullPage: true });

    console.log(`${name}: ${requests.length} requests${requests.length ? ' ' + requests.join(' ') : ''}; ${blocked.length} console errors${blocked.length ? ' ' + blocked.join(' ') : ''}`);
    asked += requests.length;
    await context.close();
  }
  await browser.close();
  process.exit(asked ? 1 : 0);
})();
