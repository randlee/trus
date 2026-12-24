import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';
import { startDaemon, stopDaemon } from './daemon';

let daemon: Awaited<ReturnType<typeof startDaemon>>;
test.beforeAll(async ({}, info) => { info.setTimeout(720_000); daemon = await startDaemon(); });
test.afterAll(async () => { if (daemon) await stopDaemon(daemon); });

test('real daemon renders both exact versions and filters the selected version', async ({ page, request }) => {
  const wire = JSON.parse(await readFile(new URL('./contract-wire.json', import.meta.url), 'utf8'));
  for (const version of ['0.1', '0.10']) {
    const payload = structuredClone(wire.add_request);
    payload.key.version = version;
    payload.schema_match.model_hash = createHash('sha256').update(payload.definition.model).digest('hex');
    payload.schema_match.schema_hash = createHash('sha256').update(payload.definition.schema).digest('hex');
    const response = await request.post(`${daemon.url}/trus/types`, { data: payload });
    expect(response.status()).toBe(200);
  }

  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${daemon.url}/`);
  await expect(page.getByRole('heading', { name: 'Type release history' })).toBeVisible();
  const versionFilter = page.getByRole('combobox', { name: 'Version filter' });
  await expect(versionFilter.locator('option')).toHaveCount(3);
  await expect(versionFilter.getByRole('option', { name: '0.1', exact: true })).toBeAttached();
  await expect(versionFilter.getByRole('option', { name: '0.10', exact: true })).toBeAttached();
  await versionFilter.selectOption({ label: '0.1' });
  await expect(page.getByRole('button', { name: 'Rust::Type · 0.1', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Rust::Type · 0.10', exact: true })).toHaveCount(0);
  const headers = page.locator('table').nth(1).locator('th');
  const before = headers.nth(3);
  const after = headers.nth(4);
  await expect(before).toHaveText('Before');
  await expect(after).toHaveText('After');
  const beforeBox = await before.boundingBox();
  const afterBox = await after.boundingBox();
  expect(beforeBox).not.toBeNull();
  expect(afterBox).not.toBeNull();
  expect(beforeBox!.x + beforeBox!.width).toBeLessThanOrEqual(afterBox!.x);

  const health = await request.get(`${daemon.url}/health`);
  expect(await health.text()).toContain('ok');
});
