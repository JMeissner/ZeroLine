import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';
import { mapFiles } from './vite/mapFiles.ts';

export default defineConfig({
  // Relative asset URLs, so the build also works under Electron's app:// protocol.
  base: './',
  // `mapFiles` serves maps-src/ to the map editor (editor.html), on the dev and preview
  // servers only.
  plugins: [react(), mapFiles()],
  worker: { format: 'es' },
  build: {
    target: 'es2022',
    // Two pages: the game, and the map editor (`npm run editor`).
    rolldownOptions: { input: { main: 'index.html', editor: 'editor.html' } },
  },
  test: {
    // Most tests need no DOM, and jsdom's setup is most of a run's time: a file that renders
    // React or listens to DOM events starts with `// @vitest-environment jsdom`.
    environment: 'node',
    setupFiles: ['./vitest.setup.ts'],
    include: ['src/**/*.test.{ts,tsx}', 'vite/**/*.test.ts'],
  },
});
