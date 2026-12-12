import { expect, type Page } from '@playwright/test';
import { clickAt, dragZone, rightClickAt } from './expectFlow';

type Rect = { x: number; y: number; width: number; height: number };

const layer = (page: Page) => page.getByTestId('tutorial');

/** The card that's up: its step, its act and its holes; none while the battle runs. */
async function card(page: Page): Promise<{ step: string; act: string; holes: Rect[] } | undefined> {
  const l = page.locator('[data-tutorial-step]');
  if ((await l.count()) === 0) return undefined;
  const step = await l.getAttribute('data-tutorial-step');
  const act = await l.getAttribute('data-tutorial-act');
  const holes = JSON.parse((await l.getAttribute('data-tutorial-holes')) ?? '[]') as Rect[];
  return step && act ? { step, act, holes } : undefined;
}

const middle = (r: Rect | undefined) => {
  if (!r) throw new Error('the card has no hole there');
  return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
};

async function click(page: Page, r: Rect | undefined): Promise<void> {
  const m = middle(r);
  await page.mouse.click(m.x, m.y);
}

async function rightClick(page: Page, r: Rect | undefined): Promise<void> {
  const m = middle(r);
  await page.mouse.click(m.x, m.y, { button: 'right' });
}

/** A drag down the middle of `r` (a zone; an air strike's line runs across). */
async function drag(page: Page, r: Rect | undefined, across = false): Promise<void> {
  const m = middle(r);
  const [a, b] = across ? [{ x: m.x - 30, y: m.y }, { x: m.x + 30, y: m.y }] : [{ x: m.x - 4, y: m.y - 22 }, { x: m.x + 4, y: m.y + 22 }];
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
}

/** The defense's zone by the Town bridge, m: a squad's symbol stands there. */
const TOWN_BRIDGE = { x: 378, y: 198 };

/** What each card that asks for an order gets, by its step id: the palette item or ability
 * in its first hole, then the map in its second. */
const ORDERS: Record<string, (page: Page, holes: Rect[]) => Promise<void>> = {
  rifle: async (page, holes) => {
    await click(page, holes[0]);
    await drag(page, holes[1]);
  },
  mg: async (page, holes) => {
    // The card can be up a moment before the sim has drawn the rifle squad's zone.
    await expect(page.getByTestId('budget')).toHaveAttribute('data-zones', '1');
    await click(page, holes[0]);
    await click(page, holes[1]);
  },
  at: async (page, holes) => {
    await click(page, holes[0]);
    await drag(page, holes[1]);
  },
  garrison: async (page, holes) => {
    await click(page, holes[0]);
    await click(page, holes[1]);
  },
  engineers: async (page, holes) => {
    await click(page, holes[0]);
    await drag(page, holes[1]);
  },
  wire: async (page, holes) => {
    await click(page, holes[0]);
    await rightClick(page, holes[1]);
  },
  sandbags: async (page, holes) => {
    await click(page, holes[0]);
    // A short line down the card's point by the Town bridge (cells 97–100), clear of the river.
    await dragZone(page, { x: 381, y: 195 }, { x: 381, y: 201 });
  },
  free: async (page, holes) => click(page, holes[0]),
  barrage: async (page, holes) => {
    await click(page, holes[0]);
    await click(page, holes[1]);
  },
  drone: async (page, holes) => {
    await click(page, holes[0]);
    await click(page, holes[1]);
  },
  airStrike: async (page, holes) => {
    await click(page, holes[0]);
    await drag(page, holes[1], true);
  },
  blow: async (page) => page.getByRole('button', { name: 'Blow North bridge' }).click(),
  retake: async (page, holes) => {
    await clickAt(page, TOWN_BRIDGE);
    await page.getByTestId('squad-panel').getByRole('button', { name: 'Assault' }).click();
    await click(page, holes[0]);
  },
  advance: async (page) => {
    await clickAt(page, TOWN_BRIDGE);
    await rightClickAt(page, { x: TOWN_BRIDGE.x - 20, y: TOWN_BRIDGE.y });
  },
};

