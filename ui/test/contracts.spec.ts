import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../src/App.vue';
import Home from '../src/contracts/Home.vue';
import Types from '../src/contracts/Types.vue';
import TypePage from '../src/contracts/Type.vue';
import Evidence from '../src/contracts/Evidence.vue';
import { createClient } from '../src/contracts/client';
import { clearSession, readSession, saveSession } from '../src/contracts/state';
import type { GroupReview, StoredType, TypeSummary } from '../src/contracts/wire';

const key = { name: 'Rust::Type', version: '0.10' };
const pin = { key, digest: 'pin-1' };
const summary: TypeSummary = {
  pin,
  kind: 'record',
  state: 'locked',
  previous: null,
  before: 'before source',
  after: 'after source',
  change: 'changed',
  release_blocker: null,
  review_token: 'review-1',
  released_order: null,
  released_at: null,
  passing_languages: ['rust', 'python'],
  last_change: { action: 'lock', actor: 'one@team', at: 10 },
};
const draft: TypeSummary = {
  ...summary,
  pin: { ...pin, key: { name: 'Draft::Type', version: '0.10' }, digest: 'pin-draft' },
  state: 'draft',
  release_blocker: { key, code: 'EVIDENCE_REQUIRED', reason: 'QA evidence missing' },
};
const otherVersion: TypeSummary = { ...summary, pin: { ...pin, key: { name: 'Rust::Type', version: '0.1' }, digest: 'pin-old' } };
const stored: StoredType = {
  pin,
  definition: {
    kind: 'record', model: 'after source', schema: '{"type":"object"}', renderings: { rust: 'struct A;' },
    samples: [{ id: 'case-1', valid: true, input: '{}', expected: '{}', source: 'fixture.json' }],
    layout: { size: 4 }, enum_text: { Alias: 'value' }, references: [{ name: 'Other', version: '1' }],
    required_cases: [
      { repo: 'consumer', language: 'rust', suite: 'wire', case_id: 'roundtrip' },
      { repo: 'consumer', language: 'python', suite: 'schema', case_id: 'required' },
    ],
  },
  schema_match: { model_hash: 'm', schema_hash: 's', outcome: 'pass', command: 'verify' },
  state: 'locked',
  sign_offs: [
    { stage: 'first', reviewer: 'one@team', outcome: 'pass', notes: 'first approved', at: 10, evidence_digest: null },
    { stage: 'qa', reviewer: 'two@team', outcome: 'pass', notes: 'QA approved', at: 20, evidence_digest: 'evidence-1' },
  ],
  lock_id: 'lock-1', evidence_digest: 'evidence-1', review_token: 'review-1',
  reports: [{ case: { repo: 'consumer', language: 'rust', suite: 'wire', case_id: 'roundtrip' }, outcome: 'pass', repo_url: 'https://example.test/consumer', commit: 'a'.repeat(40), command: 'cargo test', artifacts: [{ path: 'target/report.json', digest: 'b'.repeat(64) }] }],
  history: [{ action: 'lock', actor: 'one@team', at: 10 }, { action: 'release', actor: 'two@team', at: 20 }], used_by: [],
};
const envelope = (data: unknown, status = 200) => new Response(JSON.stringify(
  status === 401 ? { ok: false, error: { code: 'SESSION_REQUIRED', message: 'expired' } } : { ok: true, data },
), { status, headers: { 'content-type': 'application/json' } });
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(done => { resolve = done; });
  return { promise, resolve };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date('2026-12-24T20:00:00Z'));
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  clearSession();
});

describe('HTTP contract client', () => {
  it('uses same-origin credentials and decodes envelopes', async () => {
    let options: RequestInit | undefined;
    const fetcher = (async (_url: RequestInfo | URL, init?: RequestInit) => { options = init; return envelope([summary]); }) as typeof fetch;
    expect(await createClient(fetcher).list()).toEqual([summary]);
    expect(options?.credentials).toBe('same-origin');
  });
  it('separates connection failures from unknown HTTP failures', async () => {
    const disconnected = (async () => { throw Error('offline'); }) as typeof fetch;
    const unknown = (async () => new Response('not json', { status: 502 })) as typeof fetch;
    await expect(createClient(disconnected).list()).rejects.toMatchObject({ code: 'CONNECTION' });
    await expect(createClient(unknown).list()).rejects.toMatchObject({ code: 'UNAVAILABLE' });
    const unknownCode = (async () => new Response(JSON.stringify({ ok: false, error: { code: 'MADE_UP', message: 'unknown' } }), { status: 400 })) as typeof fetch;
    await expect(createClient(unknownCode).list()).rejects.toMatchObject({ code: 'UNAVAILABLE' });
    const legacy = (async () => new Response(JSON.stringify({ ok: false, error: { code: 'INPUT.INVALID', message: 'invalid input' } }), { status: 400 })) as typeof fetch;
    await expect(createClient(legacy).list()).rejects.toMatchObject({ code: 'INPUT_INVALID', message: 'invalid input' });
  });
  it('supports sign in, sign out, review and omission reasons', async () => {
    const review: GroupReview = { group: { action: 'release', selection: [] }, omitted: [{ key, code: 'EVIDENCE_REQUIRED', reason: 'QA missing' }] };
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => String(url).endsWith('/review') ? envelope(review) : init?.method === 'DELETE' ? envelope({ signed_out: true }) : envelope({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 })) as typeof fetch;
    const api = createClient(fetcher);
    expect((await api.review({ action: 'release', selection: [] })).omitted[0].reason).toBe('QA missing');
    expect(await api.signIn({ name: 'one', password: 'password' })).toHaveProperty('name', 'one@team');
    expect(await api.signOut()).toEqual({ signed_out: true });
  });
});

