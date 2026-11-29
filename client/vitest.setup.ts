/// <reference types="@testing-library/jest-dom/vitest" />
// The matchers' types (`toHaveTextContent`, …) for Vitest; types only, no runtime import.
import * as matchers from '@testing-library/jest-dom/matchers';
import { cleanup } from '@testing-library/react';
import { afterEach, expect } from 'vitest';

// Extend this file's own `expect`, not through `@testing-library/jest-dom/vitest`: that
// entry imports `vitest` from node_modules, which with several test files in a run can be
// another instance than the tests', and the matchers went missing ("Invalid Chai property").
expect.extend(matchers);

afterEach(() => {
  cleanup();
});
