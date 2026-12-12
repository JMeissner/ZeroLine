import { _electron as electron, test } from '@playwright/test';
import { expectAbilities, expectEnemyArtillery } from './expectAbilities';
import { expectBreach } from './expectBreach';
import { expectCommander } from './expectCommander';
import { expectLoseAndRetry, expectWin, expectWireAndBlow } from './expectFlow';
import { expectGameScreen } from './expectGameScreen';
import { expectLayout } from './expectLayout';
import { expectNoDeadEnds, expectPause } from './expectMenus';
import { expectPrep } from './expectPrep';

/** The title in the desktop app, with the battles' seed the web tests play: at others the
 * first push goes elsewhere, and the few squads of a test can be gone before it. */
const TITLE = 'app://zeroline/index.html?seed=42';

/** The desktop app, muted: Chromium's switch goes before the app's folder. */
function launch() {
  return electron.launch({ args: ['--mute-audio', 'desktop'] });
}

test('River town through the menus in Electron; a squad is bought, sandbags refused, the assault started', async () => {
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto(TITLE);
    await expectPrep(window);
  } finally {
    await app.close();
  }
});

test('The enemy commander in Electron: the radio says where it masses, then the push goes in there', async () => {
  test.setTimeout(180_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto(TITLE);
    await expectPrep(window);
    await expectCommander(window);
  } finally {
    await app.close();
  }
});

test('Abilities from buildings in Electron: the gun fires and reloads, shells land; the enemy shells too', async () => {
  test.setTimeout(240_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto(TITLE);
    await expectPrep(window, { lines: true, buildings: true });
    await expectAbilities(window);
    await expectEnemyArtillery(window);
  } finally {
    await app.close();
  }
});

test('A breach at North crossing in Electron: the sector falls, momentum rises', async () => {
  test.setTimeout(120_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-breach&seed=42');
    await expectBreach(window);
  } finally {
    await app.close();
  }
});

test('The river-crossing battle runs in Electron; squads move; speed, camera and the blow-up tool work', async () => {
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-crossing&debug&seed=42');
    await expectGameScreen(window);
  } finally {
    await app.close();
  }
});

test('Lose and retry in Electron: the debrief explains the loss; Change the defense and Try again', async () => {
  test.setTimeout(120_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-hold&seed=42');
    await expectLoseAndRetry(window);
  } finally {
    await app.close();
  }
});

test('A win and Delay/demolish in Electron', async () => {
  test.setTimeout(240_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-hold-quiet&seed=42');
    await expectWin(window);
    await window.goto('app://zeroline/index.html?mission=river-wire&seed=42');
    await expectWireAndBlow(window);
  } finally {
    await app.close();
  }
});

test('Menus in Electron: pause, Continue, no dead ends, and the HUD tidy at the window’s size', async () => {
  test.setTimeout(150_000);
  const app = await launch();
  try {
    const window = await app.firstWindow();
    await expectPause(window);
    await window.goto(TITLE);
    await expectNoDeadEnds(window);
    await window.goto('app://zeroline/index.html?debug&seed=42');
    await expectLayout(window);
  } finally {
    await app.close();
  }
});
