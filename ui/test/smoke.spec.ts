import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { expect, test, type APIResponse } from '@playwright/test';
import type {
  Action, AddRequest, EvidenceRequest, GroupReview, Pin, StoredType, TrusResponse, TypeKey, TypeSummary,
} from '../src/contracts/wire';
import { fixtureApprover, startDaemon, stopDaemon } from './daemon';

let daemon: Awaited<ReturnType<typeof startDaemon>>;
test.beforeAll(async ({}, info) => { info.setTimeout(720_000); daemon = await startDaemon(); });
test.afterAll(async () => { if (daemon) await stopDaemon(daemon); });

async function data<T>(response: APIResponse): Promise<T> {
  const body: TrusResponse<T> = await response.json();
  if (!response.ok() || !body.ok) {
    throw new Error(`${response.url()} returned ${response.status()}: ${JSON.stringify(body)}`);
  }
  return body.data;
}

function utc(at: number) {
  return new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' });
}

test('real daemon renders release comparisons, references, evidence, and group confirmation', async ({ page, request }) => {
  const wire: { add_request: AddRequest; report_request: EvidenceRequest; qa_request: EvidenceRequest } =
    JSON.parse(await readFile(new URL('./contract-wire.json', import.meta.url), 'utf8'));
  const show = async (key: TypeKey) => {
    const query = new URLSearchParams({ name: key.name, version: key.version });
    return data<StoredType>(await request.get(`${daemon.url}/trus/type?${query}`));
  };
  const post = (path: string, payload: object) =>
    request.post(`${daemon.url}${path}`, { data: payload, headers: { Origin: daemon.url } });
  const add = async (key: TypeKey, references: TypeKey[] = [], draft = false) => {
    const payload = structuredClone(wire.add_request);
    payload.key = key;
    payload.definition.references = references;
    const field = `version-${key.version}-${'long-cell-content-'.repeat(18)}`;
    payload.definition.kind = 'struct';
    payload.definition.schema = JSON.stringify({ type: 'object', properties: { [field]: { type: 'string' } } });
    payload.schema_match.schema_hash = createHash('sha256').update(payload.definition.schema).digest('hex');
    payload.schema_match.model_hash = createHash('sha256').update(payload.definition.model).digest('hex');
    const pin = await data<Pin>(await post('/trus/types', payload));
    if (!draft) {
      await data(await post('/trus/types/review', {
        pin, reviewer: 'ada@trus', outcome: 'pass', notes: 'schema checked',
      }));
    }
    return { pin, summary: `struct: ${field}` };
  };
  const change = async (action: Action, row: StoredType) => {
    const review = await data<GroupReview>(await post('/trus/group/review', {
      action, selection: [{ pin: row.pin, review_token: row.review_token }],
    }));
    expect(review.omitted).toEqual([]);
    await data(await post('/trus/group', review.group));
  };
  const addEvidence = async (row: StoredType) => {
    expect(row.state).toBe('locked');
    expect(row.lock_id).toBeTruthy();
    const report = { ...wire.report_request, pin: row.pin, lock_id: row.lock_id };
    await data(await post('/trus/evidence', report));
    const reported = await show(row.pin.key);
    const qa = structuredClone(wire.qa_request);
    if (qa.evidence.kind !== 'qa') throw new Error('expected QA fixture');
    qa.evidence.data.evidence_digest = reported.evidence_digest;
    await data(await post('/trus/evidence', { ...qa, pin: row.pin, lock_id: row.lock_id }));
  };

  // Seed a released predecessor so both catalogue cells have distinct schema summaries.
  await data(await post('/trus/session', fixtureApprover));
  const previous = await add({ name: 'Rust::Type', version: '0.0' });
  await change('lock', await show(previous.pin.key));
  await addEvidence(await show(previous.pin.key));
  await change('release', await show(previous.pin.key));

  const reference = await add({ name: 'Rust::Base', version: '0.1' });
  await change('lock', await show(reference.pin.key));
  await addEvidence(await show(reference.pin.key));
  await change('release', await show(reference.pin.key));
  const current = await add({ name: 'Rust::Type', version: '0.1' }, [reference.pin.key]);
  await add({ name: 'Rust::Type', version: '0.10' });
  await add({ name: 'Rust::Draft', version: '0.1' }, [], true);

  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(daemon.url);
  const home = page.getByRole('heading', { name: 'Type release history' });
  const currentType = page.getByRole('button', { name: 'Rust::Type · 0.1', exact: true });
  await expect(home).toBeVisible();
  await expect(page.getByText('draft 1', { exact: true })).toBeVisible();
  const statusFilter = page.getByRole('combobox', { name: 'Status filter' });
  await statusFilter.selectOption('draft');
  const draft = page.getByRole('row').filter({ has: page.getByRole('button', { name: 'Rust::Draft · 0.1' }) });
  await expect(draft.getByRole('cell', { name: 'draft', exact: true })).toBeVisible();
  await expect(currentType).toHaveCount(0);
  await statusFilter.selectOption('');
  const versionFilter = page.getByRole('combobox', { name: 'Version filter' });
  await expect(versionFilter.getByRole('option', { name: '0.1', exact: true })).toBeAttached();
  await expect(versionFilter.getByRole('option', { name: '0.10', exact: true })).toBeAttached();
  await versionFilter.selectOption('0.1');
  await expect(currentType).toBeVisible();
  await expect(page.getByRole('button', { name: 'Rust::Type · 0.10', exact: true })).toHaveCount(0);
  const navigation = page.getByRole('navigation', { name: 'Main navigation' });
  await navigation.getByRole('button', { name: 'Types', exact: true }).click();
  const typeRow = page.getByRole('row').filter({ hasText: 'Rust::Type' });
  await expect(typeRow.getByRole('button', { name: '0.1', exact: true })).toHaveCount(3);
  await expect(typeRow.getByRole('button', { name: '0.10', exact: true })).toHaveCount(3);
  await navigation.getByRole('button', { name: 'Home', exact: true }).click();
  await expect(currentType).toBeVisible();

  const catalogue = page.locator('table').filter({ has: page.locator('th').filter({ hasText: /^Before$/ }) });
  await expect(catalogue.locator('th').filter({ hasText: /^After$/ })).toBeVisible();
  const row = catalogue.locator('tbody tr').filter({ has: currentType });
  const before = row.locator('td').nth(4);
  const after = row.locator('td').nth(5);
  await expect(before).toHaveText(previous.summary);
  await expect(after).toHaveText(current.summary);
  const beforeBox = await before.boundingBox();
  const afterBox = await after.boundingBox();
  if (!beforeBox || !afterBox) throw new Error('comparison cells have no layout boxes');
  expect(beforeBox.x + beforeBox.width).toBeLessThanOrEqual(afterBox.x);

  await navigation.getByRole('button', { name: 'Sign in' }).click();
  await page.getByLabel('Name').fill(fixtureApprover.name);
  await page.getByLabel('Password').fill(fixtureApprover.password);
  await page.locator('form').getByRole('button', { name: 'Sign in' }).click();
  await expect(navigation.getByRole('button', { name: fixtureApprover.name })).toBeVisible();

  await currentType.click();
  await expect(page.getByRole('heading', { name: 'Rust::Type · 0.1' })).toBeVisible();
  await expect(page.locator('#references').getByRole('button', { name: 'Rust::Base · 0.1' })).toBeVisible();
  const proposed = await show(current.pin.key);
  const first = proposed.sign_offs.find(sign => sign.stage === 'first');
  if (!first) throw new Error('expected first sign-off');
  await page.getByRole('button', { name: 'Lock', exact: true }).click();
  const confirmation = page.getByRole('region', { name: 'Group confirmation' });
  await expect(confirmation.getByRole('heading', { name: 'Confirm lock' })).toBeVisible();
  await expect(confirmation.getByText('Selected Rust::Type · 0.1', { exact: true })).toBeVisible();
  await expect(confirmation.getByText(
    `ada@trus · pass · schema checked · ${new Date(first.at * 1000).toISOString()}`,
  )).toBeVisible();
  await confirmation.getByRole('button', { name: 'Confirm lock' }).click();
  await expect(confirmation).toHaveCount(0);
  await addEvidence(await show(current.pin.key));
  const locked = await show(current.pin.key);

  await page.reload();
  await expect(home).toBeVisible();
  await currentType.click();
  const signoffs = page.locator('#signoffs');
  const qa = locked.sign_offs.find(sign => sign.stage === 'qa');
  if (!qa) throw new Error('expected QA sign-off');
  await expect(signoffs.getByRole('heading', { name: 'First review' })).toBeVisible();
  await expect(signoffs.getByText(`Submitted by ada@trus · pass · ${utc(first.at)}`)).toBeVisible();
  await expect(signoffs.getByRole('heading', { name: 'QA review' })).toBeVisible();
  await expect(signoffs.getByText(`Submitted by ${qa.reviewer} · ${qa.outcome} · ${utc(qa.at)}`)).toBeVisible();
  const history = page.locator(`[id="history-${current.pin.digest}"]`);
  await expect(history.getByText(/propose · ada@trus ·/)).toBeVisible();
  await expect(history.getByText(/lock · fixture-approver ·/)).toBeVisible();
  const evidence = page.locator('#evidence');
  await expect(evidence.getByRole('link', { name: 'https://example.invalid/org/consumer.git' }))
    .toHaveAttribute('href', 'https://example.invalid/org/consumer.git');
  await expect(evidence.getByText('1'.repeat(40), { exact: true })).toBeVisible();
  await expect(evidence.getByRole('heading', { name: 'consumer / rust / wire / read' })).toBeVisible();
  await expect(evidence.getByText('types.json')).toBeVisible();
  await expect(evidence.getByText('2'.repeat(64), { exact: true })).toBeVisible();
  const currentSummary = (await data<TypeSummary[]>(await request.get(`${daemon.url}/trus/types?version=${current.pin.key.version}`)))
    .find(item => item.pin.key.name === current.pin.key.name);
  expect(currentSummary?.release_blocker, JSON.stringify(currentSummary)).toBeNull();

  const release = page.getByRole('button', { name: 'Release', exact: true });
  expect(await release.isEnabled()).toBe(true);
  await release.click();
  await expect(confirmation.getByRole('heading', { name: 'Confirm release' })).toBeVisible();
  expect(await confirmation.textContent()).toContain('Selected Rust::Type · 0.1');
  await confirmation.getByRole('button', { name: 'Confirm release' }).click();
  await expect(confirmation).toHaveCount(0);
  expect((await show(current.pin.key)).state).toBe('released');

  expect((await request.get(`${daemon.url}/ready`)).ok()).toBe(true);
  expect(await (await request.get(`${daemon.url}/health`)).text()).toContain('ok');
});
