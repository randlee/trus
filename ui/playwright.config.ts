import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './test',
  testMatch: ['smoke.spec.ts'],
  timeout: 720_000,
  expect: { timeout: 720_000 },
  use: { browserName: 'chromium' },
});
