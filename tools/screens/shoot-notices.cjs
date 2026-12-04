// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge, goes to the
// notices screen, and takes screenshots in English and Japanese (issue #14).
// usage: node shoot-notices.cjs <out dir> <base url> [scale]
//
// The stand-in keeps the two settings (both off at the start, as in the app) and can refuse to
// save them, to show what the screen says then.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

/** Each scene: whether saving fails, and which settings to turn on. */
const scenes = [
  { id: 'p10-off', refuse: false, turn: [] },
  { id: 'p10-on', refuse: false, turn: [0, 1] },
  { id: 'p10-not-saved', refuse: true, turn: [0] },
];

function bridge(refuse) {
  return `
    window.__callbacks = {};
    let next = 1;
    const settings = { sound: false, tray: false };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback(cb) { const id = next++; window.__callbacks[id] = cb; return id; },
      async invoke(cmd, args) {
        if (cmd === 'plugin:event|listen') return next++;
        if (cmd === 'plugin:event|unlisten') return null;
        if (cmd === 'units') return { units: [], max: 4, full: false, can_change: true };
        if (cmd === 'start_problems') return [];
        if (cmd === 'settings') return { ...settings };
        if (cmd === 'set_settings') {
          if (${refuse}) throw { kind: 'not_saved', detail: 'Access is denied. (os error 5)' };
          Object.assign(settings, args.next);
          return null;
        }
        throw new Error('not in the stand-in: ' + cmd);
      },
    };
  `;
}

(async () => {
  const browser = await chromium.launch();
  const words = { en: { notices: 'Notices', on: 'On' }, ja: { notices: '知らせ', on: '入' } };
  for (const lang of ['en', 'ja']) {
    const w = words[lang];
    for (const scene of scenes) {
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
      await page.addInitScript(bridge(scene.refuse));
      await page.goto(base);
      await page.getByRole('button', { name: w.notices, exact: true }).click();
      for (const i of scene.turn) {
        await page.getByRole('radiogroup').nth(i).getByRole('radio', { name: w.on, exact: true }).click();
        await page.waitForTimeout(100);
      }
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