describe('ContractApp views and actions', () => {
  function mockFetch() {
    const requests: { url: string; init?: RequestInit }[] = [];
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path.startsWith('/trus/types')) return envelope([summary, draft, otherVersion]);
      if (path.startsWith('/trus/type')) {
        const query = new URL(path, 'http://test').searchParams;
        const match = [summary, draft, otherVersion].find(item => item.pin.key.name === query.get('name') && item.pin.key.version === query.get('version'));
        return envelope(match ? { ...stored, pin: match.pin } : stored);
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return envelope([stored]);
      if (path === '/trus/session') return envelope({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope({ signed_out: true });
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    return requests;
  }
  it('maps summary fields to columns, filters exact version and provides keyboard selection', async () => {
    mockFetch();
    const wrapper = mount(App, { attachTo: document.body });
    await flushPromises();
    expect(wrapper.text()).toContain('draft 1');
    expect(wrapper.text()).toContain('changed');
    expect(wrapper.text()).toContain('before source');
    expect(wrapper.text()).toContain('after source');
    expect(wrapper.text()).toContain('QA evidence missing');
    const checkbox = wrapper.get('[aria-label="Select Rust::Type 0.10"]');
    (checkbox.element as HTMLInputElement).focus();
    expect(document.activeElement).toBe(checkbox.element);
    await checkbox.trigger('click');
    expect((checkbox.element as HTMLInputElement).checked).toBe(true);
    await wrapper.get('[aria-label="Version filter"]').setValue('0.1');
    await flushPromises();
    expect(wrapper.findAll('tbody tr')).toHaveLength(1);
    expect(wrapper.findAll('tbody')[1].text()).toContain('0.1');
    expect(Array.from((wrapper.get('[aria-label="Version filter"]').element as HTMLSelectElement).options).map(option => option.value)).toEqual(['', '0.1', '0.10']);
    expect(wrapper.text()).toContain('draft 0');
    expect(wrapper.text()).toContain('Ready to release: 1');
    await wrapper.get('[aria-label="Version filter"]').setValue('0.10');
    await flushPromises();
    expect(wrapper.findAll('tbody')[1].findAll('tr')).toHaveLength(2);
    expect(wrapper.text()).toContain('draft 1');
    await wrapper.get('[aria-label="Status filter"]').setValue('draft');
    await flushPromises();
    expect(wrapper.text()).toContain('locked 0');
    expect(wrapper.text()).toContain('Ready to release: 1');
  });
  it('shows all deliverables, attribution, cases, references and history', async () => {
    mockFetch();
    const wrapper = mount(App, { attachTo: document.body });
    await flushPromises();
    await wrapper.findAll('tbody tr').find(row => row.text().includes('Rust::Type'))!.get('button').trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('Changes');
    expect(wrapper.text()).toContain('Schema');
    expect(wrapper.text()).toContain('Renderings');
    expect(wrapper.text()).toContain('fixture.json');
    expect(wrapper.text()).toContain('one@team');
    expect(wrapper.text()).toContain('two@team');
    expect(wrapper.text()).toContain('History');
    expect(wrapper.text()).toContain('Pin digest:');
    expect(wrapper.text()).toContain('record');
    expect(wrapper.text()).toContain('Stored layout');
    expect(wrapper.text()).toContain('Stored enum text');
    expect(wrapper.text()).toContain('Schema check');
    expect(wrapper.text()).toContain('Missing');
    expect(wrapper.text()).toContain('target/report.json');
    expect(wrapper.text()).not.toContain('\\n');
    const nav = wrapper.get('nav').findAll('button');
    await nav[1].trigger('click');
    expect(wrapper.text()).toContain('Kind');
    await wrapper.get('tbody button').trigger('click');
    await flushPromises();
    await wrapper.findAll('button').find(button => button.text() === 'Open evidence report')!.trigger('click');
    await nav[2].trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('Evidence report');
    expect(wrapper.text()).toContain('cargo test');
    expect(wrapper.text()).toContain('wire');
    expect(wrapper.text()).toContain('a'.repeat(40));
    expect(wrapper.text()).toContain('target/report.json');
    expect(wrapper.text()).toContain('b'.repeat(64));
    expect(wrapper.text()).toContain('QA review');
    await nav[3].trigger('click');
    expect(wrapper.text()).toContain('Name');
  });
  it('opens evidence for only the selected exact type version', async () => {
    const requests: string[] = [];
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      requests.push(path);
      if (path.startsWith('/trus/types')) return envelope([summary, draft, otherVersion]);
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Version filter"]').setValue('0.10');
    await wrapper.get('nav').findAll('button')[1].trigger('click');
    expect(wrapper.findAll('button').filter(button => button.text() === '0.1')).not.toHaveLength(0);
    await wrapper.findAll('tbody tr').find(row => row.text().includes('Rust::Type'))!.findAll('button').find(button => button.text() === '0.10')!.trigger('click');
    await flushPromises();
    await wrapper.findAll('button').find(button => button.text() === 'Open evidence report')!.trigger('click');
    await flushPromises();
    expect(requests).toContain('/trus/type?name=Rust%3A%3AType&version=0.10');
    expect(requests).not.toContain('/trus/type?name=Rust%3A%3AType&version=0.1');
    expect(requests.some(path => path.includes('Draft%3A%3AType'))).toBe(false);
  });
  it('shows latest released version and in-progress versions grouped by type name', async () => {
    const releasedOld: TypeSummary = { ...summary, pin: { ...pin, key: { name: 'Grouped', version: '1.0' }, digest: 'old' }, state: 'released', released_order: 2, released_at: 100 };
    const releasedLatest: TypeSummary = { ...releasedOld, pin: { ...releasedOld.pin, key: { name: 'Grouped', version: '2.0' }, digest: 'latest' }, released_order: 9, released_at: 200 };
    const inProgress: TypeSummary = { ...releasedOld, pin: { ...releasedOld.pin, key: { name: 'Grouped', version: '3.0' }, digest: 'progress' }, state: 'locked', released_order: null, released_at: null };
    const wrapper = mount(Types, { props: { items: [releasedOld, releasedLatest, inProgress], open: vi.fn(), stateFilter: 'ready' } });
    const row = wrapper.get('tbody tr');
    expect(row.text()).toContain('2.0');
    expect(row.text()).toContain('3.0');
    expect(row.text()).not.toContain('1.0 · released');
    expect(row.text()).toContain('UTC');
    expect(row.findAll('td')[3].text()).toBe('2.0');
    expect(row.findAll('td')[4].text()).toContain('3.0');
  });
  it('shows ready status and one released summary row per version', async () => {
    const ready = { ...summary, state: 'locked' as const, release_blocker: null };
    const released = { ...summary, pin: { ...pin, key: { name: 'Released', version: '2' }, digest: 'released' }, state: 'released' as const, released_at: 45 };
    const clear = vi.fn();
    const selectVisible = vi.fn();
    const wrapper = mount(Home, { props: {
      items: [ready, released], versions: ['0.10', '2'], stateCounts: { draft: 0, proposed: 0, locked: 1, ready: 1, released: 1 },
      readyCount: 1, releaseSummary: [{ version: '2', count: 1, latest: 45 }], selected: [], versionFilter: '', stateFilter: '',
      toggle: vi.fn(), open: vi.fn(), history: vi.fn(), clear, selectVisible,
    } });
    expect(wrapper.text()).toContain('Ready to release');
    expect(wrapper.get('[aria-label="Released versions"]').text()).toContain('2');
    expect(wrapper.get('[aria-label="Released versions"]').text()).toContain('1970');
    expect(wrapper.text()).toContain('0 selected');
    expect(wrapper.findAll('table')[1]!.element.compareDocumentPosition(wrapper.get('[aria-label="Selection actions"]').element) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    await wrapper.findAll('button').find(button => button.text() === 'Select visible types')!.trigger('click');
    expect(selectVisible).toHaveBeenCalledWith(['released', 'pin-1']);
    await wrapper.setProps({ selected: ['pin-1'] });
    await wrapper.findAll('button').find(button => button.text() === 'Clear selection')!.trigger('click');
    expect(clear).toHaveBeenCalledOnce();
  });
  it('filters Home by name and kind, orders versions stably, and separates history navigation', async () => {
    const history = vi.fn();
    const open = vi.fn();
    const clear = vi.fn();
    const wrapper = mount(Home, { props: {
      items: [otherVersion, summary, draft], versions: ['0.1', '0.10'], stateCounts: { draft: 1, proposed: 0, locked: 0, ready: 2, released: 0 },
      readyCount: 2, releaseSummary: [], selected: [], versionFilter: '', stateFilter: '', toggle: vi.fn(), open, history, clear,
    } });
    expect(wrapper.findAll('tbody tr').map(row => row.text())).toEqual([
      expect.stringContaining('Draft::Type'), expect.stringContaining('Rust::Type'), expect.stringContaining('Rust::Type'),
    ]);
    await wrapper.get('[aria-label="Find a type"]').setValue('rust');
    expect(wrapper.findAll('tbody tr')).toHaveLength(2);
    await wrapper.get('[aria-label="Kind filter"]').setValue('record');
    expect(wrapper.findAll('tbody tr')).toHaveLength(2);
    expect(clear).toHaveBeenCalledTimes(2);
    await wrapper.get('[aria-label="Find a type"]').setValue('missing');
    expect(wrapper.text()).toContain('No types match these filters.');
    await wrapper.get('[aria-label="Find a type"]').setValue('Rust::Type');
    await wrapper.get('tbody button').trigger('click');
    expect(open).toHaveBeenCalledWith('Rust::Type', '0.1');
    await wrapper.get('tbody a').trigger('click');
    expect(history).toHaveBeenCalledWith('Rust::Type', '0.1');
  });
  it('keeps passing languages and change attribution attached to each exact version', () => {
    const old = { ...summary, pin: { ...pin, key: { name: 'Grouped', version: '1.0' }, digest: 'group-old' }, passing_languages: ['python'] };
    const current = { ...summary, pin: { ...pin, key: { name: 'Grouped', version: '2.0' }, digest: 'group-current' }, passing_languages: ['rust'], last_change: { action: 'release' as const, actor: 'two@team', at: 20 } };
    const wrapper = mount(Types, { props: { items: [current, old], open: vi.fn(), stateFilter: '' } });
    const cells = wrapper.get('tbody tr').findAll('td');
    expect(wrapper.get('thead').text()).toContain('In progress');
    expect(wrapper.get('thead').text()).toContain('Passing tests');
    expect(wrapper.get('thead').text()).toContain('Last change');
    expect(cells[4].text()).toContain('1.0');
    expect(cells[5].text()).toContain('1.0 · python');
    expect(cells[5].text()).toContain('2.0 · rust');
    expect(cells[6].text()).toContain('1.0 · lock by one@team');
    expect(cells[6].text()).toContain('2.0 · release by two@team');
  });
  it('filters Types by kind on the visible version and displays only visible kinds', async () => {
    const record: TypeSummary = { ...summary, pin: { ...pin, key: { name: 'Mixed', version: '1' }, digest: 'mixed-record' }, kind: 'record' };
    const enumeration: TypeSummary = { ...summary, pin: { ...pin, key: { name: 'Mixed', version: '2' }, digest: 'mixed-enum' }, kind: 'enum' };
    const wrapper = mount(Types, { props: { items: [record, enumeration], open: vi.fn(), stateFilter: '' } });
    await wrapper.get('[aria-label="Version filter"]').setValue('1');
    expect(wrapper.get('tbody tr').findAll('td')[1].text()).toBe('record');
    await wrapper.get('[aria-label="Version filter"]').setValue('2');
    await wrapper.get('[aria-label="Kind filter"]').setValue('record');
    expect(wrapper.text()).toContain('No types match these filters.');
  });
  it('clears selected pins and pending review when Home name or kind filters change', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    mockFetch();
    const wrapper = mount(App, { attachTo: document.body });
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(true);
    await wrapper.get('[aria-label="Find a type"]').setValue('Draft');
    await flushPromises();
    expect(wrapper.text()).toContain('0 selected');
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
    await wrapper.get('[aria-label="Find a type"]').setValue('');
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(true);
    await wrapper.get('[aria-label="Kind filter"]').setValue('record');
    await flushPromises();
    expect(wrapper.text()).toContain('0 selected');
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
  });
  it('shows bounded model, schema and rendering diffs and disables blocked release', () => {
    const previous = { ...stored, pin: { ...pin, key: { ...key, version: '0.9' } }, definition: { ...stored.definition, model: 'before source', schema: '{"type":"string"}', renderings: { rust: 'struct Before;' } } };
    const blocked = { ...summary, release_blocker: { key, code: 'EVIDENCE_REQUIRED' as const, reason: 'Required Python case is missing' } };
    const wrapper = mount(TypePage, { props: { item: stored, summary: blocked, previous, open: vi.fn() } });
    expect(wrapper.text()).toContain('− before source');
    expect(wrapper.text()).toContain('+ after source');
    expect(wrapper.text()).toContain('JSON Schema diff');
    expect(wrapper.text()).toContain('rust rendering diff');
    expect(wrapper.text()).toContain('Required Python case is missing');
    expect(wrapper.findAll('button').find(button => button.text() === 'Release')?.attributes('disabled')).toBeDefined();
    const longPage = mount(TypePage, { props: {
      item: { ...stored, definition: { ...stored.definition, model: Array.from({ length: 100 }, (_, index) => `new ${index}`).join('\n') } },
      summary, previous: { ...previous, definition: { ...previous.definition, model: Array.from({ length: 100 }, (_, index) => `old ${index}`).join('\n') } }, open: vi.fn(),
    } });
    expect(longPage.get('#changes pre').text().split('\n').filter(line => line.startsWith('…'))).toEqual(['… changed lines omitted']);
  });
  it('finds late model, schema and rendering changes after a long common prefix', () => {
    const prefix = Array.from({ length: 100 }, (_, index) => `same ${index}`).join('\n');
    const previous = { ...stored, definition: { ...stored.definition, model: prefix, schema: prefix, renderings: { rust: prefix } } };
    const item = { ...stored, definition: { ...stored.definition, model: `${prefix}\nmodel-late`, schema: `${prefix}\nschema-late`, renderings: { rust: `${prefix}\nrust-late` } } };
    const wrapper = mount(TypePage, { props: { item, summary, previous, open: vi.fn() } });
    expect(wrapper.text()).toContain('+ model-late');
    expect(wrapper.text()).toContain('+ schema-late');
    expect(wrapper.text()).toContain('+ rust-late');
  });
  it('marks identical definitions as unchanged and keeps both sides of bounded replacements', () => {
    const identical = mount(TypePage, { props: { item: stored, summary, previous: stored, open: vi.fn() } });
    expect(identical.text()).toContain('No changes; inputs are identical');
    const before = Array.from({ length: 100 }, (_, index) => `old ${index}`).join('\n');
    const after = Array.from({ length: 100 }, (_, index) => `new ${index}`).join('\n');
    const replaced = mount(TypePage, { props: {
      item: { ...stored, definition: { ...stored.definition, model: after } }, summary,
      previous: { ...stored, definition: { ...stored.definition, model: before } }, open: vi.fn(),
    } });
    const diff = replaced.get('#changes pre').text();
    expect(diff).toContain('− old 0');
    expect(diff).toContain('+ new 0');
    expect(diff.split('\n').filter(line => line.startsWith('…'))).toEqual(['… changed lines omitted']);
    expect(diff.split('\n').length).toBeLessThanOrEqual(80);
  });
  it('keeps case reports distinct when slash-delimited labels would collide', () => {
    const first = { repo: 'a/b', language: 'c', suite: 'd', case_id: 'e' };
    const second = { repo: 'a', language: 'b/c', suite: 'd', case_id: 'e' };
    const item = { ...stored, definition: { ...stored.definition, required_cases: [first, second] }, reports: [
      { ...stored.reports[0]!, case: first, outcome: 'pass' as const },
      { ...stored.reports[0]!, case: second, outcome: 'fail' as const, commit: 'b'.repeat(40) },
    ] };
    const wrapper = mount(Evidence, { props: { item, open: vi.fn() } });
    const groups = wrapper.findAll('article').filter(group => group.find('h2').exists());
    expect(groups).toHaveLength(2);
    expect(groups[0]!.text()).toContain('a/b / c / d / e');
    expect(groups[0]!.text()).toContain('pass');
    expect(groups[1]!.text()).toContain('a / b/c / d / e');
    expect(groups[1]!.text()).toContain('fail');
  });
  it('does not show Draft actions and clears reviewed selection before confirmation', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const requests = mockFetch();
    const wrapper = mount(App);
    await flushPromises();
    const draftRow = wrapper.get('[aria-label="Select Draft::Type 0.10"]').element.closest('tr')!;
    expect(draftRow.textContent).toContain('Draft');
    expect(draftRow.textContent).not.toContain('Lock');
    expect(draftRow.textContent).not.toContain('Release');
    const checkbox = wrapper.get('[aria-label="Select Rust::Type 0.10"]');
    await checkbox.setValue(true);
    const release = wrapper.findAll('button').find(button => button.text() === 'Review release');
    expect(release).toBeDefined();
    await release!.trigger('click');
    await flushPromises();
    const confirm = wrapper.findAll('button').find(button => button.text() === 'Confirm release');
    expect(confirm).toBeDefined();
    expect(wrapper.text()).toContain('two@team · pass · QA approved');
    expect(wrapper.text()).toContain('permanently releases');
    await wrapper.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
    expect(requests.filter(request => request.url === '/trus/group').length).toBe(0);
    await wrapper.get('[aria-label="Select Draft::Type 0.10"]').setValue(true);
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
    expect(requests.filter(request => request.url === '/trus/group').length).toBe(0);
  });
  it('renders omitted reasons, confirms reviewed group only, and supports signed-in navigation', async () => {
    const requests: { url: string; init?: RequestInit }[] = [];
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path.startsWith('/trus/types')) return envelope([summary, otherVersion]);
      if (path === '/trus/group/review') {
        const group = JSON.parse(String(init?.body));
        return envelope({ group, omitted: [{ key, code: 'EVIDENCE_REQUIRED', reason: 'QA sign-off missing' }] });
      }
      if (path === '/trus/session') return envelope({ name: 'reviewer@team', expires_at: Date.now() / 1000 + 3600 });
      if (path === '/trus/group') return envelope([stored]);
      if (path.startsWith('/trus/type')) {
        const query = new URL(path, 'http://test').searchParams;
        const match = [summary, otherVersion].find(item => item.pin.key.name === query.get('name') && item.pin.key.version === query.get('version'));
        return envelope(match ? { ...stored, pin: match.pin } : stored);
      }
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App, { attachTo: document.body });
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.get('[aria-label="Select Rust::Type 0.1"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('Sign in');
    expect(requests.some(request => request.url === '/trus/group/review')).toBe(false);
    await wrapper.get('input[autocomplete="username"]').setValue('reviewer@team');
    await wrapper.get('input[autocomplete="current-password"]').setValue('password');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(requests.some(request => request.url === '/trus/group/review')).toBe(false);
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.get('[aria-label="Select Rust::Type 0.1"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('QA sign-off missing');
    expect(wrapper.text()).toContain('target/report.json');
    expect(wrapper.text()).toContain('b'.repeat(64));
    expect(document.activeElement).toBe(wrapper.get('[aria-label="Group confirmation"]').element);
    expect(JSON.parse(String(requests.find(request => request.url === '/trus/group/review')?.init?.body)).selection).toHaveLength(2);
    expect(wrapper.text()).toContain('Sign out');
    expect(readSession()?.name).toBe('reviewer@team');
    expect(wrapper.findAll('button').find(button => button.text() === 'Confirm release')?.attributes('disabled')).toBeUndefined();
    await wrapper.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await flushPromises();
    const reviewed = JSON.parse(String(requests.find(request => request.url === '/trus/group/review')?.init?.body));
    const sent = JSON.parse(String(requests.find(request => request.url === '/trus/group')?.init?.body));
    expect(sent).toEqual(reviewed);
    await wrapper.get('nav').findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(readSession()).toBeUndefined();
    wrapper.unmount();
  });
  it('reviews a selected mutual-reference group as one exact group', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const requests: { url: string; init?: RequestInit }[] = [];
    const second: TypeSummary = { ...summary, pin: { ...pin, key: { name: 'Other', version: '1' }, digest: 'pin-2' } };
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path.startsWith('/trus/types')) return envelope([summary, second]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path.startsWith('/trus/type')) {
        const query = new URL(path, 'http://test').searchParams;
        const match = [summary, second].find(item => item.pin.key.name === query.get('name') && item.pin.key.version === query.get('version'));
        return envelope(match ? { ...stored, pin: match.pin } : stored);
      }
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.get('[aria-label="Select Other 1"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    const submitted = JSON.parse(String(requests.find(request => request.url === '/trus/group/review')?.init?.body));
    expect(submitted.selection.map((item: { pin: { key: { name: string } } }) => item.pin.key.name)).toEqual(['Rust::Type', 'Other']);
    expect(wrapper.text()).toContain('Selected Other · 1');
  });
  it('disables confirm and asks for sign-in when session expires', async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-12-24T18:00:00Z'));
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 2 });
    const requests: { url: string; init?: RequestInit }[] = [];
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path.startsWith('/trus/type')) return envelope(stored);
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.findAll('button').find(button => button.text() === 'Confirm release')?.attributes('disabled')).toBeUndefined();
    await vi.advanceTimersByTimeAsync(2001);
    await flushPromises();
    expect(readSession()).toBeUndefined();
    expect(wrapper.text()).toContain('Sign in to confirm');
    const confirm = wrapper.findAll('button').find(button => button.text() === 'Confirm release')!;
    expect(confirm.attributes('disabled')).toBeDefined();
    await confirm.trigger('click');
    expect(requests.some(request => request.url === '/trus/group')).toBe(false);
  });
  it('clears a reloaded session in App after 401', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 600 });
    const fetcher = (async () => new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'expired' } }), { status: 401 })) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    expect(wrapper.text()).toContain('expired');
    await flushPromises();
    expect(readSession()).toBeUndefined();
    expect(wrapper.text()).toContain('expired');
  });
  it('preserves an active session after rejected credentials and an unavailable sign-out', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 600 });
    let signOuts = 0;
    const fetcher = (async (_url: RequestInfo | URL, init?: RequestInit) => init?.method === 'POST'
      ? new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'credentials rejected' } }), { status: 401 })
      : init?.method === 'DELETE' ? ++signOuts === 1 ? new Response('not json', { status: 503 }) : envelope(null, 401) : envelope([summary])) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('nav').findAll('button').find(button => button.text() === 'one@team')!.trigger('click');
    await wrapper.get('input[autocomplete="username"]').setValue('one@team');
    await wrapper.get('input[autocomplete="current-password"]').setValue('wrong');
    await wrapper.get('form').trigger('submit');
    await flushPromises();
    expect(wrapper.text()).toContain('Name or password was not accepted.');
    expect(readSession()?.name).toBe('one@team');
    expect(wrapper.get('nav').text()).toContain('one@team');
    await wrapper.get('nav').findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('Trus returned HTTP 503.');
    expect(readSession()?.name).toBe('one@team');
    expect(wrapper.get('nav').text()).toContain('one@team');
    await wrapper.get('nav').findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(readSession()).toBeUndefined();
    expect(wrapper.get('nav').text()).toContain('Sign in');
  });
  it('publishes only the latest completed group snapshot when review requests overlap', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const first = deferred<Response>();
    let reviews = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, otherVersion]);
      if (path === '/trus/group/review') {
        reviews += 1;
        if (reviews === 1) return first.promise;
        return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      }
      if (path.startsWith('/trus/type')) {
        const query = new URL(path, 'http://test').searchParams;
        const match = [summary, otherVersion].find(item => item.pin.key.name === query.get('name') && item.pin.key.version === query.get('version'))!;
        return envelope({ ...stored, pin: match.pin });
      }
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.1"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('Selected Rust::Type · 0.1');
    first.resolve(envelope({
      group: { action: 'release', selection: [{ pin, review_token: summary.review_token }] },
      omitted: [],
    }));
    await flushPromises();
    expect(wrapper.text()).toContain('Selected Rust::Type · 0.1');
    expect(wrapper.text()).toContain('Selected Rust::Type · 0.10');
  });
  it('keeps a delayed detail response from replacing a later page', async () => {
    const delayed = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return delayed.promise;
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('tbody button').trigger('click');
    await flushPromises();
    await wrapper.get('nav').findAll('button')[1].trigger('click');
    delayed.resolve(envelope(stored));
    await flushPromises();
    expect(wrapper.get('h1').text()).toBe('Types');
    expect(wrapper.text()).not.toContain('Sign-offs');
  });
  it('rejects review details whose exact token differs from the reviewed group', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') {
        const group = JSON.parse(String(init?.body));
        group.selection[0].review_token = 'new-review-token';
        return envelope({ group, omitted: [] });
      }
      if (path.startsWith('/trus/type')) return envelope(stored);
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(wrapper.text()).toContain('The reviewed type snapshot no longer matches the selected group.');
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
  });
  it('keeps the transition guard through navigation until the server request completes', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    let transitions = 0;
    let lists = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) { lists += 1; return envelope([summary]); }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') { transitions += 1; return transition.promise; }
      if (path.startsWith('/trus/type')) return envelope(stored);
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    const confirm = wrapper.findAll('button').find(button => button.text() === 'Confirm release')!;
    await confirm.trigger('click');
    expect(confirm.attributes('disabled')).toBeDefined();
    await wrapper.get('nav').findAll('button')[1]!.trigger('click');
    expect(wrapper.get('h1').text()).toBe('Types');
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(transitions).toBe(1);
    expect(lists).toBe(4);
    expect(wrapper.get('h1').text()).toBe('Types');
  });
  it('clears a failed transition snapshot and reloads current state', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let listCalls = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) { listCalls += 1; return envelope([summary]); }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return new Response(JSON.stringify({ ok: false, error: { code: 'STATE_CONFLICT', message: 'stale group' } }), { status: 409 });
      if (path.startsWith('/trus/type')) return envelope(stored);
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const wrapper = mount(App);
    await flushPromises();
    await wrapper.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await wrapper.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    await wrapper.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await flushPromises();
    expect(listCalls).toBe(3);
    expect(wrapper.text()).toContain('stale group');
    expect(wrapper.findAll('button').some(button => button.text() === 'Confirm release')).toBe(false);
  });
});

