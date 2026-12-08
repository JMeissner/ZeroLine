import { expect, type Page } from '@playwright/test';
import { screenAt } from './expectPrep';

/** The barrage's first shell lands 8 s after the cast (2 s at 4x). Generous for slow
 * headless runs. */
const BLAST_WITHIN_MS = 30_000;
/** A drone or plane is in the air within its warning and flight (a few s at 4x). */
const FLIGHT_WITHIN_MS = 15_000;
/** The enemy's artillery: its gun fires at the first gathering it sees defenders in. */
const ENEMY_WITHIN_MS = 120_000;

async function canvasCount(page: Page, attribute: 'data-strikes' | 'data-blasts' | 'data-flights'): Promise<number> {
  return Number((await page.locator('#battlefield canvas').getAttribute(attribute)) ?? 0);
}

/** M9's abilities from M15's buildings, once the assault has started on River town with
 * the gun, the drone station and the air control post bought in prep: at 4x, each tile
 * shows its one building ready; `1` picks the barrage and a click on the east bank (in the
 * gun's reach) casts it: its warning circle is drawn, shells land, and the gun reloads with
 * one round fewer. Then the drone (`2`, a click) and the air strike (`3`, a drag): each puts
 * something in the air (M11.3d). */
export async function expectAbilities(page: Page): Promise<void> {
  const fast = page.getByRole('button', { name: '4×' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');

  const bar = page.getByTestId('ability-bar');
  await expect(bar).toContainText('Artillery barrage');
  const barrage = page.getByRole('button', { name: /Artillery barrage/ });
  await expect(barrage).toContainText('1/1 · 5');
  await expect(barrage).not.toHaveAttribute('data-blocked');
  const blasts = await canvasCount(page, 'data-blasts');

  await page.keyboard.press('1');
  await expect(barrage).toHaveAttribute('aria-pressed', 'true');
  const garage = await screenAt(page, { x: 505, y: 196 });
  await page.mouse.move(garage.x, garage.y);
  await page.mouse.click(garage.x, garage.y);
  await expect.poll(() => canvasCount(page, 'data-strikes')).toBeGreaterThanOrEqual(1);
  // The gun reloads, one round down.
  await expect(barrage).toContainText('0/1 · 4');
  await expect.poll(() => canvasCount(page, 'data-blasts'), { timeout: BLAST_WITHIN_MS }).toBeGreaterThan(blasts);

  // The drone flies out from its station, circles for its reveal and flies home.
  await page.keyboard.press('2');
  await expect(page.getByRole('button', { name: /Recon drone/ })).toHaveAttribute('aria-pressed', 'true');
  await page.mouse.move(garage.x, garage.y);
  await page.mouse.click(garage.x, garage.y);
  await expect.poll(() => canvasCount(page, 'data-flights'), { timeout: FLIGHT_WITHIN_MS }).toBeGreaterThan(0);

  // The plane: a drag gives the line its heading; it flies in from its air entry.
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
