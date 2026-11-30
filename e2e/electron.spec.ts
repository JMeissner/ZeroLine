import { _electron as electron, test } from '@playwright/test';
import { expectAbilities, expectEnemyArtillery } from './expectAbilities';
import { expectBreach } from './expectBreach';
import { expectCommander } from './expectCommander';
import { expectLoseAndRetry, expectWin, expectWireAndBlow } from './expectFlow';
import { expectGameScreen } from './expectGameScreen';
import { expectPrep } from './expectPrep';

test('River town opens in prep in Electron; a squad is bought, sandbags refused, the assault started', async () => {
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectPrep(window);
  } finally {
    await app.close();
  }
});

test('The enemy commander in Electron: the radio says where it masses, then the push goes in there', async () => {
  test.setTimeout(180_000);
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectPrep(window);
    await expectCommander(window);
  } finally {
    await app.close();
  }
});

test('Abilities in Electron: the barrage costs its points and lands; the enemy shells too', async () => {
  test.setTimeout(240_000);
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectPrep(window, { lines: true });
    await expectAbilities(window);
    await expectEnemyArtillery(window);
  } finally {
    await app.close();
  }
});

test('A breach at North crossing in Electron: the sector falls, momentum rises', async () => {
  test.setTimeout(120_000);
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-breach');
    await expectBreach(window);
  } finally {
    await app.close();
  }
});

test('The river-crossing battle runs in Electron; squads move; speed, camera and the blow-up tool work', async () => {
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-crossing');
    await expectGameScreen(window);
  } finally {
    await app.close();
  }
});

test('Lose and retry in Electron: the debrief explains the loss; Retry is prep with the defense, in under 3 s', async () => {
  test.setTimeout(120_000);
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-hold');
    await expectLoseAndRetry(window);
  } finally {
    await app.close();
  }
});

test('A win and Delay/demolish in Electron', async () => {
  test.setTimeout(240_000);
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await window.goto('app://zeroline/index.html?mission=river-hold-quiet');
    await expectWin(window);
    await window.goto('app://zeroline/index.html?mission=river-wire');
    await expectWireAndBlow(window);
  } finally {
    await app.close();
  }
});