describe('views re-read daemon state (.162, .163)', () => {
  function setup(state: { reports: typeof stored.reports; token: string }) {
    const calls: string[] = [];
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url); calls.push(`${init?.method ?? 'GET'} ${path}`);
      const now = { ...summary, review_token: state.token };
      if (path.startsWith('/trus/types')) return envelope([now]);
      if (path.startsWith('/trus/type')) return envelope({ ...stored, review_token: state.token, reports: state.reports });
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') { state.reports = []; state.token = 'review-2'; return envelope([{ ...stored, reports: state.reports }]); }
      return envelope([stored]);
    }) as typeof fetch);
    return calls;
  }
  const nav = (w: ReturnType<typeof mount>, label: string) => w.findAll('nav button').find(b => b.text() === label)!.trigger('click');
  it('Evidence page refetches after an unlock made from Home', async () => {
    const state = { reports: stored.reports, token: 'review-1' };
    const calls = setup(state);
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(b => b.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await nav(w, 'Home');
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(b => b.text() === 'Review unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(b => b.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    calls.length = 0;
    await nav(w, 'Evidence');
    await flushPromises();
    expect(w.text()).not.toContain('https://example.test/consumer');
    expect(calls).toContain('GET /trus/type?name=Rust%3A%3AType&version=0.10');
  });
  it('navigating Home re-reads summaries after an external write', async () => {
    const state = { reports: stored.reports, token: 'review-1' };
    const calls = setup(state);
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const w = mount(App);
    await flushPromises();
    state.token = 'review-2';
    calls.length = 0;
    await nav(w, 'Types');
    await nav(w, 'Home');
    await flushPromises();
    expect(calls).toContain('GET /trus/types');
  });
});

