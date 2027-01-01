import { createHash } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { expect, test, type APIResponse, type Locator } from '@playwright/test';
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

async function expectDiscussionNote(locator: Locator) {
  await expect(locator).toBeVisible();
  const style = await locator.evaluate(element => {
    const own = getComputedStyle(element), parent = element.parentElement;
    return { whiteSpace: own.whiteSpace, overflowWrap: own.overflowWrap, fontFamily: own.fontFamily,
      parentFontFamily: parent ? getComputedStyle(parent).fontFamily : '' };
  });
  expect(style.whiteSpace).toBe('pre-wrap');
  expect(style.overflowWrap).toBe('anywhere');
  expect(style.fontFamily).toBe(style.parentFontFamily);
}

function luminance(color: string) {
  const channels = color.match(/\d+/g)!.slice(0, 3).map(value => Number(value) / 255)
    .map(value => value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  return 0.2126 * channels[0]! + 0.7152 * channels[1]! + 0.0722 * channels[2]!;
}

async function contrastRatio(locator: Locator) {
  const { foreground, background } = await locator.evaluate(element => ({
    foreground: getComputedStyle(element).color,
    background: getComputedStyle(element.closest('.app-nav')!).backgroundColor,
  }));
  const values = [luminance(foreground), luminance(background)].sort((a, b) => b - a);
  return (values[0]! + 0.05) / (values[1]! + 0.05);
}

test('real daemon renders release comparisons, references, evidence, and group confirmation', async ({ page, request }) => {
  const version = (JSON.parse(await readFile(new URL('../../api/openapi.json', import.meta.url), 'utf8')) as { info: { version: string } }).info.version;
  const assets = await readdir(new URL('../dist/assets/', import.meta.url));
  const bundles = assets.filter(asset => asset.endsWith('.js'));
  expect(bundles).toHaveLength(1);
  const bundle = await readFile(new URL(`../dist/assets/${bundles[0]}`, import.meta.url), 'utf8');
  expect(bundle).not.toContain('modulepreload');
  expect(bundle).not.toMatch(/\bimport\s*\(/);
  const wire: { add_request: AddRequest; report_request: EvidenceRequest; qa_request: EvidenceRequest } =
    JSON.parse(await readFile(new URL('./contract-wire.json', import.meta.url), 'utf8'));
  const reviewNote = `Checked the exact submission.\nFollow-up: ${'longreviewtoken123'.repeat(30)}`;
  if (wire.qa_request.evidence.kind !== 'qa') throw new Error('expected QA fixture');
  wire.qa_request.evidence.data.notes = reviewNote;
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
        pin, reviewer: 'ada@trus', outcome: 'pass', notes: reviewNote,
      }));
    }
    return { pin, field };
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
  const sampleBefore = structuredClone(wire.add_request);
  sampleBefore.key = { name: 'Rust::Samples', version: '0.1' };
  sampleBefore.definition.samples[0]!.input = 'before sample input';
  sampleBefore.definition.samples[0]!.expected = 'before sample output';
  const sampleBeforePin = await data<Pin>(await post('/trus/types', sampleBefore));
  await data(await post('/trus/types/review', { pin: sampleBeforePin, reviewer: 'ada@trus', outcome: 'pass', notes: reviewNote }));
  await change('lock', await show(sampleBeforePin.key));
  await addEvidence(await show(sampleBeforePin.key));
  await change('release', await show(sampleBeforePin.key));
  const sampleAfter = structuredClone(sampleBefore);
  sampleAfter.key.version = '0.2';
  sampleAfter.definition.samples[0]!.input = 'current sample input';
  sampleAfter.definition.samples[0]!.expected = 'current sample output';
  const sampleAfterPin = await data<Pin>(await post('/trus/types', sampleAfter));
  await data(await post('/trus/types/review', { pin: sampleAfterPin, reviewer: 'ada@trus', outcome: 'pass', notes: reviewNote }));
  await add({ name: 'Rust::Rejected', version: '0.1' });

  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(daemon.url);
  const brand = page.getByRole('link', { name: `trus v${version}`, exact: true });
  const brandVersion = brand.locator('.brand__version');
  await expect(brand).toBeVisible();
  await expect(brand).toHaveAttribute('href', '#/types');
  for (const width of [1280, 390]) {
    await page.setViewportSize({ width, height: 900 });
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme });
      await expect(brandVersion).toBeVisible();
      expect(await contrastRatio(brandVersion)).toBeGreaterThanOrEqual(4.5);
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize({ width: 1280, height: 900 });
  const typeUrl = (key: TypeKey, tab: string) =>
    `${daemon.url}/#/type/${encodeURIComponent(key.name)}/${encodeURIComponent(key.version)}/${tab}`;
  const catalogue = page.getByRole('navigation', { name: 'Page sections' });
  const navigation = page.getByRole('navigation', { name: 'Main navigation' });
  const currentLink = page.getByRole('link', { name: 'Rust::Type', exact: true });
  const currentRow = page.getByRole('row').filter({ has: currentLink })
    .filter({ has: page.getByRole('cell', { name: '0.1', exact: true }) });
  const longerRow = page.getByRole('row').filter({ has: currentLink })
    .filter({ has: page.getByRole('cell', { name: '0.10', exact: true }) });

  await expect(page.getByRole('heading', { name: 'Types', exact: true })).toBeVisible();
  await catalogue.getByRole('link', { name: 'Draft 1', exact: true }).click();
  await expect(page).toHaveURL(`${daemon.url}/#/types/draft`);
  const draft = page.getByRole('row').filter({ has: page.getByRole('link', { name: 'Rust::Draft', exact: true }) });
  await expect(draft.getByRole('cell', { name: 'Draft', exact: true })).toBeVisible();
  await expect(currentLink).toHaveCount(0);
  await expect(page.getByRole('row')).toHaveCount(2);

  await catalogue.getByRole('link', { name: /^All / }).click();
  await expect(page).toHaveURL(`${daemon.url}/#/types/all`);
  const versions = page.getByRole('combobox', { name: 'Version filter' });
  await expect(currentRow).toBeVisible();
  await expect(longerRow).toBeVisible();
  await versions.selectOption('0.1');
  await expect(page).toHaveURL(`${daemon.url}/#/types/all?version=0.1`);
  await expect(currentRow).toBeVisible();
  await expect(longerRow).toHaveCount(0);
  await versions.selectOption('0.10');
  await expect(longerRow).toBeVisible();
  await expect(currentRow).toHaveCount(0);
  await versions.selectOption('');

  const query = page.getByRole('searchbox', { name: 'Find a type or field' });
  await query.fill(current.field);
  await expect(currentRow.getByRole('link', { name: `Definition changed since ${previous.pin.key.version}`, exact: true })).toBeVisible();
  await expect(page.getByRole('row')).toHaveCount(5); // The four matching 0.1 fixtures plus the table header.
  await expect(longerRow).toHaveCount(0);
  await expect(currentRow.getByRole('link', { name: 'Rust::Type', exact: true }))
    .toHaveAttribute('href', new URL(typeUrl(current.pin.key, 'overview')).hash);
  await currentRow.getByRole('link', { name: 'Rust::Type', exact: true }).click();
  await expect(page).toHaveURL(typeUrl(current.pin.key, 'overview'));
  await expect(page.getByRole('heading', { name: 'Rust::Type · 0.1', exact: true })).toBeVisible();
  await page.getByText('Technical IDs', { exact: true }).click();
  await expect(page.getByText(current.pin.digest, { exact: true })).toBeVisible();
  await page.locator('#references').getByRole('button', { name: 'Rust::Base · 0.1', exact: true }).click();
  await expect(page).toHaveURL(typeUrl(reference.pin.key, 'overview'));
  await expect(page.getByRole('heading', { name: 'Rust::Base · 0.1', exact: true })).toBeVisible();
  await page.getByText('Technical IDs', { exact: true }).click();
  await expect(page.getByText(reference.pin.digest, { exact: true })).toBeVisible();
  await page.goBack();
  await expect(page).toHaveURL(typeUrl(current.pin.key, 'overview'));
  const typeTabs = page.getByRole('navigation', { name: 'Type details' });
  await typeTabs.getByRole('button', { name: 'Changes', exact: true }).click();
  await expect(page).toHaveURL(typeUrl(current.pin.key, 'changes'));
  await expect(page.getByRole('heading', { name: `Changes since ${previous.pin.key.version}`, exact: true })).toBeVisible();
  const fields = page.getByRole('table', { name: 'Field changes' });
  const removed = fields.getByRole('row').filter({ hasText: `removed · ${previous.field}` });
  const added = fields.getByRole('row').filter({ hasText: `added · ${current.field}` });
  await expect(removed.getByText('Before · string · optional', { exact: true })).toBeVisible();
  await expect(added.getByText('After · string · optional', { exact: true })).toBeVisible();

  await navigation.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(page).toHaveURL(`${daemon.url}/#/signin`);
  await expect(page.getByRole('heading', { name: 'Sign in', exact: true })).toBeVisible();
  await page.getByLabel('Name').fill(fixtureApprover.name);
  await page.getByLabel('Password').fill(fixtureApprover.password);
  await page.locator('form').getByRole('button', { name: 'Sign in' }).click();
  await expect(navigation.getByRole('button', { name: fixtureApprover.name })).toBeVisible();
  await expect(page).toHaveURL(`${daemon.url}/#/types/needs-you`);
  const reviewGroup = async (button: string, action: Action, pin: Pin) => {
    const [response] = await Promise.all([
      page.waitForResponse(response => response.url() === `${daemon.url}/trus/group/review` && response.request().method() === 'POST'),
      page.getByRole('button', { name: button, exact: true }).click(),
    ]);
    const result = await response.json() as TrusResponse<GroupReview>;
    expect(result.ok, JSON.stringify(result)).toBe(true);
    if (result.ok) {
      expect(result.data.group.action).toBe(action);
      expect(result.data.group.selection.map(entry => entry.pin)).toEqual([pin]);
      expect(result.data.omitted).toEqual([]);
    }
  };
  await page.getByRole('link', { name: 'Rust::Rejected', exact: true }).click();
  const rejectionReason = 'Reject this result;\nrevise the sample.';
  await page.getByRole('button', { name: 'History', exact: true }).click();
  const discussion = page.getByRole('region', { name: 'Discussion' });
  await discussion.getByLabel('Rejection reason').fill(rejectionReason);
  await discussion.getByRole('button', { name: 'Reject proposal', exact: true }).click();
  await expect(page.getByText('Type rejected. Rust::Rejected · 0.1', { exact: true })).toBeVisible();
  const activeRejection = discussion.getByText(`Active rejection: ${rejectionReason}`, { exact: true });
  const discussionEntry = discussion.getByText(`Rejected · ${rejectionReason}`, { exact: true });
  await expectDiscussionNote(activeRejection);
  await expectDiscussionNote(discussionEntry);
  expect(await activeRejection.evaluate(element => element.textContent)).toBe(`Active rejection: ${rejectionReason}`);
  expect(await discussionEntry.evaluate(element => element.textContent)).toBe(`Rejected · ${rejectionReason}`);
  await navigation.getByRole('button', { name: 'Types', exact: true }).click();
  const rejectedRow = page.getByRole('row').filter({ has: page.getByRole('link', { name: 'Rust::Rejected', exact: true }) });
  const rejectionStatus = rejectedRow.getByText('Rejected', { exact: true });
  await expect(rejectionStatus).toBeVisible();
  const compactReason = rejectedRow.locator('.discussion-note');
  await expectDiscussionNote(compactReason);
  expect(await compactReason.evaluate(element => element.textContent)).toBe(rejectionReason);
  await page.setViewportSize({ width: 390, height: 900 });
  await expect(rejectionStatus).toBeVisible();
  await expectDiscussionNote(compactReason);
  await page.reload();
  await expect(rejectedRow.getByText('Rejected', { exact: true })).toBeVisible();
  await rejectedRow.getByRole('link', { name: 'Rust::Rejected', exact: true }).click();
  await page.getByRole('button', { name: 'History', exact: true }).click();
  const withdrawalReason = 'Correction is ready; restore review.';
  await page.getByLabel('Withdrawal reason').fill(withdrawalReason);
  await page.getByRole('button', { name: 'Withdraw rejection', exact: true }).click();
  await expect(page.getByText(`Active rejection: ${rejectionReason}`, { exact: true })).toHaveCount(0);
  const composer = page.locator('.discussion-composer textarea');
  const composerSize = () => composer.evaluate(element => {
    const field = element.getBoundingClientRect(), parent = element.parentElement!.getBoundingClientRect();
    return { width: field.width, parentWidth: parent.width, height: field.height, lineHeight: Number.parseFloat(getComputedStyle(element).lineHeight) };
  });
  const phoneSize = await composerSize();
  expect(Math.abs(phoneSize.width - phoneSize.parentWidth)).toBeLessThan(1);
  expect(Math.abs(phoneSize.height / phoneSize.lineHeight - 6)).toBeLessThan(0.1);
  await page.setViewportSize({ width: 1280, height: 900 });
  const desktopSize = await composerSize();
  expect(Math.abs(desktopSize.width - desktopSize.parentWidth)).toBeLessThan(1);
  expect(Math.abs(desktopSize.height / desktopSize.lineHeight - 10)).toBeLessThan(0.1);
  await navigation.getByRole('button', { name: 'Types', exact: true }).click();
  await expect(rejectedRow.getByRole('cell', { name: 'Draft', exact: true })).toBeVisible();
  await expect(rejectedRow.getByText('Rejected', { exact: true })).toHaveCount(0);
  const sampleLink = page.getByRole('link', { name: 'Rust::Samples', exact: true });
  const sampleRow = page.getByRole('row').filter({ has: sampleLink })
    .filter({ has: page.getByRole('cell', { name: '0.2', exact: true }) });
  await sampleRow.getByRole('checkbox', { name: 'Select Rust::Samples 0.2', exact: true }).check();
  await reviewGroup('Review to lock', 'lock', sampleAfterPin);
  const sampleApproval = page.getByRole('region', { name: 'Group confirmation' });
  await expect(sampleApproval.getByText('Only examples changed; projected fields are unchanged.', { exact: true })).toBeVisible();
  await expect(sampleApproval.locator('[aria-label="Previous samples"]')).toContainText('before sample input');
  await expect(sampleApproval.locator('[aria-label="Previous samples"]')).toContainText('before sample output');
  await expect(sampleApproval.locator('[aria-label="Current samples"]')).toContainText('current sample input');
  await expect(sampleApproval.locator('[aria-label="Current samples"]')).toContainText('current sample output');
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Clear selection', exact: true }).click();
  await currentRow.getByRole('checkbox', { name: 'Select Rust::Type 0.1', exact: true }).check();
  await reviewGroup('Review to lock', 'lock', current.pin);

  const approval = page.getByRole('region', { name: 'Group confirmation' });
  const included = approval.locator(':scope > article.approval-card');
  const acknowledge = page.getByRole('checkbox', { name: 'I have reviewed the changes above' });
  const confirmLock = page.getByRole('button', { name: 'Confirm lock', exact: true });
  await expect(page.getByRole('heading', { name: 'Lock 1 type?', exact: true }).or(page.getByRole('alert')).first()).toBeVisible();
  expect(await page.getByRole('alert').allTextContents()).toEqual([]);
  await expect(page).toHaveURL(`${daemon.url}/#/approve/lock`);
  await expect(page.getByRole('heading', { name: 'Lock 1 type?', exact: true })).toBeVisible();
  await expect(included).toHaveCount(1);
  await expect(included.getByRole('heading', { name: 'Rust::Type · 0.1', exact: true })).toBeVisible();
  await expect(included.getByText(current.pin.digest, { exact: true })).toBeVisible();
  await included.getByText('Evidence and sign-offs', { exact: true }).click();
  const proposed = await show(current.pin.key);
  const first = proposed.sign_offs.find(sign => sign.stage === 'first');
  if (!first) throw new Error('expected first sign-off');
  await expect(included.getByText(`ada@trus · pass · ${utc(first.at)}`, { exact: true })).toBeVisible();
  const firstNote = included.locator('.review-note');
  await expect(firstNote).toBeVisible(); expect(await firstNote.evaluate(element => element.textContent)).toBe(reviewNote);
  expect(await firstNote.evaluate(element => getComputedStyle(element).whiteSpace)).toBe('pre-wrap');
  expect(await firstNote.evaluate(element => getComputedStyle(element).fontFamily)).toContain('monospace');
  await page.setViewportSize({ width: 390, height: 900 });
  expect(await firstNote.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  await expect(confirmLock).toBeDisabled();
  await acknowledge.check();
  await confirmLock.click();
  await expect(page.getByText('lock succeeded.', { exact: true })).toBeVisible();
  const locked = await show(current.pin.key);
  expect(locked.pin).toEqual(current.pin);
  expect(locked.state).toBe('locked');
  await addEvidence(locked);
  const evidenced = await show(current.pin.key);
  const qa = evidenced.sign_offs.find(sign => sign.stage === 'qa');
  if (!qa) throw new Error('expected QA sign-off');

  const evidenceAddress = typeUrl(current.pin.key, 'evidence');
  const evidence = page.locator('#evidence');
  const report = evidence.getByRole('article').filter({ has: page.getByRole('heading', { name: 'consumer / rust / wire / read', exact: true }) });
  await page.goto(evidenceAddress);
  await expect(evidence.getByRole('heading', { name: 'Evidence', exact: true })).toBeVisible();
  await page.reload();
  await expect(page).toHaveURL(evidenceAddress);
  await expect(page.getByRole('heading', { name: 'Rust::Type · 0.1', exact: true })).toBeVisible();
  await page.getByText('Technical IDs', { exact: true }).click();
  await expect(page.getByText(current.pin.digest, { exact: true })).toBeVisible();
  await expect(report.getByRole('heading', { name: 'consumer / rust / wire / read', exact: true })).toBeVisible();
  const evidenceRow = evidence.getByRole('row').filter({ has: page.getByRole('heading', { name: 'consumer / rust / wire / read', exact: true }) });
  await expect(evidenceRow.getByRole('cell', { name: 'cargo test', exact: true })).toBeVisible();
  await report.getByText('Commit and artifacts', { exact: true }).click();
  await expect(report.getByRole('link', { name: 'https://example.invalid/org/consumer.git' }))
    .toHaveAttribute('href', 'https://example.invalid/org/consumer.git');
  await expect(report.getByText('1'.repeat(40), { exact: true })).toBeVisible();
  const artifact = report.getByRole('listitem').filter({ hasText: 'types.json' });
  await expect(artifact).toHaveText(`types.json · ${'2'.repeat(64)}`);
  const signoffs = evidence.locator('#signoffs');
  await expect(signoffs.getByRole('heading', { name: 'First review' })).toBeVisible();
  await expect(signoffs.getByText(`Submitted by ada@trus · pass · ${utc(first.at)}`, { exact: true })).toBeVisible();
  await expect(signoffs.getByRole('heading', { name: 'QA review' })).toBeVisible();
  await expect(signoffs.getByText(`Submitted by ${qa.reviewer} · ${qa.outcome} · ${utc(qa.at)}`, { exact: true })).toBeVisible();
  const qaNote = signoffs.locator('article').filter({ hasText: 'QA review' }).locator('.review-note');
  await expect(qaNote).toBeVisible(); expect(await qaNote.evaluate(element => element.textContent)).toBe(reviewNote);
  expect(await qaNote.evaluate(element => getComputedStyle(element).whiteSpace)).toBe('pre-wrap');
  expect(await qaNote.evaluate(element => getComputedStyle(element).fontFamily)).toContain('monospace');
  expect(await qaNote.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  await expect(signoffs.getByText(evidenced.evidence_digest, { exact: true })).toBeVisible();
  const summary = (await data<TypeSummary[]>(await request.get(`${daemon.url}/trus/types?version=${current.pin.key.version}`)))
    .find(item => item.pin.key.name === current.pin.key.name);
  expect(summary?.release_blocker, JSON.stringify(summary)).toBeNull();

  await typeTabs.getByRole('button', { name: 'History', exact: true }).click();
  await expect(page).toHaveURL(typeUrl(current.pin.key, 'history'));
  const history = page.locator(`[id="history-${current.pin.digest}"]`);
  await expect(history.getByText(/propose · ada@trus ·/)).toBeVisible();
  await expect(history.getByText(/lock · fixture-approver ·/)).toBeVisible();
  await reviewGroup('Review release', 'release', current.pin);
  await expect(page.getByRole('heading', { name: 'Release 1 type?', exact: true }).or(page.getByRole('alert')).first()).toBeVisible();
  expect(await page.getByRole('alert').allTextContents()).toEqual([]);
  await expect(page).toHaveURL(`${daemon.url}/#/approve/release`);
  await expect(page.getByRole('heading', { name: 'Release 1 type?', exact: true })).toBeVisible();
  await expect(included).toHaveCount(1);
  await expect(included.getByRole('heading', { name: 'Rust::Type · 0.1', exact: true })).toBeVisible();
  await expect(included.getByText(current.pin.digest, { exact: true })).toBeVisible();
  await included.getByText('Evidence and sign-offs', { exact: true }).click();
  await expect(included.getByText(`${qa.reviewer} · ${qa.outcome} · ${utc(qa.at)}`, { exact: true })).toBeVisible();
  await expect(included.getByRole('listitem').filter({ hasText: 'types.json' })).toHaveText(`types.json · ${'2'.repeat(64)}`);
  const confirmRelease = page.getByRole('button', { name: 'Confirm release', exact: true });
  await expect(confirmRelease).toBeDisabled();
  const finalArtifact = included.getByRole('listitem').filter({ hasText: 'types.json' });
  const footer = page.getByRole('contentinfo');
  const themes = new Map<string, string>();
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 });
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme });
      await expect(page.getByRole('heading', { name: 'Release 1 type?', exact: true })).toBeVisible();
      await finalArtifact.evaluate(element => element.scrollIntoView({ block: 'center' }));
      const artifactBox = await finalArtifact.boundingBox();
      const footerBox = await footer.boundingBox();
      const acknowledgeBox = await acknowledge.boundingBox();
      const cancelBox = await footer.getByRole('button', { name: 'Cancel', exact: true }).boundingBox();
      const confirmBox = await confirmRelease.boundingBox();
      if (!artifactBox || !footerBox || !acknowledgeBox || !cancelBox || !confirmBox) {
        throw new Error(`Missing approval layout boxes at ${width} in ${colorScheme}`);
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
      expect(artifactBox.y).toBeGreaterThanOrEqual(0);
      expect(artifactBox.y + artifactBox.height).toBeLessThanOrEqual(footerBox.y);
      expect(cancelBox.x + cancelBox.width).toBeLessThanOrEqual(confirmBox.x);
      expect(confirmBox.x + confirmBox.width).toBeLessThanOrEqual(width);
      expect(confirmBox.y + confirmBox.height).toBeLessThanOrEqual(900);
      if (width === 1440) expect(acknowledgeBox.x).toBeLessThan(cancelBox.x);
      else expect(acknowledgeBox.y + acknowledgeBox.height).toBeLessThanOrEqual(cancelBox.y);
      themes.set(colorScheme, await footer.evaluate(element => getComputedStyle(element).backgroundColor));
    }
  }
  expect(themes.get('light')).not.toBe(themes.get('dark'));
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize({ width: 1280, height: 900 });
  await acknowledge.check();
  await confirmRelease.click();
  await expect(page.getByText('release succeeded.', { exact: true })).toBeVisible();
  const released = await show(current.pin.key);
  expect(released.pin).toEqual(current.pin);
  expect(released.state).toBe('released');
  await navigation.getByRole('button', { name: 'Types', exact: true }).click();
  await catalogue.getByRole('link', { name: /^Released / }).click();
  await expect(page).toHaveURL(`${daemon.url}/#/types/released`);
  await expect(page.getByRole('heading', { name: 'Types', exact: true })).toBeVisible();
  await expect(currentRow.getByRole('cell', { name: 'Released', exact: true })).toBeVisible();
  await expect(longerRow).toHaveCount(0);

  expect((await request.get(`${daemon.url}/ready`)).ok()).toBe(true);
  expect(await (await request.get(`${daemon.url}/health`)).text()).toContain('ok');
});
