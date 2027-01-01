import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './test',
  testMatch: ['smoke.spec.ts', 'history.spec.ts'],
  workers: 1, // Both specs build into ui/dist.
  timeout: 720_000,
  expect: { timeout: 720_000 },
  use: { browserName: 'chromium' },
});