describe('fresh review snapshots and visible current state', () => {
  it('review sends the fresh token for an explicitly chosen existing pin', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let token = 'review-1';
    let sent: unknown;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([{ ...summary, review_token: token }]);
      if (path === '/trus/group/review') {
        sent = JSON.parse(String(init?.body));
        return envelope({ group: sent, omitted: [] });
      }
      if (path.startsWith('/trus/type')) return envelope({ ...stored, review_token: token });
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    token = 'review-2';
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(sent).toEqual({ action: 'release', selection: [{ pin, review_token: 'review-2' }] });
    expect(w.text()).toContain('Selected Rust::Type · 0.10');
  });
  it('a missing selected pin produces a visible omission without an empty submission', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let present = true;
    let reviewCalls = 0;
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(present ? [summary] : []);
      if (path === '/trus/group/review') reviewCalls += 1;
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    present = false;
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('Omitted Rust::Type · 0.10: The selected type is no longer in the catalogue.');
    expect(reviewCalls).toBe(0);
    expect(w.findAll('button').find(button => button.text() === 'Confirm release')?.attributes('disabled')).toBeDefined();
  });
  it.each(['newer response first', 'older response first'])('opening Types while the initial catalogue load is pending resolves %s', async order => {
    const older = deferred<Response>();
    const newer = deferred<Response>();
    let reads = 0;
    const oldItem = { ...summary, pin: { ...pin, key: { name: 'Old::Type', version: '1' }, digest: 'old' } };
    const newItem = { ...summary, pin: { ...pin, key: { name: 'New::Type', version: '1' }, digest: 'new' } };
    const fetcher = (async () => ++reads === 1 ? older.promise : newer.promise) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('nav').findAll('button')[1]!.trigger('click');
    expect(w.text()).toContain('Loading current catalogue');
    if (order === 'newer response first') {
      newer.resolve(envelope([newItem]));
      await flushPromises();
      older.resolve(envelope([oldItem]));
    } else {
      older.resolve(envelope([oldItem]));
      await flushPromises();
      expect(w.text()).toContain('Loading current catalogue');
      newer.resolve(envelope([newItem]));
    }
    await flushPromises();
    expect(w.get('h1').text()).toBe('Types');
    expect(w.text()).toContain('New::Type');
    expect(w.text()).not.toContain('No types match');
  });
  it.each(['opening response first', 'reconciliation response first'])('keeps Type B visible when transition reconciliation overlaps its list read: %s', async order => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const opening = deferred<Response>();
    const reconcile = deferred<Response>();
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    const bStored = { ...stored, pin: b.pin };
    let holdList: (() => Promise<Response>) | undefined;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return holdList ? holdList() : envelope([summary, b]);
      if (path.startsWith('/trus/type')) return envelope(new URL(path, 'http://test').searchParams.get('name') === 'Type::B' ? bStored : stored);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await w.get('nav').findAll('button')[1]!.trigger('click');
    holdList = () => opening.promise;
    await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('button').trigger('click');
    await flushPromises();
    holdList = () => reconcile.promise;
    transition.resolve(envelope([stored]));
    await flushPromises();
    if (order === 'opening response first') {
      opening.resolve(envelope([summary, b]));
      await flushPromises();
      reconcile.resolve(envelope([summary, b]));
    } else {
      reconcile.resolve(envelope([summary, b]));
      await flushPromises();
      opening.resolve(envelope([summary, b]));
    }
    await flushPromises();
    expect(w.get('h1').text()).toBe('Type::B · 1');
    expect(w.text()).not.toContain('No types are stored.');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });
  it('re-reads the catalogue when successful sign-in enters Home', async () => {
    let signedIn = false;
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(signedIn ? [draft] : [summary]);
      if (path === '/trus/session') { signedIn = true; return envelope({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 }); }
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('nav').findAll('button')[3]!.trigger('click');
    await w.get('input[autocomplete="username"]').setValue('one');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    expect(w.text()).toContain('Draft::Type');
    expect(w.get('h1').text()).not.toBe('Sign in');
  });
  it('keeps a successful transition visible when its following catalogue read fails', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let listCalls = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) {
        listCalls += 1;
        return listCalls === 3
          ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'catalogue refresh failed' } }), { status: 503 })
          : envelope([summary]);
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return envelope([stored]);
      if (path.startsWith('/trus/type')) return envelope(stored);
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('catalogue refresh failed');
    expect(w.text()).toContain('Rust::Type · 0.10');
    expect(w.text()).toContain('release succeeded');
    expect(w.text()).toContain('stale and review is disabled');
    expect(w.get('[aria-label="Select Rust::Type 0.10"]').attributes('disabled')).toBeDefined();
  });
  it('a refused transition refreshes the exact Type page after conflict', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let state: TypeSummary = summary;
    let detailState: StoredType = stored;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([state]);
      if (path.startsWith('/trus/type')) return envelope(detailState);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') {
        state = { ...state, state: 'proposed', review_token: 'review-2' };
        detailState = { ...detailState, state: 'proposed', review_token: 'review-2', reports: [], sign_offs: [detailState.sign_offs[0]!] };
        return new Response(JSON.stringify({ ok: false, error: { code: 'STATE_CONFLICT', message: 'state changed elsewhere' } }), { status: 409 });
      }
      return envelope([detailState]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('state changed elsewhere');
    expect(w.text()).toContain('Status: proposed');
    expect(w.findAll('button').some(button => button.text() === 'Unlock')).toBe(false);
    expect(w.findAll('button').some(button => button.text() === 'Lock')).toBe(true);
  });
  it('a conflict refreshes Evidence without taking over the newer navigation', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    let state: TypeSummary = summary;
    let detailState: StoredType = stored;
    let shows = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([state]);
      if (path.startsWith('/trus/type')) { shows += 1; return envelope(detailState); }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([detailState]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await w.get('nav').findAll('button').find(button => button.text() === 'Evidence')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('https://example.test/consumer');
    state = { ...state, state: 'proposed', review_token: 'review-2' };
    detailState = { ...detailState, state: 'proposed', review_token: 'review-2', reports: [], sign_offs: [detailState.sign_offs[0]!] };
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code: 'STATE_CONFLICT', message: 'state changed elsewhere' } }), { status: 409 }));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Evidence report · Rust::Type · 0.10');
    expect(w.text()).not.toContain('https://example.test/consumer');
    expect(shows).toBeGreaterThanOrEqual(2);
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
  });
  it('a cancelled review does not regain focus', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => String(url).startsWith('/trus/types')
      ? envelope([summary]) : String(url).endsWith('/trus/group/review')
        ? envelope({ group: JSON.parse(String(init?.body)), omitted: [] }) : envelope(stored)) as typeof fetch);
    const w = mount(App, { attachTo: document.body });
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    const panel = w.get('[aria-label="Group confirmation"]').element;
    expect(document.activeElement).toBe(panel);
    await w.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(document.activeElement).not.toBe(panel);
    w.unmount();
  });
  it('a superseded review cannot focus a confirmation after navigation', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const review = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL) => String(url).endsWith('/trus/group/review')
      ? review.promise : String(url).startsWith('/trus/types') ? envelope([summary]) : envelope(stored)) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    await w.get('nav').findAll('button')[1]!.trigger('click');
    review.resolve(envelope({ group: { action: 'release', selection: [{ pin, review_token: summary.review_token }] }, omitted: [] }));
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.get('h1').text()).toBe('Types');
  });
});

