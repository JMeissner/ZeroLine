import { defineConfig } from '@playwright/test';
import { EDITOR_BUILT, EDITOR_MAPS, EDITOR_MISSIONS } from './e2e/editorMaps';

// Headless Chromium draws with SwiftShader, on the CPU: River town's 3,000 agents at about
// 5 fps, and every click waits on that. Locally the GPU draws (60 fps), so the web tests
// also run side by side; CI has no GPU and keeps both off.
const ANGLE: Record<string, string> = { win32: 'd3d11', darwin: 'metal' };
const gpu = process.env.CI ? [] : ['--enable-gpu', '--ignore-gpu-blocklist', `--use-angle=${ANGLE[process.platform] ?? 'gl'}`];
// The browser plays no sound during the tests.
const muted = { args: ['--mute-audio', ...gpu] };

// Smoke tests against the built client (`npm run build` first).
export default defineConfig({
  testDir: 'e2e',
  timeout: 30_000,
  workers: process.env.CI ? undefined : 4,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? 'github' : 'list',
  projects: [
    {
      name: 'web',
      testMatch: 'web.spec.ts',
      fullyParallel: !process.env.CI,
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
