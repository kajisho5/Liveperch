// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge, goes to the
// record screen, and takes screenshots in English and Japanese (issue #15).
// usage: node shoot-record.cjs <history dir> <scenes dir> <out dir> <base url> [scale]
//
// The stand-in answers the record screen with what the core made of a record of the fake unit
// (`cargo run -p liveperch-core --example history`), and "Save as CSV" and "Save a report" with
// a made-up place.
// The top right shows the unit now: the scene's latest update (`--example screens`), as in the app.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [historyDir, scenesDir, outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

const names = { en: 'Main', ja: 'メイン' };
const read = (name) => JSON.parse(fs.readFileSync(path.join(historyDir, `${name}.json`), 'utf8'));

/** Each scene: what `record_view` answers, and which "Save" button is pressed, if any. */
const scenes = [
  { id: 'p6-record', history: 'p4-flushing', save: false },
  { id: 'p6-not-read', history: 'p8a-not-read', save: false },
  { id: 'p6-saved', history: 'p4-flushing', save: 'csv' },
  { id: 'p6-report-saved', history: 'p4-flushing', save: 'report' },
  { id: 'p6-no-record', history: null, save: false },
];

function bridge(history, lang, update) {
  return `
    window.__listeners = [];
    window.__update = ${JSON.stringify(update)};
    window.__callbacks = {};
    let next = 1;
    const history = ${JSON.stringify(history)};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback(cb) { const id = next++; window.__callbacks[id] = cb; return id; },
      async invoke(cmd, args) {
        if (cmd === 'plugin:event|listen') { window.__listeners.push(args); return next++; }
        if (cmd === 'plugin:event|unlisten') return null;
        if (cmd === 'units') return { units: [{ id: 1, name: ${JSON.stringify(names[lang])}, address: '192.0.2.21', destination_note: 'Example Live' }], max: 4, full: false, can_change: true };
        if (cmd === 'start_problems') return [];
        if (cmd === 'record_view') {
          if (history === null) throw { kind: 'no_record' };
          return history;
        }
        if (cmd === 'save_csv') return 'C:\\\\Users\\\\example\\\\Documents\\\\liveperch-20261204T092025Z-192.0.2.21.csv';
        if (cmd === 'save_report') return 'C:\\\\Users\\\\example\\\\Documents\\\\liveperch-20261204T092025Z-192.0.2.21.html';
        throw new Error('not in the stand-in: ' + cmd);
      },
    };
  `;
}

(async () => {
  const browser = await chromium.launch();
  const words = { en: { record: 'Record', csv: 'Save as CSV', report: 'Save a report' }, ja: { record: '記録', csv: 'CSV で保存', report: '報告を保存' } };
  for (const lang of ['en', 'ja']) {
    const w = words[lang];
    for (const scene of scenes) {
      const history = scene.history === null ? null : { ...read(scene.history), unit_name: names[lang] };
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
      const update = { id: 1, ...JSON.parse(fs.readFileSync(path.join(scenesDir, `${scene.history ?? 'p1-calm'}.json`), 'utf8')) };
      await page.addInitScript(bridge(history, lang, update));
      await page.goto(base);
      await page.waitForFunction(() => window.__listeners.some((l) => l.event === 'unit-update'));
      await page.evaluate(() => {
        for (const { event, handler } of window.__listeners)
          if (event === 'unit-update') window.__callbacks[handler]?.({ event, id: 1, payload: window.__update });
      });
      await page.getByRole('button', { name: w.record, exact: true }).click();
      await page.waitForTimeout(200);
      if (scene.save) await page.getByRole('button', { name: w[scene.save], exact: true }).click();
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      await page.screenshot({ path: path.join(outDir, `${scene.id}-${lang}@${scale}x.png`) });
      if (errors.length) console.log(scene.id, lang, errors);
      await context.close();
    }
  }
  await browser.close();
})();