/** Plays the cards until `stop` (a step id) is up, or to the last card. Next on a card to
 * read; each other card's order in its holes. Returns the steps seen. */
export async function playTutorial(page: Page, stop?: string): Promise<string[]> {
  const seen: string[] = [];
  for (let i = 0; i < 200; i++) {
    await expect(layer(page)).toBeVisible({ timeout: 120_000 });
    const now = await card(page);
    if (!now) continue;
    if (seen.at(-1) !== now.step) seen.push(now.step);
    if (now.step === stop || now.act === 'end') return seen;
    if (now.act === 'read') {
      await page.getByTestId('tutorial-card').getByRole('button', { name: /^Next/ }).click();
    } else {
      const order = ORDERS[now.step];
      if (!order) throw new Error(`no order for the card "${now.step}"`);
      await order(page, now.holes);
    }
    // The card goes, or comes back with a problem; the next one shows.
    await expect
      .poll(async () => {
        const next = await card(page);
        const problem = await page.getByTestId('tutorial-problem').count();
        return next?.step !== now.step || problem > 0 ? 'moved' : 'waiting';
      }, { timeout: 120_000 })
      .toBe('moved');
    const problem = page.getByTestId('tutorial-problem');
    if ((await problem.count()) > 0 && (await card(page))?.step === now.step) throw new Error(`"${now.step}": ${await problem.textContent()}`);
    // The clock is the player's after an order to a squad: 4x, if it's still down.
    if ((now.step === 'retake' || now.step === 'advance') && !(await card(page))) {
      await page.getByRole('button', { name: '4×' }).click({ timeout: 1000 }).catch(() => {});
    }
  }
  throw new Error(`the tutorial didn't end: ${seen.join(', ')}`);
}

/** The title → Tutorial (marked Start here) → every card → Play Hold the line opens River
 * town's briefing; the title no longer marks the tutorial. */
export async function expectTutorial(page: Page): Promise<void> {
  await expect(page.getByTestId('title')).toBeVisible();
  const entry = page.getByRole('button', { name: /^Tutorial/ });
  await expect(entry).toContainText('Start here');
  await entry.click();
  await expect(page.getByTestId('prep-panel')).toBeVisible();
  const seen = await playTutorial(page);
  for (const step of ['welcome', 'rifle', 'wire', 'free', 'massing', 'barrage', 'airStrike', 'speed', 'tier', 'next']) expect(seen).toContain(step);
  await expect(page.getByTestId('debrief')).toBeVisible();
  await page.getByRole('button', { name: /^Play Hold the line/ }).click();
  await expect(page.getByTestId('briefing-objective')).toHaveText(/Hold West road and Church hill for 10:00/);
  await expect(page.getByTestId('tutorial')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('missions')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('title')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Tutorial/ })).not.toContainText('Start here');
}

/** Leaves the tutorial at a card in prep, then (started again from its first card) at one in
 * the assault: the title has no Continue either time. Esc over a card is the pause menu,
 * with Restart tutorial. */
export async function expectLeaveTutorial(page: Page): Promise<void> {
  await page.getByRole('button', { name: /^Tutorial/ }).click();
  await expect(layer(page)).toHaveAttribute('data-tutorial-step', 'welcome');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('pause-menu')).toContainText('Restart tutorial');
  await page.keyboard.press('Escape');
  await page.getByTestId('tutorial-card').getByRole('button', { name: /^Next/ }).click();
  await expect(layer(page)).toHaveAttribute('data-tutorial-step', 'keep');
  await page.getByRole('button', { name: 'Leave tutorial' }).click();
  await expect(page.getByTestId('title')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Continue/ })).toHaveCount(0);

  await page.getByRole('button', { name: /^Tutorial/ }).click();
  await expect(layer(page)).toHaveAttribute('data-tutorial-step', 'welcome');
  await playTutorial(page, 'assets');
  await expect(page.getByTestId('assault-clock')).toBeVisible();
  await page.getByRole('button', { name: 'Leave tutorial' }).click();
  await expect(page.getByTestId('title')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Continue/ })).toHaveCount(0);
}
