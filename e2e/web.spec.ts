import { test } from '@playwright/test';
import { expectAbilities, expectEnemyArtillery } from './expectAbilities';
import { expectBreach } from './expectBreach';
import { expectCommander } from './expectCommander';
import { expectLoseAndRetry, expectWin, expectWireAndBlow } from './expectFlow';
import { expectGameScreen } from './expectGameScreen';
import { expectPrep } from './expectPrep';

test('The mission list, the briefing, then prep: a squad bought into a zone, sandbags refused in the river, the assault started', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectPrep(page);

  test.expect(errors).toEqual([]);
});

test('The enemy commander: the radio says where it masses, the arrow shows it, the push goes in there', async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectPrep(page);
  await expectCommander(page);

  test.expect(errors).toEqual([]);
});

test('Abilities: the barrage costs its points, its circle is drawn, shells land; the enemy shells too', async ({ page }) => {
  test.setTimeout(240_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expectPrep(page, { lines: true });
  await expectAbilities(page);
  await expectEnemyArtillery(page);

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

test('Lose and retry: the line falls, the debrief says where it started; Retry is prep with the defense, in under 3 s', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-hold');
  await expectLoseAndRetry(page);

  test.expect(errors).toEqual([]);
});

test('A win: a squad advances to open ground; the line holds to 1:00, with a tier', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-hold-quiet');
  await expectWin(page);

  test.expect(errors).toEqual([]);
});

test('Delay/demolish: engineers wire North bridge, Blow brings it down, the mission is won', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-wire');
  await expectWireAndBlow(page);

  test.expect(errors).toEqual([]);
});
