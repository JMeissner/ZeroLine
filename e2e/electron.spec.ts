import { _electron as electron, test } from '@playwright/test';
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
