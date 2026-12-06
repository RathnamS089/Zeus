// Renders the README artwork in art.html to PNGs with Playwright.
//   node scripts/readme-art/render.js SHOTS_DIR OUT_DIR
// SHOTS_DIR holds raw demo screenshots (scripts/readme-shots.sh makes them).
const path = require('path');
const { chromium } = require('playwright');
const [shots, out] = process.argv.slice(2).map(p => path.resolve(p));
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1700, height: 1200 }, deviceScaleFactor: 1 });
  for (const part of ['banner', 'features', 'themes', 'bento']) {
    for (const theme of ['dark', 'light']) {
      const url = 'file://' + path.join(__dirname, 'art.html') + `?part=${part}&theme=${theme}&shots=file://${shots}`;
      await page.goto(url);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForLoadState('networkidle');
      await page.locator('#art').screenshot({ path: path.join(out, `art-${part}-${theme}.png`), omitBackground: true });
    }
  }
  await browser.close();
})();
