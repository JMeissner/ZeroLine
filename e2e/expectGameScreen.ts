import { expect, type Page } from '@playwright/test';

const MAP = 'River town';
const AGENTS = 3000;
/** How long to sample the tick rate at each speed. */
const SAMPLE_MS = 1500;
/** 4x should run 4 times as many ticks; loose, so slow headless timers don't make it flaky. */
const MIN_SPEEDUP = 2.5;

/** The M2 game screen: River town with 3,000 dots, a running tick, speed control, and a
 * camera that zooms with the wheel and fits the map again on Home. */
export async function expectGameScreen(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  await expect(badge).toContainText(MAP);
  await expect(badge).toContainText(`${AGENTS} agents`);
  const canvas = page.locator('#battlefield canvas');
  await expect(canvas).toBeVisible();

  const at1x = await ticksPerSecond(page);
  expect(at1x).toBeGreaterThan(0);

  const fast = page.getByRole('button', { name: '4x' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');
  const at4x = await ticksPerSecond(page);

  expect(at4x).toBeGreaterThan(at1x * MIN_SPEEDUP);

  await expectCamera(page);
}

async function expectCamera(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-zoom', '1.00');

  const box = await page.locator('#battlefield canvas').boundingBox();
  if (!box) throw new Error('the battlefield canvas has no size');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -400);
  await expect.poll(() => zoomOf(page)).toBeGreaterThan(1);
  await expect(badge).not.toContainText('zoom 1.0x');

  await page.keyboard.press('Home');
  await expect(badge).toHaveAttribute('data-zoom', '1.00');
  await expect(badge).toContainText('zoom 1.0x');
}

async function zoomOf(page: Page): Promise<number> {
  return Number(await page.getByTestId('sim-status').getAttribute('data-zoom'));
}

async function ticksPerSecond(page: Page): Promise<number> {
  const before = await currentTick(page);
  await page.waitForTimeout(SAMPLE_MS);
  const after = await currentTick(page);
  return ((after - before) * 1000) / SAMPLE_MS;
}

async function currentTick(page: Page): Promise<number> {
  const tick = await page.getByTestId('sim-status').getAttribute('data-tick');
  return Number(tick);
}
