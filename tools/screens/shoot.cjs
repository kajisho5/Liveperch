// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge, feeds it one
// scene's latest update, and takes screenshots in English and Japanese.
// usage: node shoot.cjs <scenes dir> <out dir> <base url> [scale]
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [scenesDir, outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

const names = {
  en: { main: 'Main', note: 'Example Live', longName: 'Main encoder, second-floor stage, camera 1 to 4 mix', longNote: 'Example Live, Sample Venue A main room (backup line through the second router)' },
  ja: { main: 'メイン', note: 'Example Live', longName: 'メインのエンコーダー（2階ステージ、カメラ1〜4のミックス）', longNote: 'Example Live、サンプル会場A の大ホール（予備回線、2台めのルーター経由）' },
};

function bridge(units, update) {
  return `
    window.__listeners = [];
    window.__callbacks = {};
    let next = 1;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback(cb) { const id = next++; window.__callbacks[id] = cb; return id; },
      async invoke(cmd, args) {
        if (cmd === 'plugin:event|listen') { window.__listeners.push(args); return next++; }
        if (cmd === 'plugin:event|unlisten') return null;
        if (cmd === 'units') return ${JSON.stringify(units)};
        if (cmd === 'start_problems') return [];
        throw new Error('not in the stand-in: ' + cmd);
      },
    };
    window.__emit = (payload) => {
      for (const { event, handler } of window.__listeners) if (event === 'unit-update') window.__callbacks[handler]?.({ event, id: 1, payload });
    };
    window.__update = ${JSON.stringify(update)};
  `;
}

(async () => {
  const browser = await chromium.launch();
  const scenes = fs.readdirSync(scenesDir).filter((f) => f.endsWith('.json')).sort();
  for (const file of scenes) {
    const id = path.basename(file, '.json');
    const update = { id: 1, ...JSON.parse(fs.readFileSync(path.join(scenesDir, file), 'utf8')) };
    for (const lang of ['en', 'ja']) {
      const n = names[lang];
      const worst = id === 'worst';
      const units = {
        units: [{ id: 1, name: worst ? n.longName : n.main, address: update.snapshot.address, destination_note: worst ? n.longNote : n.note }],
        max: 4,
        full: false,
        can_change: true,
      };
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
      await page.addInitScript(bridge(units, update));
      await page.goto(base);
      await page.waitForFunction(() => window.__listeners.some((l) => l.event === 'unit-update'));
      await page.evaluate(() => window.__emit(window.__update));
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(200);
      const out = path.join(outDir, `${id}-${lang}@${scale}x.png`);
      await page.screenshot({ path: out });
      if (errors.length) console.log(id, lang, errors);
      await context.close();
    }
  }
  await browser.close();
})();
