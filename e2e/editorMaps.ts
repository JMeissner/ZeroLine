import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** Where the preview server keeps the map editor's files during the e2e tests (not
 * test-results/, which Playwright empties when a run starts). */
export const EDITOR_MAPS = join(tmpdir(), 'zeroline-editor-maps');
