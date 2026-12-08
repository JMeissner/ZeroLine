import { test } from '@playwright/test';
import { expectAbilities, expectEnemyArtillery } from './expectAbilities';
import { expectBreach } from './expectBreach';
import { expectCommander } from './expectCommander';
import { expectLoseAndRetry, expectWin, expectWireAndBlow } from './expectFlow';
import { expectGameScreen } from './expectGameScreen';
import { expectLayout, expectMinimap } from './expectLayout';
import { expectDebriefToTitle, expectNoDeadEnds, expectPause, expectSettings } from './expectMenus';
import { expectPrep } from './expectPrep';
import { expectLeaveTutorial, expectTutorial } from './expectTutorial';
import { toPrep } from './openMission';

test('The title, the mission list, the briefing, then prep: a squad bought into a zone, sandbags refused in the river, the assault started', async ({ page }) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await expectPrep(page);

  test.expect(errors).toEqual([]);
});

test('The tutorial from the title to Play Hold the line, every card answered', async ({ page }) => {
  test.setTimeout(300_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?tutorial=fast');
  await expectTutorial(page);

  test.expect(errors).toEqual([]);
});

test('Leaving the tutorial in prep and in the assault: the title has no Continue', async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?tutorial=fast');
  await expectLeaveTutorial(page);

  test.expect(errors).toEqual([]);
});

test('The enemy commander: the radio says where it masses, the arrow shows it, the push goes in there', async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await expectPrep(page);
  await expectCommander(page);

  test.expect(errors).toEqual([]);
});

test('Abilities from buildings: the gun fires and reloads, its circle is drawn, shells land; the enemy shells too', async ({ page }) => {
  test.setTimeout(240_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await expectPrep(page, { lines: true, buildings: true });
  await expectAbilities(page);
  await expectEnemyArtillery(page);

  test.expect(errors).toEqual([]);
});

test('A breach at North crossing: the sector falls, the news says so, momentum rises', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-breach&seed=42');
  await expectBreach(page);

  test.expect(errors).toEqual([]);
});

test('The river-crossing battle: 3,000 agents; squads move; speed, camera and the blow-up tool work', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-crossing&debug&seed=42');
  await expectGameScreen(page);

  test.expect(errors).toEqual([]);
});

test('Lose and retry: the line falls, the debrief says where it started; Change the defense is prep in under 3 s; Try again is the assault', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-hold&seed=42');
  await expectLoseAndRetry(page);

  test.expect(errors).toEqual([]);
});

test('A win: a squad advances to open ground; the line holds to 1:00, with a tier', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-hold-quiet&seed=42');
  await expectWin(page);

  test.expect(errors).toEqual([]);
});

test('Delay/demolish: engineers wire North bridge, Blow brings it down, the mission is won', async ({ page }) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?mission=river-wire&seed=42');
  await expectWireAndBlow(page);

  test.expect(errors).toEqual([]);
});

test('Menus: pause stops the clock, Quit to title keeps the battle for Continue; settings persist', async ({ page }) => {
  test.setTimeout(90_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await expectPause(page);
  await page.goto('/?seed=42');
  await expectSettings(page);

  test.expect(errors).toEqual([]);
});

test('No dead ends: every screen gets back to the title through the UI alone', async ({ page }) => {
  test.setTimeout(150_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await expectNoDeadEnds(page);
  await page.goto('/?mission=river-hold&seed=42');
  await expectDebriefToTitle(page);

  test.expect(errors).toEqual([]);
});

for (const viewport of [
  { width: 1280, height: 720 },
  { width: 1920, height: 1080 },
]) {
  test(`Layout at ${viewport.width} × ${viewport.height}: no two HUD panels overlap, in prep and the assault; the minimap moves the camera`, async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));

    await page.setViewportSize(viewport);
    await page.goto('/?debug&seed=42');
    await expectLayout(page);
    await expectMinimap(page);

    test.expect(errors).toEqual([]);
  });
}

test('Your maps: a mission made in the editor opens from the list on its own map and reaches prep', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/?seed=42');
  await test.expect(page.getByTestId('title')).toBeVisible();
  await page.getByRole('button', { name: /^Missions/ }).click();
  const yours = page.getByTestId('your-maps');
  await test.expect(yours).toContainText('Practice field');
  await yours.getByRole('button', { name: 'Play Hold the farm' }).click();
  await test.expect(page).toHaveURL(/\?map=practice-field&mission=practice-field%2Fhold-the-farm/);
  await toPrep(page, /Hold Farm/);

  test.expect(errors).toEqual([]);
});
