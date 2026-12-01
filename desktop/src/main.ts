// Electron shell: one window that shows the client.
// Prod: serves client/dist through the app:// protocol (file:// breaks module workers and fetching .wasm).
// Dev: `--dev-url=<url>` loads the Vite dev server instead.
import { app, BrowserWindow, net, protocol } from 'electron';
import { dirname, join, normalize, relative, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SCHEME = 'app';
const HOST = 'zeroline';
const clientDist = join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'client', 'dist');

protocol.registerSchemesAsPrivileged([
  { scheme: SCHEME, privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);

function devUrl(): string | undefined {
  const arg = process.argv.find((a) => a.startsWith('--dev-url='));
  return arg?.slice('--dev-url='.length);
}

function serveClientDist(): void {
  protocol.handle(SCHEME, (request) => {
    const { pathname } = new URL(request.url);
    const file = normalize(join(clientDist, decodeURIComponent(pathname)));
    const inside = relative(clientDist, file);
    if (inside.startsWith('..') || inside.startsWith(sep)) {
      return new Response('Not found', { status: 404 });
    }
    return net.fetch(pathToFileURL(file).href);
  });
}

async function createWindow(): Promise<void> {
  // The page is 1600 × 900; the HUD is laid out for 1280 × 720 at least.
  const window = new BrowserWindow({
    width: 1600,
    height: 900,
    minWidth: 1280,
    minHeight: 720,
    useContentSize: true,
    backgroundColor: '#f4f6f1',
    title: 'ZeroLine',
    webPreferences: { contextIsolation: true, nodeIntegration: false, sandbox: true },
  });
  await window.loadURL(devUrl() ?? `${SCHEME}://${HOST}/index.html`);
}

app.whenReady().then(async () => {
  serveClientDist();
  await createWindow();
  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) void createWindow();
  });
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});