describe('Wave 4 browser state races', () => {
  const navigate = (w: ReturnType<typeof mount>, label: string) => w.get('nav').findAll('button').find(button => button.text() === label)!.trigger('click');
  async function beginUnlock(w: ReturnType<typeof mount>) {
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
  }

  it.each([
    ['conflict', 'STATE_CONFLICT', 'lock refused'],
    ['current session 401', 'SESSION_REQUIRED', 'expired current session'],
  ] as const)('keeps a refused transition visible after navigating to Types (%s)', async (_kind, code, message) => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await beginUnlock(w);
    await navigate(w, 'Types');
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code, message } }), { status: code === 'STATE_CONFLICT' ? 409 : 401 }));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Types');
    expect(w.text()).toContain(message);
    if (code === 'SESSION_REQUIRED') expect(w.get('nav').text()).toContain('Sign in');
  });

  it.each([
    ['Type', 'old response first'], ['Type', 'authoritative response first'],
    ['Evidence', 'old response first'], ['Evidence', 'authoritative response first'],
  ] as const)('%s does not regain deleted reports from a late pre-transition GET (%s)', async (target, order) => {
      saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
      const transition = deferred<Response>(), old = deferred<Response>(), fresh = deferred<Response>();
      let state = summary;
      let detailState = stored;
      let oldNext = false, freshNext = false, shows = 0;
      const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
        const path = String(url);
        if (path.startsWith('/trus/types')) return envelope([state]);
        if (path.startsWith('/trus/type')) {
          shows += 1;
          if (oldNext) { oldNext = false; return old.promise; }
          if (freshNext) { freshNext = false; return fresh.promise; }
          return envelope(detailState);
        }
        if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
        if (path === '/trus/group') return transition.promise;
        return envelope([detailState]);
      }) as typeof fetch;
      vi.stubGlobal('fetch', fetcher);
      const w = mount(App);
      await flushPromises();
      await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
      await flushPromises();
      await navigate(w, 'Home');
      await beginUnlock(w);
      oldNext = true;
      if (target === 'Type') {
        await navigate(w, 'Types');
        await flushPromises();
        await w.findAll('tbody tr').find(row => row.text().includes('Rust::Type'))!.get('button').trigger('click');
      } else await navigate(w, 'Evidence');
      await flushPromises();
      expect(shows).toBe(3);
      freshNext = true;
      state = { ...summary, state: 'proposed', review_token: 'review-2' };
      detailState = { ...stored, state: 'proposed', review_token: 'review-2', reports: [], sign_offs: [stored.sign_offs[0]!] };
      transition.resolve(envelope([detailState]));
      await flushPromises();
      expect(shows).toBe(4);
      if (order === 'old response first') {
        old.resolve(envelope(stored));
        await flushPromises();
        fresh.resolve(envelope(detailState));
      } else {
        fresh.resolve(envelope(detailState));
        await flushPromises();
        old.resolve(envelope(stored));
      }
      await flushPromises();
      expect(w.text()).not.toContain('https://example.test/consumer');
      expect(w.get('h1').text()).toContain(target === 'Type' ? 'Rust::Type' : 'Evidence report');
  });

  it('does not clear a later Type error when an unrelated transition refreshes the catalogue', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const second = { ...summary, pin: { ...summary.pin, key: { name: 'Type::B', version: '2' }, digest: 'pin-b' } };
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, second]);
      if (path.startsWith('/trus/type') && new URL(path, 'http://test').searchParams.get('name') === 'Type::B') {
        return new Response(JSON.stringify({ ok: false, error: { code: 'NOT_FOUND', message: 'B detail unavailable' } }), { status: 404 });
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await beginUnlock(w);
    await navigate(w, 'Types');
    await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('button').trigger('click');
    await flushPromises();
    expect(w.text()).toContain('B detail unavailable');
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(w.text()).toContain('B detail unavailable');
  });

  it('reconciles a replaced selected digest after the first omission and cancel', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const replacement = { ...summary, pin: { ...summary.pin, digest: 'pin-replaced' } };
    let changed = false;
    const sent: unknown[] = [];
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(changed ? [replacement, otherVersion] : [summary, otherVersion]);
      if (path === '/trus/group/review') { const group = JSON.parse(String(init?.body)); sent.push(group); return envelope({ group, omitted: [] }); }
      if (path.startsWith('/trus/type')) {
        const version = new URL(path, 'http://test').searchParams.get('version');
        return envelope(version === '0.1' ? { ...stored, pin: otherVersion.pin } : { ...stored, pin: replacement.pin });
      }
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.get('[aria-label="Select Rust::Type 0.1"]').setValue(true);
    changed = true;
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('selected pin changed');
    await w.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect(w.text()).toContain('1 selected');
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect((sent[1] as { selection: { pin: { digest: string } }[] }).selection.map(item => item.pin.digest)).toEqual([otherVersion.pin.digest]);
  });

  it.each(['pending', 'failed'] as const)('opening Evidence for selected version 2 never shows version 1 while details are %s', async mode => {
    const version2 = { ...summary, pin: { ...summary.pin, key: { name: 'Rust::Type', version: '2' }, digest: 'pin-2' } };
    const stored2 = { ...stored, pin: version2.pin };
    const pending = deferred<Response>();
    let holdFirst = false;
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, version2]);
      if (path.startsWith('/trus/type')) {
        const v = new URL(path, 'http://test').searchParams.get('version');
        if (v === '2' && mode === 'failed') return new Response(JSON.stringify({ ok: false, error: { code: 'NOT_FOUND', message: 'version 2 unavailable' } }), { status: 404 });
        if (v === '2' && holdFirst) { holdFirst = false; return pending.promise; }
        return envelope(v === '2' ? stored2 : stored);
      }
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await navigate(w, 'Evidence');
    await flushPromises();
    await navigate(w, 'Types');
    await flushPromises();
    holdFirst = mode === 'pending';
    await w.findAll('tbody tr').find(row => row.text().includes('Rust::Type'))!.findAll('button').find(button => button.text() === '2')!.trigger('click');
    await flushPromises();
    await navigate(w, 'Evidence');
    await flushPromises();
    expect(w.get('h1').text()).toContain('Rust::Type · 2');
    expect(w.text()).not.toContain('Evidence report · Rust::Type · 0.10');
    expect(w.text()).not.toContain('Select a type version');
    if (mode === 'pending') pending.resolve(envelope(stored));
  });

  it('keeps a newer session when an older protected transition returns 401', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      if (path === '/trus/session') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await beginUnlock(w);
    await navigate(w, 'one@team');
    await w.get('input[autocomplete="username"]').setValue('two');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'expired old session' } }), { status: 401 }));
    await flushPromises();
    expect(w.get('nav').text()).toContain('two@team');
    expect(w.get('nav').text()).not.toContain('Sign in');
    expect(w.text()).toContain('unlock refused: session expired');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('clears the rejected session and pending approval after a protected transition 401', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'expired current session' } }), { status: 401 });
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await beginUnlock(w);
    await flushPromises();
    expect(w.get('nav').text()).toContain('Sign in');
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.text()).toContain('expired current session');
  });

  it.each(['same session', 'newer session'] as const)('handles a Review 401 after navigation for the %s', async target => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const review = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return review.promise;
      if (path === '/trus/session') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review unlock')!.trigger('click');
    await flushPromises();
    await navigate(w, 'Types');
    if (target === 'newer session') {
      await navigate(w, 'one@team');
      await w.get('input[autocomplete="username"]').setValue('two');
      await w.get('input[type="password"]').setValue('password');
      await w.get('form').trigger('submit');
      await flushPromises();
    }
    review.resolve(new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'expired Review session' } }), { status: 401 }));
    await flushPromises();
    expect(w.text()).not.toContain('expired Review session');
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.get('nav').text()).toContain(target === 'newer session' ? 'two@team' : 'Sign in');
  });

  it('shows stale Types rows and disables review after a successful transition refresh fails', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    let listCalls = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) {
        listCalls += 1;
        return listCalls === 4
          ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'post-transition list failed' } }), { status: 503 })
          : envelope([summary]);
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope(stored);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await navigate(w, 'Types');
    await flushPromises();
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(w.text()).toContain('release succeeded');
    expect(w.text()).toContain('stale and review is disabled');
    const unlock = w.findAll('button').find(button => button.text() === 'Unlock 0.10')!;
    expect((unlock.element as HTMLButtonElement).matches(':disabled')).toBe(true);
  });
});

