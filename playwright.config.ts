import { defineConfig } from '@playwright/test';
import { EDITOR_BUILT, EDITOR_MAPS, EDITOR_MISSIONS } from './e2e/editorMaps';

// The browser plays no sound during the tests.
const muted = { args: ['--mute-audio'] };

// Smoke tests against the built client (`npm run build` first).
export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? 'github' : 'list',
  projects: [
    {
      name: 'web',
      testMatch: 'web.spec.ts',
      // The HUD's design size: the clicks on the map stay clear of its panels.
      use: { browserName: 'chromium', baseURL: 'http://localhost:4173', viewport: { width: 1920, height: 1080 }, launchOptions: muted },
    },
    {
      name: 'editor',
      testMatch: 'editor.spec.ts',
      use: { browserName: 'chromium', baseURL: 'http://localhost:4173', viewport: { width: 1600, height: 900 }, permissions: ['clipboard-read', 'clipboard-write'], launchOptions: muted },
    },
    {
      name: 'electron',
      testMatch: 'electron.spec.ts',
    },
  ],
  webServer: {
    command: 'npm run preview -w client',
    url: 'http://localhost:4173',
    reuseExistingServer: !process.env.CI,
    // The map editor's files (client/vite/mapFiles.ts) go to scratch folders, not maps-src/
    // and content/.
    env: { ZEROLINE_MAPS_DIR: EDITOR_MAPS, ZEROLINE_MISSIONS_DIR: EDITOR_MISSIONS, ZEROLINE_BUILT_DIR: EDITOR_BUILT },
  },
});
