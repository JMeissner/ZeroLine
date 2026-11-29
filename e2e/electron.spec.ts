import { _electron as electron, test } from '@playwright/test';
import { expectGameScreen } from './expectGameScreen';

test('River town and 3,000 agents run in Electron; squads move; speed, camera and the blow-up tool work', async () => {
  const app = await electron.launch({ args: ['desktop'] });
  try {
    const window = await app.firstWindow();
    await expectGameScreen(window);
  } finally {
    await app.close();
  }
});