describe('transition list ordering', () => {
  const navigate = (w: ReturnType<typeof mount>, label: string) => w.get('nav').findAll('button').find(button => button.text() === label)!.trigger('click');
  async function beginUnlock(w: ReturnType<typeof mount>) {
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
  }
  it('invalidates an old exact read before waiting for post-transition summaries', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), old = deferred<Response>(), summaries = deferred<Response>();
    let state: TypeSummary = summary;
    let detailState: StoredType = stored;
    let holdOld = false, holdSummaries = false, shows = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) {
        if (holdSummaries) { holdSummaries = false; return summaries.promise; }
        return envelope([state]);
      }
      if (path.startsWith('/trus/type')) {
        shows += 1;
        if (holdOld) { holdOld = false; return old.promise; }
        return envelope(detailState);
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([detailState]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await navigate(w, 'Home');
    await beginUnlock(w);
    holdOld = true;
    await navigate(w, 'Types');
    await flushPromises();
    await w.findAll('tbody tr').find(row => row.text().includes('Rust::Type'))!.get('button').trigger('click');
    await flushPromises();
    expect(shows).toBe(3);
    state = { ...summary, state: 'proposed', review_token: 'review-2' };
    detailState = { ...stored, state: 'proposed', review_token: 'review-2', reports: [], sign_offs: [stored.sign_offs[0]!] };
    holdSummaries = true;
    transition.resolve(envelope([detailState]));
    await flushPromises();
    old.resolve(envelope(stored));
    await flushPromises();
    expect(w.text()).not.toContain('https://example.test/consumer');
    summaries.resolve(envelope([state]));
    await flushPromises();
    expect(shows).toBe(4);
    expect(w.text()).not.toContain('https://example.test/consumer');
  });
});

