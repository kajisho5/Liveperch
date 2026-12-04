// Opens the built window (dist) in Chromium with a stand-in for the Tauri bridge, goes to the
// units screen, and takes screenshots in English and Japanese (issue #13).
// usage: node shoot-units.cjs <trials.json> <out dir> <base url> [scale]
//
// The stand-in keeps the list of units and answers "Test" with what the core judged of the fake
// unit (trials.json, from `cargo run -p liveperch-client --example trials`). Whether a typed
// address is refused is also the core's answer, from the same file.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const [trialsFile, outDir, base, scaleArg] = process.argv.slice(2);
const scale = Number(scaleArg || 1);
const trials = JSON.parse(fs.readFileSync(trialsFile, 'utf8'));
fs.mkdirSync(outDir, { recursive: true });

const names = {
  en: { main: 'Main', backup: 'Backup', third: 'Stage B', fourth: 'Spare', note: 'Example Live', noteB: 'Example Live B' },
  ja: { main: 'メイン', backup: 'バックアップ', third: 'ステージB', fourth: '予備', note: 'Example Live', noteB: 'Example Live B' },
};

/** Each scene: the units at the start (with what "Test" finds for each), and what to do. */
function scenes(n) {
  const main = { name: n.main, address: '192.0.2.21', destination_note: n.note, finds: 'read' };
  const backup = (finds) => ({ name: n.backup, address: '192.0.2.22', destination_note: n.noteB, finds });
  return [
    { id: 'p5-read', units: [main], steps: [['test']] },
    { id: 'p5-not-reached', units: [main, backup('not_reached')], steps: [['test'], ['pick', 1], ['test']] },
    { id: 'p5-no-reply', units: [main, backup('no_reply')], steps: [['test'], ['pick', 1], ['test']] },
    { id: 'p5-no-rest-api', units: [main, backup('no_rest_api')], steps: [['test'], ['pick', 1], ['test']] },
    {
      id: 'p5-fifth-unit',
      units: [
        main,
        backup('read'),
        { name: n.third, address: '192.0.2.23', destination_note: n.note, finds: 'read' },
        { name: n.fourth, address: '192.0.2.24', destination_note: n.noteB, finds: 'read' },
      ],
      steps: [['test']],
    },
    { id: 'p5-outside-lan', units: [main], steps: [['test'], ['add'], ['type', 0, n.backup], ['type', 1, '203.0.113.5'], ['enter', 1]] },
    { id: 'p5-name', units: [main], steps: [['test'], ['add'], ['type', 0, n.backup], ['type', 1, 'encoder.local'], ['enter', 1]] },
  ];
}

function bridge(units, trials) {
  return `
    window.__callbacks = {};
    let next = 1;
    const trials = ${JSON.stringify(trials)};
    const units = ${JSON.stringify(units)}.map((u, i) => ({ id: i + 1, ...u }));
    let nextId = units.length + 1;
    const shown = () => ({
      units: units.map(({ finds, ...u }) => u),
      max: 4,
      full: units.length >= 4,
      can_change: true,
    });
    const refusal = (text) => trials.address_refusals[text.trim()] ?? null;
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      transformCallback(cb) { const id = next++; window.__callbacks[id] = cb; return id; },
      async invoke(cmd, args) {
        if (cmd === 'plugin:event|listen') return next++;
        if (cmd === 'plugin:event|unlisten') return null;
        if (cmd === 'units') return shown();
        if (cmd === 'start_problems') return [];
        if (cmd === 'add_unit') {
          const r = refusal(args.addressText);
          if (r) throw { kind: 'address', refusal: r };
          if (units.length >= 4) throw { kind: 'register', refusal: 'full' };
          units.push({ id: nextId, name: args.name, address: args.addressText.trim(), destination_note: args.destinationNote, finds: 'read' });
          return nextId++;
        }
        if (cmd === 'change_unit') {
          const r = refusal(args.addressText);
          if (r) throw { kind: 'address', refusal: r };
          const u = units.find((u) => u.id === args.id);
          Object.assign(u, { name: args.name, address: args.addressText.trim(), destination_note: args.destinationNote });
          return null;
        }
        if (cmd === 'test_unit') {
          await new Promise((r) => setTimeout(r, 50));
          return trials[units.find((u) => u.id === args.id).finds];
        }
        throw new Error('not in the stand-in: ' + cmd);
      },
    };
  `;
}

(async () => {
  const browser = await chromium.launch();
  const words = { en: { units: 'Units', test: 'Test', add: 'Add a unit' }, ja: { units: '本体', test: '試す', add: '本体を足す' } };
  for (const lang of ['en', 'ja']) {
    const w = words[lang];
    for (const scene of scenes(names[lang])) {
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
      await page.addInitScript(bridge(scene.units, trials));
      await page.goto(base);
      await page.getByRole('button', { name: w.units, exact: true }).click();
      const boxes = page.locator('input');
      for (const [what, a, b] of scene.steps) {
        if (what === 'test') await page.getByRole('button', { name: w.test, exact: true }).click();
        if (what === 'pick') await page.locator('aside button[aria-current]').nth(a).click();
        if (what === 'add') await page.getByRole('button', { name: w.add, exact: true }).click();
        if (what === 'type') await boxes.nth(a).fill(b);
        if (what === 'enter') await boxes.nth(a).press('Enter');
        await page.waitForTimeout(150);
      }
      // Out of the boxes, so no focus ring is in the picture.
      await page.evaluate(() => document.activeElement?.blur?.());
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      const out = path.join(outDir, `${scene.id}-${lang}@${scale}x.png`);
      await page.screenshot({ path: out });
      if (errors.length) console.log(scene.id, lang, errors);
      await context.close();
    }
  }
  await browser.close();
})();
