import { test } from '@playwright/test';
import { expectBreach } from './expectBreach';
import { expectGameScreen } from './expectGameScreen';
import { expectPrep } from './expectPrep';

test('River town opens in prep: a squad bought into a zone, sandbags refused in the river, the assault started', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectPrep(page);

  test.expect(errors).toEqual([]);
});

test('A breach at North crossing: the sector falls, the news says so, momentum rises', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-breach');
  await expectBreach(page);

  test.expect(errors).toEqual([]);
});

test('The river-crossing battle: 3,000 agents; squads move; speed, camera and the blow-up tool work', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-crossing');
  await expectGameScreen(page);

  test.expect(errors).toEqual([]);
});
