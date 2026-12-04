// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge and takes
// screenshots of Liveperch's notice about itself on the main screen and of the self-check screen,
// in English and Japanese (issue #19).
// usage: node shoot-check.cjs <scenes dir> <out dir> <base url> [scale]
//
// The main screen is fed a scene played by the fake unit (cargo run -p liveperch-client --example
// screens): `p13-idle` for the notice, `p1-calm` to see that the notice waits while streaming.
// What the self-check found and the crash records are made up here, in the shapes the core sends
// (crates/core/src/selfcheck.rs and crash.rs).
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [scenesDir, outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
fs.mkdirSync(outDir, { recursive: true });

// 2026-12-03 21:14 and 2026-12-04 9:41 in Japan.
const crashAt = 1796300040000;
const checkedAt = 1796344860000;
const allOk = { checked_at: checkedAt, units: { kind: 'ok' }, settings: { kind: 'ok' }, records: { kind: 'writable' }, old_records_problem: null };
const record = (at, message, location) => ({ format: 1, at, app_version: '0.2.0', os: 'windows x86_64', message, location });
const records = [
  record(crashAt, "called `Option::unwrap()` on a `None` value", 'crates/core/src/history.rs:212:31'),
  record(crashAt - 26 * 3600e3, 'index out of bounds: the len is 0 but the index is 0', 'crates/core/src/screen.rs:88:9'),
  record(crashAt - 3 * 86400e3, 'could not write ~\\AppData\\Roaming\\Liveperch\\records\\1.jsonl: Access is denied. (os error 5)', 'src-tauri/src/main.rs:301:14'),
  record(crashAt - 9 * 86400e3, 'attempt to subtract with overflow', 'crates/core/src/monitor.rs:140:22'),
];

/** Each shot: the scene to feed, what the core sends, and which screen to open. */
const shots = [
  { id: 'p13-own-crash', scene: 'p13-idle', check: allOk, crashes: { records: records.slice(0, 1), unreadable: 0, unseen: 1 } },
  {
    id: 'p13-own-check',
    scene: 'p13-idle',
    check: { ...allOk, units: { kind: 'used_copy', why: 'expected value at line 1 column 1', kept_as: 'units.json.damaged', copy_saved_at: checkedAt - 86400e3 } },
    crashes: { records: [], unreadable: 0, unseen: 0 },
  },
  // Not kept as a mock-up: shows that the notice waits while the unit streams.
  { id: 'p13-waits-while-streaming', scene: 'p1-calm', check: allOk, crashes: { records: records.slice(0, 1), unreadable: 0, unseen: 1 } },
  { id: 'p14-check-ok', scene: 'p13-idle', check: allOk, crashes: { records: [], unreadable: 0, unseen: 0 }, open: true },
  {
    id: 'p14-check-found',
    scene: 'p13-idle',
    check: {
      ...allOk,
      units: { kind: 'used_copy', why: 'expected value at line 1 column 1', kept_as: 'units.json.damaged', copy_saved_at: checkedAt - 86400e3 },
      settings: { kind: 'missing' },
      records: { kind: 'not_writable', detail: 'Access is denied. (os error 5)' },
    },
    crashes: { records, unreadable: 1, unseen: 2 },
    open: true,
    write: true,
  },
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
        if (cmd === 'units') return ${JSON.stringify(units)};
        if (cmd === 'start_problems') return [];
        if (cmd === 'self_check') return shown;
        if (cmd === 'crashes_seen') { shown.crashes.unseen = 0; return null; }
        if (cmd === 'save_check_report') return 'C:\\\\Users\\\\sample\\\\Documents\\\\liveperch-check.txt';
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
  const words = { en: { check: 'Self-check', write: 'Write to a file', back: 'Back' }, ja: { check: '自己点検', write: 'ファイルに書き出す', back: '戻る' } };
  let failed = false;
  for (const lang of ['en', 'ja']) {
    const w = words[lang];
    for (const shot of shots) {
      const update = { id: 1, ...JSON.parse(fs.readFileSync(path.join(scenesDir, `${shot.scene}.json`), 'utf8')) };
      const units = { units: [{ id: 1, name: lang === 'ja' ? 'メイン' : 'Main', address: update.snapshot.address, destination_note: 'Example Live' }], max: 4, full: false, can_change: true };
      const shown = { check: shot.check, check_troubles: 0, crashes: shot.crashes };
      shown.check_troubles =
        Number(!['ok', 'missing'].includes(shot.check.units.kind)) +
        Number(!['ok', 'missing'].includes(shot.check.settings.kind)) +
        Number(shot.check.records.kind !== 'writable' || shot.check.old_records_problem !== null);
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
      await page.addInitScript(bridge(units, update, shown));
      await page.goto(base);
      await page.waitForFunction(() => window.__listeners.some((l) => l.event === 'unit-update'));
      await page.evaluate(() => window.__emit(window.__update));
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      if (shot.open) {
        // The footer's button (the notice's own button opens the same screen).
        await page.getByRole('button', { name: w.check, exact: true }).last().click();
        await page.waitForTimeout(200);
      }
      if (shot.write) {
        await page.getByRole('button', { name: w.write, exact: true }).click();
        await page.waitForTimeout(200);
      }
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.mouse.move(0, 0);
      await page.waitForTimeout(200);
      await page.screenshot({ path: path.join(outDir, `${shot.id}-${lang}@${scale}x.png`) });

      // What must hold, whatever the picture shows.
      const notice = lang === 'ja' ? /予期せず止まりました|見てほしい点/ : /stopped unexpectedly last time|found one thing|found \d+ things/;
      const header = await page.locator('header').innerText();
      if (shot.id === 'p13-waits-while-streaming' && notice.test(header)) errors.push('the notice shows while streaming');
      if (shot.id.startsWith('p13-own') && !notice.test(header)) errors.push('the notice does not show while Idle');
      if (shot.open) {
        const calls = await page.evaluate(() => window.__calls);
        if (!calls.includes('crashes_seen')) errors.push('opening the screen did not mark the records as seen');
        // Back to the main screen: the notice about the stop is gone once seen.
        await page.getByRole('button', { name: w.back, exact: true }).click();
        await page.waitForTimeout(200);
        const after = await page.locator('header').innerText();
        if (lang === 'en' ? /stopped unexpectedly last time/.test(after) : /予期せず止まりました/.test(after)) errors.push('the notice about the stop stays after it was seen');
      }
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
