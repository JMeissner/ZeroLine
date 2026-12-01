import { defineConfig } from '@playwright/test';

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
      use: { browserName: 'chromium', baseURL: 'http://localhost:4173', viewport: { width: 1920, height: 1080 } },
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
  },
});
