import { expect, type Page } from '@playwright/test';
import { screenAt } from './expectPrep';

/** At 4x the defender earns a point every 3.75 s of real time; its first barrage lands 2 s
 * after the cast. Generous for slow headless runs. */
const POINTS_WITHIN_MS = 30_000;
const BLAST_WITHIN_MS = 30_000;
/** A drone or plane is in the air within its warning (4 or 6 s, 1–1.5 s at 4x). */
const FLIGHT_WITHIN_MS = 15_000;
/** The enemy's artillery: a point every 30 s of the assault, 3 for a barrage, and defenders
 * in sight in its target. */
const ENEMY_WITHIN_MS = 120_000;

async function points(page: Page): Promise<number> {
  return Number(await page.getByTestId('ability-bar').getAttribute('data-points'));
}

async function canvasCount(page: Page, attribute: 'data-strikes' | 'data-blasts' | 'data-flights'): Promise<number> {
  return Number((await page.locator('#battlefield canvas').getAttribute(attribute)) ?? 0);
}

/** M9's abilities, once the assault has started on River town: at 4x, with 3 command points,
 * `1` picks the barrage and a click on the east bank casts it: the points drop by its cost,
 * its warning circle is drawn, and shells land. Then the drone (`2`, a click) and the air
 * strike (`3`, a drag): each puts something in the air (M11.3d). */
export async function expectAbilities(page: Page): Promise<void> {
  const fast = page.getByRole('button', { name: '4×' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');

  const bar = page.getByTestId('ability-bar');
  await expect(bar).toContainText('Artillery barrage');
  await expect.poll(() => points(page), { timeout: POINTS_WITHIN_MS }).toBeGreaterThanOrEqual(3);
  const before = await points(page);
  const blasts = await canvasCount(page, 'data-blasts');

  await page.keyboard.press('1');
  await expect(page.getByRole('button', { name: /Artillery barrage/ })).toHaveAttribute('aria-pressed', 'true');
  const garage = await screenAt(page, { x: 505, y: 196 });
  await page.mouse.move(garage.x, garage.y);
  await page.mouse.click(garage.x, garage.y);
  // The cost comes off (a point may come in meanwhile).
  await expect.poll(() => points(page)).toBeLessThanOrEqual(before - 2);
  await expect.poll(() => canvasCount(page, 'data-strikes')).toBeGreaterThanOrEqual(1);
  await expect.poll(() => canvasCount(page, 'data-blasts'), { timeout: BLAST_WITHIN_MS }).toBeGreaterThan(blasts);

  // The drone flies in, circles for its reveal (5 s at 4x) and flies home.
  await expect.poll(() => points(page), { timeout: POINTS_WITHIN_MS }).toBeGreaterThanOrEqual(2);
  await page.keyboard.press('2');
  await expect(page.getByRole('button', { name: /Recon drone/ })).toHaveAttribute('aria-pressed', 'true');
  await page.mouse.move(garage.x, garage.y);
  await page.mouse.click(garage.x, garage.y);
  await expect.poll(() => canvasCount(page, 'data-flights'), { timeout: FLIGHT_WITHIN_MS }).toBeGreaterThan(0);

  // The plane: a drag gives the line its heading.
  await expect.poll(() => points(page), { timeout: POINTS_WITHIN_MS * 2 }).toBeGreaterThanOrEqual(5);
  await page.keyboard.press('3');
  await expect(page.getByRole('button', { name: /Air strike/ })).toHaveAttribute('aria-pressed', 'true');
  const toward = await screenAt(page, { x: 545, y: 196 });
  await page.mouse.move(garage.x, garage.y);
  await page.mouse.down();
  await page.mouse.move(toward.x, toward.y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => canvasCount(page, 'data-strikes')).toBeGreaterThanOrEqual(1);
  await expect.poll(() => canvasCount(page, 'data-flights'), { timeout: FLIGHT_WITHIN_MS }).toBeGreaterThan(0);
}

/** The enemy's artillery: the radio says where it's shelling (the log keeps every line). */
export async function expectEnemyArtillery(page: Page): Promise<void> {
  const radio = page.getByTestId('radio');
  await expect
    .poll(async () => (await radio.textContent()) ?? '', { timeout: ENEMY_WITHIN_MS })
    .toMatch(/Enemy artillery on (North crossing|Old town|Mill quarter|Church hill|West road)/);
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('radio-log')).toContainText(/Enemy artillery on /);
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('radio-log')).toHaveCount(0);
}