describe('Wave 5 read ownership', () => {
  const navigate = (w: ReturnType<typeof mount>, label: string) => w.get('nav').findAll('button').find(button => button.text() === label)!.trigger('click');
  it.each(['Type', 'Evidence'] as const)('keeps an unrelated pending %s read publishable after a transition 401', async target => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), detail = deferred<Response>();
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    const bStored = { ...stored, pin: b.pin };
    let hold = false;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, b]);
      if (path.startsWith('/trus/type')) {
        if (hold && new URL(path, 'http://test').searchParams.get('name') === 'Type::B') return detail.promise;
        return envelope(new URL(path, 'http://test').searchParams.get('name') === 'Type::B' ? bStored : stored);
      }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('button').trigger('click');
    await flushPromises();
    await navigate(w, 'Home');
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    hold = true;
    if (target === 'Type') {
      await navigate(w, 'Types');
      await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('button').trigger('click');
    } else await navigate(w, 'Evidence');
    await flushPromises();
    transition.resolve(envelope(undefined, 401));
    await flushPromises();
    detail.resolve(envelope(bStored));
    await flushPromises();
    expect(w.get('h1').text()).toContain(target === 'Type' ? 'Type::B' : 'Evidence report · Type::B');
  });
  it.each(['opening first', 'reconciliation first'] as const)('keeps a post-unlock Evidence snapshot authoritative when the held list resolves %s', async order => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), opening = deferred<Response>(), reconcile = deferred<Response>();
    let state = summary, details = stored, holdOpening = false, holdReconcile = false;
    const fresh = { ...summary, state: 'proposed' as const, review_token: 'review-2' };
    const freshDetail = { ...stored, state: 'proposed' as const, review_token: 'review-2', reports: [], sign_offs: [stored.sign_offs[0]!] };
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return holdOpening ? opening.promise : holdReconcile ? reconcile.promise : envelope([state]);
      if (path.startsWith('/trus/type')) return envelope(details);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([details]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody button').find(button => button.text().includes('Rust::Type'))!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    holdOpening = true;
    await navigate(w, 'Evidence');
    await flushPromises();
    holdOpening = false;
    holdReconcile = true;
    state = fresh;
    details = freshDetail;
    transition.resolve(envelope([freshDetail]));
    await flushPromises();
    if (order === 'opening first') {
      opening.resolve(envelope([summary]));
      await flushPromises();
      reconcile.resolve(envelope([fresh]));
    } else {
      reconcile.resolve(envelope([fresh]));
      await flushPromises();
      opening.resolve(envelope([summary]));
    }
    await flushPromises();
    expect(w.get('h1').text()).toBe('Evidence report · Rust::Type · 0.10');
    expect(w.text()).not.toContain('https://example.test/consumer');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });
  it('clears an operation prompt on navigation and scopes a failed detail alert to its view', async () => {
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([b]);
      if (path.startsWith('/trus/type')) return new Response(JSON.stringify({ ok: false, error: { code: 'NOT_FOUND', message: 'B unavailable' } }), { status: 404 });
      return envelope([stored]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('button').trigger('click');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('B unavailable');
    await navigate(w, 'Home');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });
  it('clears a sign-in review prompt when navigating to Types', async () => {
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.get('[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review unlock')!.trigger('click');
    expect(w.get('[role="alert"]').text()).toBe('Sign in to review this group');
    await navigate(w, 'Types');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });
});
