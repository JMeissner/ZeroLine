import { _electron as electron, test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('the game screen loads in Electron and shows a value from sim.wasm', async () => {
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectGameScreen(window);
  } finally {
    await app.close();
  }
});
