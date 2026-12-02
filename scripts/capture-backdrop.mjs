// Captures the title screen's backdrop from the game itself (plan M11.1, Decision 2): River
// town's 3,000-soldier crossing (`river-crossing`) at 1920 × 1080, everyone shown, no UI,
// run at 4x to a fixed tick, saved as client/public/backdrops/title.webp. Needs the built client
// (`npm run build`); starts `vite preview` unless one is already running. Replaced by a
// painted backdrop later: drop in a new file and change `content/menu.json`.
/* global document, Image -- used inside page.evaluate, which runs in the browser */
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'client', 'public', 'backdrops', 'title.webp');
const URL = 'http://localhost:4173';
/** Minute 1 of the crossing (20 ticks a second); `menu.json`'s caption says so. */
const TICK = Number(process.argv[2] ?? 1200);
const MISSION = 'river-crossing';
const QUALITY = 0.86;

async function reachable() {
  try {
    return (await fetch(URL)).ok;
  } catch {
    return false;
  }
}

let server;
if (!(await reachable())) {
  server = spawn('npm', ['run', 'preview', '-w', 'client'], { cwd: ROOT, shell: true, stdio: 'ignore' });
  for (let i = 0; i < 60 && !(await reachable()); i++) await new Promise((r) => setTimeout(r, 500));
}

const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  await page.goto(`${URL}/?mission=${MISSION}&capture=${TICK}&seed=42`);
  await page.waitForSelector('body[data-captured]', { timeout: 120_000 });
  // A frame or two for the last snapshot to be drawn.
  await page.waitForTimeout(500);
  const png = await page.screenshot({ type: 'png' });
  const webp = await page.evaluate(async ({ data, quality }) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = image.width;
    canvas.height = image.height;
    canvas.getContext('2d').drawImage(image, 0, 0);
    return canvas.toDataURL('image/webp', quality).split(',')[1];
  }, { data: png.toString('base64'), quality: QUALITY });
  mkdirSync(dirname(OUT), { recursive: true });
  writeFileSync(OUT, Buffer.from(webp, 'base64'));
  console.log(`wrote ${OUT}`);
} finally {
  await browser.close();
  if (server) {
    if (process.platform === 'win32') spawn('taskkill', ['/pid', String(server.pid), '/T', '/F']);
    else server.kill();
  }
}
