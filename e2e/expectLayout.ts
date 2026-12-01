import { expect, type Page } from '@playwright/test';
import { placeOneSquad, TOWN_BRIDGE } from './expectFlow';
import { openMission } from './openMission';

type Box = { name: string; x: number; y: number; width: number; height: number };

/** Every HUD panel's box. */
async function panels(page: Page): Promise<Box[]> {
  return page.locator('[data-hud-panel]').evaluateAll((elements) =>
    elements.map((e) => {
      const r = e.getBoundingClientRect();
      return { name: e.getAttribute('data-hud-panel') ?? '?', x: r.x, y: r.y, width: r.width, height: r.height };
    }),
  );
}

function overlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

/** No two HUD panels overlap, and each lies inside the window. */
async function expectTidy(page: Page, phase: string): Promise<void> {
  // Electron's window has no Playwright viewport: ask the page.
  const size = await page.evaluate(() => ({ width: window.innerWidth, height: window.innerHeight }));
  const boxes = await panels(page);
  expect(boxes.length, `${phase}: panels`).toBeGreaterThan(3);
  for (const box of boxes) {
    expect(box.x, `${phase}: ${box.name} left`).toBeGreaterThanOrEqual(0);
    expect(box.y, `${phase}: ${box.name} top`).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width, `${phase}: ${box.name} right`).toBeLessThanOrEqual(size.width);
    expect(box.y + box.height, `${phase}: ${box.name} bottom`).toBeLessThanOrEqual(size.height);
  }
  for (const [i, a] of boxes.entries()) {
    for (const b of boxes.slice(i + 1)) expect(overlap(a, b), `${phase} at ${size.width}: ${a.name} overlaps ${b.name}`).toBe(false);
  }
}

/** The HUD at this window size: tidy in prep and in the assault. */
export async function expectLayout(page: Page): Promise<void> {
  await openMission(page, 'Hold the line', /^Hold West road and Church hill for 10:00$/);
  await expect(page.getByTestId('intel')).toBeVisible();
  await expect(page.getByTestId('minimap')).toBeVisible();
  await expectTidy(page, 'prep');
  await placeOneSquad(page, TOWN_BRIDGE);
  await page.getByRole('button', { name: /^Start the assault/ }).click();
  await expect(page.getByTestId('radio')).toBeVisible();
  await expect(page.getByTestId('ability-bar')).toBeVisible();
  await expect(page.getByTestId('minimap')).toBeVisible();
  await expectTidy(page, 'assault');
}

/** The minimap moves the camera: zoomed in, a click on its lower left centers the view
 * there (`data-camera` on the canvas). */
export async function expectMinimap(page: Page): Promise<void> {
  const canvas = page.locator('#battlefield canvas');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('the battlefield canvas has no size');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -900);
  await expect.poll(async () => Number(await page.getByTestId('sim-status').getAttribute('data-zoom'))).toBeGreaterThan(2);
  const map = page.getByRole('img', { name: 'Minimap' });
  const mini = await map.boundingBox();
  if (!mini) throw new Error('the minimap has no size');
  await page.mouse.click(mini.x + mini.width * 0.15, mini.y + mini.height * 0.85);
  await expect
    .poll(async () => {
      const [x = 0, y = 0] = ((await canvas.getAttribute('data-camera')) ?? '').split(',').map(Number);
      return x < 320 && y > 200;
    })
    .toBe(true);
}
