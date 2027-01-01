import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { expect, test, type APIResponse } from '@playwright/test';
import type { AddRequest, EvidenceRequest, GroupReview, Pin, StoredType, TrusResponse } from '../src/contracts/wire';
import type { ActivityPage } from '../src/contracts/wire';
import { fixtureApprover, startDaemon, stopDaemon } from './daemon';

let daemon: Awaited<ReturnType<typeof startDaemon>>;
test.beforeAll(async () => { daemon = await startDaemon(); });
test.afterAll(async () => { if (daemon) await stopDaemon(daemon); });
async function data<T>(response: APIResponse): Promise<T> {
  const result: TrusResponse<T> = await response.json();
  if (!response.ok() || !result.ok) throw new Error(`${response.url()} ${response.status()}: ${JSON.stringify(result)}`);
  return result.data;
}

test('built History groups anonymous writes, opens exact pins, and keeps Proposed evidence readable', async ({ page, request }) => {
  const wire: { add_request: AddRequest; report_request: EvidenceRequest } =
    JSON.parse(await readFile(new URL('./contract-wire.json', import.meta.url), 'utf8'));
  const post = <T>(path: string, body: object) =>
    request.post(`${daemon.url}${path}`, { data: body, headers: { Origin: daemon.url } }).then(data<T>);
  const draft = (name: string): AddRequest => ({ ...structuredClone(wire.add_request), key: { name, version: '1' } });
  const add = (input: AddRequest) => post<Pin>('/trus/types', input);

  const history = async (before?: string) => data<ActivityPage>(await request.get(`${daemon.url}/trus/history`, {
    params: before === undefined ? { limit: 50 } : { before, limit: 50 },
  }));
  expect((await history()).events).toEqual([]);
  for (let i = 0; i < 100; i++) await add(draft(`Rust::Batch${String(i).padStart(3, '0')}`));
  const first = await history();
  const next = await history(first.next_before!);
  expect(first.events).toHaveLength(50);
  expect(next.events).toHaveLength(50);
  expect(new Set([...first.events, ...next.events].map(event => event.id)).size).toBe(100);
  expect(first.events.every(event => event.actor === null)).toBe(true);
  await page.goto(`${daemon.url}/#/history`);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByRole('heading', { name: 'History', exact: true })).toBeVisible();
  const loadMore = page.getByRole('button', { name: 'Load more' });
  await expect(loadMore).toBeVisible();
  const main = page.getByRole('main');
  expect(await main.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  await expect(page.getByRole('link', { name: /Rust::Batch/ })).toHaveCount(0);
  await loadMore.click();
  await expect(loadMore).toHaveCount(0);
  // A UTC date boundary may split the feed; the totals asserted here don't depend on it.
  const batchRows = page.locator('.history-row');
  const days = [...first.events, ...next.events].map(event => new Date(event.at * 1000).toISOString().slice(0, 10));
  await expect(batchRows).toHaveCount(days.filter((day, index) => day !== days[index - 1]).length);
  const grouped = await batchRows.locator('h2').allTextContents();
  expect(grouped.reduce((total, label) => total + (Number.parseInt(label, 10) || 1), 0)).toBe(100);
  const batchSummary = batchRows.first().locator('summary');
  await batchSummary.focus();
  await expect(batchSummary).toBeFocused();
  await batchSummary.press('Enter');
  await expect(page.getByRole('link', { name: /Rust::Batch/ }).first()).toBeVisible();
  await batchSummary.press('Enter');
  await expect(page.getByRole('link', { name: /Rust::Batch/ })).toHaveCount(0);
  await batchSummary.press('Enter');
  const currentLink = page.getByRole('link', { name: /Rust::Batch/ }).first();
  const currentHref = await currentLink.getAttribute('href');
  expect(currentHref).toMatch(/digest=[a-f0-9]{64}/);
  await currentLink.click();
  await expect(page).toHaveURL(new URL(currentHref!, daemon.url).href);
  await expect(page.locator('.page-type')).toBeVisible();
  await expect(page.getByText('This historical pin is no longer current.', { exact: false })).toHaveCount(0);
  const stale = await add(draft('Rust::Stale'));
  const dropped = await add(draft('Rust::Dropped'));
  await post('/trus/types/drop', dropped.key);
  await page.goto(`${daemon.url}/#/history`);
  const dropRow = page.locator('.history-row').filter({ has: page.getByRole('heading', { name: 'drop', exact: true }) }).first();
  await dropRow.locator('summary').click();
  await expect(dropRow.getByText('Rust::Dropped · 1 · unavailable', { exact: true })).toBeVisible();
  await expect(dropRow.getByRole('link')).toHaveCount(0);
  const staleRow = page.locator('.history-row').filter({ hasText: 'Rust::Stale' }).first();
  await staleRow.locator('summary').click();
  const historicalLink = staleRow.getByRole('link', { name: 'Rust::Stale · 1', exact: true });
  await expect(historicalLink).toBeVisible();
  const replacement = draft('Rust::Stale');
  replacement.definition.model += '\n// replacement';
  replacement.schema_match.model_hash = createHash('sha256').update(replacement.definition.model).digest('hex');
  const replacementPin = await add(replacement);
  expect(replacementPin.digest).not.toBe(stale.digest);
  await historicalLink.click();
  await expect(page).toHaveURL(`${daemon.url}/#/type/${encodeURIComponent(stale.key.name)}/${stale.key.version}/overview?digest=${stale.digest}`);
  await expect(page.getByText('This historical pin is no longer current.', { exact: false })).toBeVisible();
  await expect(page.locator('.page-type')).toHaveCount(0);
  await expect(page.getByText(replacementPin.digest, { exact: true })).toHaveCount(0);
  const candidate = await add(draft('Rust::Prelock'));
  await post('/trus/types/review', { pin: candidate, reviewer: 'reviewer@trus', outcome: 'pass', notes: 'looks right' });
  const report = structuredClone(wire.report_request);
  if (report.evidence.kind !== 'report') throw new Error('expected report fixture');
  report.pin = candidate;
  delete report.lock_id;
  report.evidence.data.outcome = 'fail';
  await post('/trus/evidence', report);
  await page.goto(`${daemon.url}/#/signin`);
  await page.getByLabel('Name').fill(fixtureApprover.name);
  await page.getByLabel('Password').fill(fixtureApprover.password);
  await page.locator('form').getByRole('button', { name: 'Sign in' }).click();
  await expect(page.getByRole('button', { name: fixtureApprover.name, exact: true })).toBeVisible();
  await page.goto(`${daemon.url}/#/type/Rust%3A%3APrelock/1/evidence`);
  await expect(page.getByRole('heading', { name: 'Rust::Prelock · 1', exact: true })).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: /^fail$/ })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Lock', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Lock', exact: true }).click();
  await expect(page).toHaveURL(`${daemon.url}/#/approve/lock`);
  const row = await data<StoredType>(await request.get(`${daemon.url}/trus/type`, { params: candidate.key }));
  expect(row.state).toBe('proposed');
  const preview = await page.request.post(`${daemon.url}/trus/group/review`, {
    headers: { Origin: daemon.url },
    data: { action: 'lock', selection: [{ pin: row.pin, review_token: row.review_token }] },
  }).then(data<GroupReview>);
  expect(preview.omitted).toEqual([]);
  const selection = [];
  for (const event of first.events.slice(0, 12)) {
    const target = event.targets[0]!;
    const pin = { key: target.key, digest: target.digest! };
    await post('/trus/types/review', { pin, reviewer: 'reviewer@trus', outcome: 'pass', notes: 'checked' });
    const stored = await data<StoredType>(await request.get(`${daemon.url}/trus/type`, { params: target.key }));
    selection.push({ pin, review_token: stored.review_token });
  }
  await page.request.post(`${daemon.url}/trus/group`, {
    headers: { Origin: daemon.url },
    data: {action:'lock', selection},
  }).then(data<StoredType[]>);
  const batch = (await history()).events[0]!;
  expect(batch.action).toBe('lock');
  expect(batch.targets).toHaveLength(12);
  expect(batch.targets.map(target => target.digest).sort()).toEqual(selection.map(item => item.pin.digest).sort());
  await page.goto(`${daemon.url}/#/history`);
  const lockRow = page.locator('.history-row').filter({ has: page.getByRole('heading', { name: 'lock', exact: true }) }).first();
  await lockRow.getByText('12 types', { exact: true }).click();
  await expect(lockRow.getByRole('link')).toHaveCount(5);
  await lockRow.getByRole('button', { name: 'Show more' }).click();
  await expect(lockRow.getByRole('link')).toHaveCount(12);
});
