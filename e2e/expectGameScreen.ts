import { expect, type Page } from '@playwright/test';

const AGENTS = 3000;
/** How long to sample the tick rate at each speed. */
const SAMPLE_MS = 1500;
/** 4x should run 4 times as many ticks; loose, so slow headless timers don't make it flaky. */
const MIN_SPEEDUP = 2.5;

/** The M1 game screen: 3,000 dots, a running tick, and speed control that works. */
export async function expectGameScreen(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  await expect(badge).toContainText(`${AGENTS} agents`);
  await expect(page.locator('#battlefield canvas')).toBeVisible();

  const at1x = await ticksPerSecond(page);
  expect(at1x).toBeGreaterThan(0);

  const fast = page.getByRole('button', { name: '4x' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');
  const at4x = await ticksPerSecond(page);

  expect(at4x).toBeGreaterThan(at1x * MIN_SPEEDUP);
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
