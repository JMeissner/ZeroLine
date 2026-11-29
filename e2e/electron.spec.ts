import { _electron as electron, test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('3,000 agents run in Electron, and speed control works', async () => {
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectGameScreen(window);
  } finally {
    await app.close();
  }
});
