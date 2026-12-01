import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';

const MAP = 'River town';
const AGENTS = 3000;
/** How long to sample the tick rate at each speed. */
const SAMPLE_MS = 1500;
/** 4x should run 4 times as many ticks; loose, so slow headless timers don't make it flaky. */
const MIN_SPEEDUP = 2.5;
/** At 4x the armies meet within about 10 s; generous for slow headless runs. */
const KILLS_WITHIN_MS = 45_000;
/** At 4x: squads stop to fight within seconds, and the first ones break soon after. */
const CONTACT_WITHIN_MS = 20_000;
const BREAK_WITHIN_MS = 60_000;

type Area = { x: number; y: number; width: number; height: number };
type RiverTown = { cellSize: number; width: number; height: number; destructibles: { name: string; area: Area }[] };
const RIVER_TOWN = JSON.parse(readFileSync(new URL('../content/maps/river-town.json', import.meta.url), 'utf8')) as RiverTown;

/** The M5 game screen (the river-crossing debug battle): River town with 3,000 dots in
 * squads that move and fight, stop on contact and break, the defender's fog (the `All`
 * view shows everyone), a running tick, speed control, a camera that zooms with the wheel
 * and fits the map again on Home, and a debug tool that blows up a bridge. */
export async function expectGameScreen(page: Page): Promise<void> {
  const badge = page.getByTestId('sim-status');
  await expect(badge).toHaveAttribute('data-state', 'running');
  await page.getByRole('button', { name: 'Debug' }).click();
  await expect(badge).toContainText(MAP);
  await expect(badge).toContainText(`${AGENTS} agents`);
  const canvas = page.locator('#battlefield canvas');
  await expect(canvas).toBeVisible();

  // The defender's view hides the attackers it doesn't see; `All` shows everyone.
  await expect(page.getByRole('button', { name: 'Defender' })).toHaveAttribute('aria-pressed', 'true');
  const fogged = await seenAgents(page);
  expect(fogged).toBeLessThan(AGENTS);
  await page.getByRole('button', { name: 'All', exact: true }).click();
  await expect.poll(() => seenAgents(page)).toBeGreaterThan(fogged);

  await expect.poll(() => movingSquads(page)).toBeGreaterThan(0);

  const at1x = await ticksPerSecond(page);
  expect(at1x).toBeGreaterThan(0);

  const fast = page.getByRole('button', { name: '4×' });
  await fast.click();
  await expect(fast).toHaveAttribute('aria-pressed', 'true');
  const at4x = await ticksPerSecond(page);

  expect(at4x).toBeGreaterThan(at1x * MIN_SPEEDUP);

  // The armies meet: both sides lose soldiers.
  const battle = page.getByTestId('battle');
  await expect.poll(() => killed(page, 'defenders'), { timeout: KILLS_WITHIN_MS }).toBeGreaterThan(0);
  await expect.poll(() => killed(page, 'attackers'), { timeout: KILLS_WITHIN_MS }).toBeGreaterThan(0);
  await expect(battle).toContainText('killed');

  // Squads stop to fight, and some break.
  await expect.poll(() => inContact(page), { timeout: CONTACT_WITHIN_MS }).toBeGreaterThan(0);
  await expect(page.getByTestId('events')).toContainText('broke', { timeout: BREAK_WITHIN_MS });

  await expectCamera(page);
  // Back to 1x and the defender's own events, so the log doesn't scroll the next line away.
  await page.getByRole('button', { name: '1×' }).click();
  await page.getByRole('button', { name: 'Defender' }).click();
  await expectDemolish(page);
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

/** With the view fitted to the map: choose "Blow up" and click the middle of Town bridge. */
async function expectDemolish(page: Page): Promise<void> {
  const bridge = RIVER_TOWN.destructibles.find((d) => d.name === 'Town bridge');
  if (!bridge) throw new Error('River town has no Town bridge');
  const box = await page.locator('#battlefield canvas').boundingBox();
  if (!box) throw new Error('the battlefield canvas has no size');

  const { cellSize } = RIVER_TOWN;
  const size = { width: RIVER_TOWN.width * cellSize, height: RIVER_TOWN.height * cellSize };
  const zoom = Math.min(box.width / size.width, box.height / size.height);
  const middle = {
    x: (bridge.area.x + bridge.area.width / 2) * cellSize,
    y: (bridge.area.y + bridge.area.height / 2) * cellSize,
  };

  await page.getByRole('button', { name: 'Blow up' }).click();
  await expect(page.getByRole('button', { name: 'Blow up' })).toHaveAttribute('aria-pressed', 'true');
  await page.mouse.click(
    box.x + box.width / 2 + (middle.x - size.width / 2) * zoom,
    box.y + box.height / 2 + (middle.y - size.height / 2) * zoom,
  );
  await expect(page.getByTestId('events')).toContainText('Town bridge destroyed');
}

async function seenAgents(page: Page): Promise<number> {
  return Number(await page.getByTestId('battle').getAttribute('data-seen'));
}

async function killed(page: Page, side: 'defenders' | 'attackers'): Promise<number> {
  return Number(await page.getByTestId('battle').getAttribute(`data-killed-${side}`));
}

async function movingSquads(page: Page): Promise<number> {
  return Number(await page.getByTestId('squad-counts').getAttribute('data-moving'));
}

async function inContact(page: Page): Promise<number> {
  return Number(await page.getByTestId('squad-counts').getAttribute('data-in-contact'));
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
