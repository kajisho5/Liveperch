// Renders the tray marks: the small white (or black) symbol with the state's shape in the
// lower right, cut out of the symbol so the shape reads at 16 px. Transparent background.
const { chromium } = require('playwright');
const out = process.argv[2];
const symbol = `<path d="M26 184H230" fill="none" stroke="#fff" stroke-width="40" stroke-linecap="round"/><path d="M116 76V118" fill="none" stroke="#fff" stroke-width="104" stroke-linecap="round"/><path d="M150 34 236 66 150 98Z" fill="#fff"/><path d="M98 150 88 224" fill="none" stroke="#fff" stroke-width="40" stroke-linecap="round"/>`;
const cx = 194, cy = 194;
const shapes = {
  plain: { cut: '', badge: '' },
  look_at_this: {
    cut: `<circle cx="${cx}" cy="${cy}" r="76" fill="#000"/>`,
    badge: `<mask id="b"><rect width="256" height="256" fill="#fff"/><line x1="${cx}" y1="${cy - 34}" x2="${cx}" y2="${cy + 8}" stroke="#000" stroke-width="22" stroke-linecap="round"/><circle cx="${cx}" cy="${cy + 32}" r="12" fill="#000"/></mask><circle cx="${cx}" cy="${cy}" r="60" fill="INK" mask="url(#b)"/>`,
  },
  stopped: {
    cut: `<circle cx="${cx}" cy="${cy}" r="76" fill="#000"/>`,
    badge: `<mask id="b"><rect width="256" height="256" fill="#fff"/><path d="M${cx - 24} ${cy - 24} L${cx + 24} ${cy + 24} M${cx + 24} ${cy - 24} L${cx - 24} ${cy + 24}" stroke="#000" stroke-width="22" stroke-linecap="round"/></mask><circle cx="${cx}" cy="${cy}" r="60" fill="INK" mask="url(#b)"/>`,
  },
  not_yet: {
    cut: `<circle cx="${cx}" cy="${cy}" r="76" fill="#000"/>`,
    badge: `<circle cx="${cx}" cy="${cy}" r="50" fill="none" stroke="INK" stroke-width="20" stroke-dasharray="30 22"/>`,
  },
};
(async () => {
  const b = await chromium.launch();
  for (const [name, s] of Object.entries(shapes)) for (const colour of ['white', 'black']) for (const px of [32]) {
    const fill = colour === 'white' ? '#FFFFFF' : '#000000';
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${px}" height="${px}" viewBox="0 0 256 256"><defs><mask id="m"><rect width="256" height="256" fill="#fff"/>${s.cut}</mask></defs><g style="color:${fill}"><g mask="url(#m)" fill="${fill}" stroke="${fill}">${symbol.replaceAll('#fff', fill)}</g><g>${s.badge.replaceAll('INK', fill)}</g></g></svg>`;
    const p = await b.newPage({ viewport: { width: px, height: px } });
    await p.setContent(`<html><body style="margin:0;background:transparent">${svg}</body></html>`);
    await p.screenshot({ path: `${out}/${name}-${colour}.png`, omitBackground: true });
    await p.close();
  }
  // A sheet to look at: each mark at 16 and 32 px on a dark and a light taskbar.
  const p = await b.newPage({ viewport: { width: 560, height: 200 }, deviceScaleFactor: 2 });
  const fs = require('fs');
  const img = (n, c, px) => `<img width="${px}" height="${px}" src="data:image/png;base64,${fs.readFileSync(`${out}/${n}-${c}.png`).toString('base64')}">`;
  const row = (bg, c) => `<div style="background:${bg};display:flex;gap:28px;align-items:center;padding:14px 20px">${Object.keys(shapes).map((n) => img(n, c, 16) + img(n, c, 32)).join('<span style="width:10px"></span>')}</div>`;
  await p.setContent(`<html><body style="margin:0">${row('#202020', 'white')}${row('#EEEEEE', 'black')}</body></html>`);
  await p.screenshot({ path: `${out}/sheet.png` });
  await b.close();
})();
