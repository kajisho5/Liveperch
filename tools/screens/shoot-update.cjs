// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge and takes
// screenshots of the line about new versions on the main screen and of the update screen, in
// English and Japanese (issue #19).
// usage: node shoot-update.cjs <scenes dir> <out dir> <base url> [scale]
//
// The main screen is fed a scene played by the fake unit (cargo run -p liveperch-client --example
// screens): `p13-idle` for the line, `p1-calm` to see that the line waits while streaming. What
// the app knows about new versions is made up here, in the shape the app sends
// (src-tauri/src/updates.rs). Nothing is asked of GitHub.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [scenesDir, outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

// 2026-12-07 10:00 and 2026-12-08 9:41 in Japan.
const published = 1796605200000;
const lastAt = 1796690460000;
const release = (version, file) => ({ version, published, page: `https://github.com/kajisho5/Liveperch/releases/tag/v${version}`, file });
const base0 = { consent: 'allowed', last_at: lastAt, cannot_look: null, asking: false, from_copy: false, not_saved: null, version: '0.2.0', os: 'windows' };

/** Each shot: the scene to feed, what the app sends, and which screen to open. */
const shots = [
  { id: 'p15-line-ask', scene: 'p13-idle', shown: { ...base0, consent: 'not_asked', last_at: null, cannot_look: 'not_allowed', outcome: { kind: 'not_yet' } } },
  { id: 'p15-line-newer', scene: 'p13-idle', shown: { ...base0, outcome: { kind: 'newer', release: release('0.3.0', 'Liveperch_0.3.0_x64-setup.exe'), major: false } } },
  // Not kept as a mock-up: the line waits while the unit streams.
  { id: 'p15-waits-while-streaming', scene: 'p1-calm', shown: { ...base0, cannot_look: 'on_air', outcome: { kind: 'newer', release: release('0.3.0', 'Liveperch_0.3.0_x64-setup.exe'), major: false } } },
  { id: 'p16-update-ask', scene: 'p13-idle', open: 'line', shown: { ...base0, consent: 'not_asked', last_at: null, cannot_look: 'not_allowed', outcome: { kind: 'not_yet' } } },
  { id: 'p16-update-newer', scene: 'p13-idle', open: 'line', shown: { ...base0, outcome: { kind: 'newer', release: release('0.3.0', 'Liveperch_0.3.0_x64-setup.exe'), major: false } } },
  { id: 'p16-update-major', scene: 'p13-idle', open: 'line', shown: { ...base0, os: 'macos', version: '0.9.3', outcome: { kind: 'newer', release: release('1.0.0', 'Liveperch_1.0.0_aarch64.dmg'), major: true } } },
  {
    id: 'p16-update-failed',
    scene: 'p1-calm',
    open: 'about',
    shown: { ...base0, cannot_look: 'on_air', outcome: { kind: 'failed', why: 'could not reach GitHub: dns error: failed to lookup address information' } },
  },
  { id: 'p16-update-limited', scene: 'p13-idle', open: 'about', shown: { ...base0, outcome: { kind: 'limited' } } },
  // Not kept as a mock-up: the "Updates" button on the About screen.
  { id: 'p15-about', scene: 'p13-idle', open: 'about-only', shown: { ...base0, outcome: { kind: 'up_to_date' } } },
  { id: 'p16-update-up-to-date', scene: 'p13-idle', open: 'about', shown: { ...base0, outcome: { kind: 'up_to_date' } } },
];

function bridge(units, update, shown) {
  return `
    window.__listeners = [];
    window.__callbacks = {};
    window.__calls = [];
    let next = 1;
    const shown = ${JSON.stringify(shown)};
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback(cb) { const id = next++; window.__callbacks[id] = cb; return id; },
      async invoke(cmd, args) {
        window.__calls.push(cmd);
        if (cmd === 'plugin:event|listen') { window.__listeners.push(args); return next++; }
        if (cmd === 'plugin:event|unlisten') return null;
        if (cmd === 'plugin:app|version') return shown.version;
        if (cmd === 'units') return ${JSON.stringify(units)};
        if (cmd === 'start_problems') return [];
        if (cmd === 'self_check') return { check: { checked_at: 0, units: { kind: 'ok' }, settings: { kind: 'ok' }, records: { kind: 'writable' }, old_records_problem: null }, check_troubles: 0, crashes: { records: [], unreadable: 0, unseen: 0 } };
        if (cmd === 'update_shown') return shown;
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
  const words = {
    en: { line: /Version 0\.3\.0 is out|Choose whether Liveperch looks/, see: ['See', 'Updates'], about: 'About', updates: 'Updates' },
    ja: { line: /バージョン 0\.3\.0 があります|確かめるかどうか/, see: ['内容を見る', '更新'], about: 'このアプリについて', updates: '更新' },
  };
  let failed = false;
  for (const lang of ['en', 'ja']) {
    const w = words[lang];
    for (const shot of shots) {
      const update = { id: 1, ...JSON.parse(fs.readFileSync(path.join(scenesDir, `${shot.scene}.json`), 'utf8')) };
      const units = { units: [{ id: 1, name: lang === 'ja' ? 'メイン' : 'Main', address: update.snapshot.address, destination_note: 'Example Live' }], max: 4, full: false, can_change: true };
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
      await page.addInitScript(bridge(units, update, shot.shown));
      await page.goto(base);
      await page.waitForFunction(() => window.__listeners.some((l) => l.event === 'unit-update'));
      await page.evaluate(() => window.__emit(window.__update));
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);

      // What must hold, whatever the picture shows.
      const header = await page.locator('header').innerText();
      if (shot.id === 'p15-waits-while-streaming' && w.line.test(header)) errors.push('the line shows while streaming');
      if (shot.id.startsWith('p15-line') && !w.line.test(header)) errors.push('the line does not show while Idle');

      if (shot.open === 'line') {
        await page.locator('header').getByRole('button').filter({ hasText: new RegExp(`^(${w.see.join('|')})$`) }).click();
      } else if (shot.open === 'about-only') {
        await page.getByRole('button', { name: w.about, exact: true }).click();
      } else if (shot.open === 'about') {
        await page.getByRole('button', { name: w.about, exact: true }).click();
        await page.waitForTimeout(200);
        await page.getByRole('button', { name: w.updates, exact: true }).click();
      }
      await page.waitForTimeout(200);
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.mouse.move(0, 0);
      await page.waitForTimeout(200);
      // Nothing may run out of the window sideways.
      const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
      if (wide) errors.push('the page is wider than the window');
      await page.screenshot({ path: path.join(outDir, `${shot.id}-${lang}@${scale}x.png`) });
      if (errors.length) {
        failed = true;
        console.log(shot.id, lang, errors);
      }
      await context.close();
    }
  }
  await browser.close();
  process.exit(failed ? 1 : 0);
})();
