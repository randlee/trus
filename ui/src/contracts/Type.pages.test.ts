import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import App from '../App.vue';
import TypePage from './Type.vue';
import { clearSession, saveSession } from './state';
import type { TypeTab } from './routes';
import type { DiscussionEntry, StoredType, TypeSummary } from './wire';

const pin = { key: { name: 'Example', version: '2' }, digest: 'current-pin' };
const previousPin = { key: { ...pin.key, version: '1' }, digest: 'previous-pin' };
const caseKey = { repo: 'org/consumer', language: 'rust', suite: 'contracts', case_id: 'exact-case' };
const commit = 'a'.repeat(40), digest = 'b'.repeat(64);
const item: StoredType = {
  pin, state: 'locked', evidence_digest: 'bound-evidence', review_token: 'exact-review', lock_id: 'exact-lock',
  definition: {
    kind: 'record', schema: JSON.stringify({ type: 'object', properties: {
      count: { type: 'integer', maximum: 3, description: 'Count limit' }, 'new.field': { type: 'boolean' },
    } }), model: 'class Exact:\n    count: int\n', renderings: { rust: 'struct Exact { count: u8 }\n' },
    references: [{ name: 'Reference', version: '1' }], required_cases: [caseKey],
    samples: [{ id: 'example', input: '{"count":3}', expected: '{"count":3}', source: 'checked.json', valid: true }],
  },
  schema_match: { outcome: 'pass', model_hash: 'model-hash', schema_hash: 'schema-hash', command: 'check schema' },
  sign_offs: [
    { stage: 'first', outcome: 'pass', at: 10, reviewer: 'author@team', notes: 'first notes' },
    { stage: 'qa', outcome: 'pass', at: 20, reviewer: 'reviewer@team', notes: 'QA notes', evidence_digest: 'bound-evidence' },
  ],
  reports: [{ case: caseKey, commit, outcome: 'pass', command: 'cargo test -- exact-case',
    repo_url: 'https://example.test/org/consumer', artifacts: [{ path: 'target/result.json', digest }] }],
  history: [{ action: 'lock', at: 15, actor: 'locker@team' }], used_by: [],
};
const previous: StoredType = { ...item, pin: previousPin, definition: { ...item.definition, schema: JSON.stringify({
  type: 'object', properties: { count: { type: 'integer', maximum: 2, description: 'Count limit' }, 'old/field': { type: 'string' } },
}) } };
const summary: TypeSummary = {
  pin, kind: 'record', state: 'locked', previous: previousPin, release_blocker: null, review_token: 'exact-review',
  before: previous.definition.model, after: item.definition.model, change: 'changed', passing_languages: ['rust'],
};

const page = (tab: TypeTab, prior: StoredType | null = previous) => mount(TypePage, {
  props: { tab, item, summary, previous: prior, open: vi.fn() },
});

describe('exact type pages', () => {
  afterEach(() => { vi.unstubAllGlobals(); clearSession(); window.history.replaceState(null, '', '/'); });
  it.each(['navigation', 'session'] as const)('ignores a late exact-pin rejection response after %s changes', async change => {
    let finish!: (response: Response) => void, request: unknown, typeReads = 0, writes = 0;
    const pending = new Promise<Response>(resolve => { finish = resolve; });
    const envelope = (data: unknown) => new Response(JSON.stringify({ ok: true, data }), { status: 200 });
    const proposed = { ...item, state: 'proposed' as const }, proposedSummary = { ...summary, state: 'proposed' as const };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      if (String(url) === '/trus/types/reject') { writes += 1; request = JSON.parse(String(init?.body)); return pending; }
      if (String(url) === '/trus/session' && init?.method === 'DELETE') return envelope({ signed_out: true });
      if (String(url).startsWith('/trus/type?')) typeReads += 1;
      return String(url) === '/trus/types' ? envelope([proposedSummary]) : envelope(proposed);
    }) as typeof fetch);
    saveSession({ name: 'Approver', expires_at: Date.now() / 1000 + 3600 });
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    const initialReads = typeReads;
    const form = app.findAll('form')[1]!;
    await form.get('textarea').setValue('Wrong output; reject this pin.');
    await form.trigger('submit');
    await form.trigger('submit');
    expect(writes).toBe(1);
    expect(request).toEqual({ target: { pin, review_token: 'exact-review' }, action: 'reject', reason: 'Wrong output; reject this pin.' });
    if (change === 'navigation') await app.get('.app-nav').findAll('button')[1]!.trigger('click');
    else await app.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    finish(envelope(item));
    await flushPromises();
    expect(app.text()).not.toContain('Type rejected.');
    expect(typeReads).toBe(initialReads);
    if (change === 'session') expect(app.text()).toContain('Sign in');
    app.unmount();
  });
  it('renders projected field facts and exact added, changed, and removed fields', async () => {
    const view = page('overview');
    const body = view.get('#fields tbody').text();
    expect(body).toContain('count');
    expect(body).toContain('Maximum 3');
    expect(body).toContain('Count limit');
    expect(body).not.toContain('Root');
    expect(view.get('#fields tr.changed').text()).toContain('count');
    expect(view.get('#fields tr.added').text()).toContain('new.field');
    expect(view.get('#samples').text()).toContain('checked.json');
    await view.get('#references button').trigger('click');
    expect(view.props('open')).toHaveBeenCalledWith('Reference', '1');
    await view.findAll('nav button')[1]!.trigger('click');
    expect(view.emitted('tab')).toEqual([['changes']]);
    await view.setProps({ tab: 'changes' });
    const changes = view.get('[aria-label="Field changes"]').text();
    for (const fact of ['changed · count', 'Maximum 2', 'Maximum 3', 'removed · old/field', 'added · new.field']) {
      expect(changes).toContain(fact);
    }
    expect(view.get('[aria-label="Field changes"] tr.changed').text()).toContain('Before · integer · optional · Maximum 2');
    expect(view.get('[aria-label="Field changes"] tr.changed').text()).toContain('After · integer · optional · Maximum 3');
    expect(view.get('#changes').text()).toContain('JSON Schema diff');
  });

  it('distinguishes unavailable prior, absent released predecessor and incomplete comparison', async () => {
    const view = page('changes', null);
    expect(view.get('#changes [role="status"]').text()).toContain('Previous version unavailable');
    expect(view.find('#changes pre').exists()).toBe(false);
    await view.setProps({ previous: { ...previous, pin: { ...previousPin, digest: 'mismatched' } } });
    expect(view.get('#changes [role="status"]').text()).toContain('Previous version unavailable');
    await view.setProps({ summary: { ...summary, previous: null, before: 'summary is not source' }, previous });
    expect(view.get('#changes').text()).toContain('No released predecessor.');
    expect(view.get('#changes pre').text()).toContain('+ class Exact:');
    expect(view.get('#changes pre').text()).not.toContain('summary is not source');
    await view.setProps({ summary, previous: { ...previous, definition: { ...previous.definition, schema: '{"not":{}}' } } });
    expect(view.get('#changes [role="status"]').text()).toBe('Field comparison incomplete.');
    expect(view.find('[aria-label="Field changes"]').exists()).toBe(false);
    expect(view.find('#changes pre').exists()).toBe(true);
  });

  it('shows exact code, evidence artifacts, sign-offs and history on their tabs', async () => {
    const view = page('code');
    expect(view.get('#code pre').element.textContent).toBe(item.definition.model);
    await view.get('#code select').setValue('rust');
    expect(view.emitted('language')).toEqual([['rust']]);
    await view.setProps({ language: 'rust' });
    expect(view.get('#code pre').element.textContent).toBe(item.definition.renderings.rust);
    await view.setProps({ tab: 'evidence' });
    const evidence = view.get('#evidence');
    expect(evidence.get('article h2').text()).toBe('org/consumer / rust / contracts / exact-case');
    expect(evidence.get('article a').attributes('href')).toBe('https://example.test/org/consumer');
    expect(evidence.get('article li').text()).toBe(`target/result.json · ${digest}`);
    expect(evidence.get('td code[title]').text()).toBe(commit.slice(0, 12));
    expect(view.findAll('code').filter(code => code.text() === pin.digest)).toHaveLength(1);
    for (const fact of [commit, 'cargo test -- exact-case', 'author@team', 'first notes', 'reviewer@team', 'QA notes', 'bound-evidence']) {
      expect(evidence.text()).toContain(fact);
    }
    await view.setProps({ tab: 'history' });
    expect(view.get('#history-current-pin li').text()).toContain('lock · locker@team');
  });

  it('orders discussion by sequence, separates attribution and supports exact-pin rejection and withdrawal', async () => {
    const discussion: DiscussionEntry[] = [
      { sequence: 1, pin: previousPin, kind: 'rejected', author: { name: 'Same Name', attribution: 'session' }, text: 'Older rejection; superseded.', at: 10 },
      { sequence: 2, pin: previousPin, kind: 'comment', author: { name: 'Same Name', attribution: 'submitted' }, text: 'Agent follow-up.', at: 20 },
      { sequence: 3, pin, kind: 'comment', author: { name: 'Same Name', attribution: 'session' }, text: 'Current note.', at: 30 },
    ];
    const session = { name: 'Approver', expires_at: Date.now() / 1000 + 3600 };
    const view = page('history');
    await view.setProps({ item: { ...item, state: 'proposed', discussion }, summary: { ...summary, state: 'proposed' }, session });
    const entries = view.get('[aria-label="Discussion"]').findAll('li'), text = view.get('[aria-label="Discussion"]').text();
    expect(text.indexOf('Older rejection; superseded.')).toBeLessThan(text.indexOf('Current note.'));
    expect(entries[0]!.text()).toContain('Earlier pin: Example · 1 (previous-pin)');
    expect(entries[1]!.text()).toContain('Submitted identity: Same Name');
    expect(entries[2]!.text()).toContain('Signed in: Same Name');
    await view.findAll('form')[0]!.get('textarea').setValue('Please compare this input; it changed.');
    await view.findAll('form')[0]!.trigger('submit');
    expect(view.emitted('comment')).toEqual([['Please compare this input; it changed.']]);
    expect(view.findAll('button').some(button => button.text() === 'Reject proposal')).toBe(true);
    await view.findAll('form')[1]!.get('textarea').setValue('Wrong output; reject this pin.');
    await view.findAll('form')[1]!.trigger('submit');
    expect(view.emitted('decision')).toEqual([['reject', 'Wrong output; reject this pin.']]);
    const rejection: DiscussionEntry = { sequence: 4, pin, kind: 'rejected', author: { name: 'Approver', attribution: 'session' }, text: 'Wrong output; reject this pin.', at: 40 };
    await view.setProps({ item: { ...item, state: 'draft', discussion: [...discussion, rejection] }, summary: { ...summary, state: 'draft', current_rejection: rejection } });
    expect(view.get('[aria-label="Discussion"]').text()).toContain('Active rejection: Wrong output; reject this pin.');
    await view.findAll('form')[1]!.get('textarea').setValue('Resolved; ready for review.');
    await view.findAll('form')[1]!.trigger('submit');
    expect(view.emitted('decision')?.at(-1)).toEqual(['withdraw', 'Resolved; ready for review.']);
    const withdrawal: DiscussionEntry = { sequence: 5, pin, kind: 'withdrawal', author: { name: 'Approver', attribution: 'session' }, text: 'Resolved; ready for review.', at: 50 };
    await view.setProps({ item: { ...item, state: 'draft', discussion: [...discussion, rejection, withdrawal] }, summary: { ...summary, state: 'draft', current_rejection: null } });
    expect(view.get('[aria-label="Discussion"]').text()).toContain('Wrong output; reject this pin.');
    expect(view.findAll('button').some(button => button.text() === 'Withdraw rejection')).toBe(false);
    for (const state of ['locked', 'released'] as const) {
      await view.setProps({ item: { ...item, state }, summary: { ...summary, state, current_rejection: null } });
      expect(view.findAll('button').some(button => ['Reject proposal', 'Withdraw rejection'].includes(button.text()))).toBe(false);
    }
  });

  it('keeps evidence reports distinct when slash-delimited case labels would collide', async () => {
    const first = { repo: 'a/b', language: 'c', suite: 'd', case_id: 'e' };
    const second = { repo: 'a', language: 'b/c', suite: 'd', case_id: 'e' };
    const evidence = page('evidence', null);
    await evidence.setProps({ item: { ...item, definition: { ...item.definition, required_cases: [first, second] }, reports: [
      { case: first, commit: 'commit-first', outcome: 'pass', command: 'first command', repo_url: 'https://first.test', artifacts: [{ path: 'first.json', digest: 'first-digest' }] },
      { case: second, commit: 'commit-second', outcome: 'fail', command: 'second command', repo_url: 'https://second.test', artifacts: [{ path: 'second.json', digest: 'second-digest' }] },
    ] } });
    const cases = evidence.findAll('#evidence article').filter(article => article.find('h2').exists());
    expect(cases).toHaveLength(2);
    expect(cases[0]!.get('h2').text()).toBe('a/b / c / d / e');
    expect(cases[0]!.text()).toContain('first command');
    expect(cases[0]!.text()).toContain('first.json');
    expect(cases[1]!.get('h2').text()).toBe('a / b/c / d / e');
    expect(cases[1]!.text()).toContain('second command');
    expect(cases[1]!.text()).toContain('second.json');
  });
  it('pairs the reported source URL with its own commit, not the case repository', async () => {
    const missing = { repo: 'consumer/missing', language: 'python', suite: 'checks', case_id: 'missing' };
    const source = 'https://example.invalid/org/submitted-source.git';
    const view = page('evidence');
    await view.setProps({ item: { ...item, definition: { ...item.definition, required_cases: [caseKey, missing] }, reports: [
      { ...item.reports[0]!, repo_url: source, artifacts: [{ path: 'report/distinct.json', digest }] },
    ] } });
    const rows = view.get('#evidence table').findAll('tbody tr');
    const cells = rows[0]!.findAll('td');
    expect(cells[1]!.get('h2').text()).toBe('org/consumer / rust / contracts / exact-case');
    expect(cells[3]!.get('a').attributes('href')).toBe(source);
    expect(cells[3]!.get('a').text()).toBe(source);
    expect(cells[3]!.text()).toContain(commit.slice(0, 12));
    const details = cells[1]!.get('details');
    expect((details.element as HTMLDetailsElement).open).toBe(false);
    await details.get('summary').trigger('click');
    expect((details.element as HTMLDetailsElement).open).toBe(true);
    expect(details.text()).toContain(commit);
    expect(details.text()).toContain(`report/distinct.json · ${digest}`);
    const missingSource = rows[1]!.findAll('td')[3]!;
    expect(missingSource.text()).toBe('—');
    expect(missingSource.find('a').exists()).toBe(false);
    expect(missingSource.find('code').exists()).toBe(false);
  });

  it('copies the selected exact source and reports clipboard success or failure', async () => {
    const writeText = vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('denied'));
    vi.stubGlobal('navigator', { clipboard: { writeText } });
    const view = page('code');
    await view.setProps({ language: 'rust' });
    await view.get('#code button').trigger('click');
    await flushPromises();
    expect(writeText).toHaveBeenCalledWith(item.definition.renderings.rust);
    expect(view.get('#code [role="status"]').text()).toBe('Copied source.');
    await view.get('#code button').trigger('click');
    await flushPromises();
    expect(view.get('#code [role="status"]').text()).toBe('Could not copy source.');
  });

  it('uses exact version options, truthful progress and missing case details', async () => {
    const view = page('overview');
    await view.setProps({ versions: ['1', '2'], item: { ...item, reports: [] } });
    await view.get('select[aria-label="Type version"]').setValue('1');
    expect(view.props('open')).toHaveBeenCalledWith('Example', '1');
    expect(view.text()).toContain('Required cases: 0 / 1 passing');
    expect(view.get('details summary').text()).toBe('Technical IDs');
    expect(view.text()).toContain('current-pin');
    await view.setProps({ tab: 'evidence' });
    expect(view.get('#evidence').text()).toContain('Missing');
    expect(view.get('#evidence').text()).toContain('exact-case');
  });

  it('reports release assessment only for locked types and keeps the dependency reason', async () => {
    const view = page('overview');
    for (const state of ['draft', 'proposed', 'released'] as const) {
      await view.setProps({ item: { ...item, state }, summary: { ...summary, state } });
      expect(view.text()).not.toContain('Release status:');
      expect(view.text()).not.toContain('No blocker');
    }
    await view.setProps({ item, summary: { ...summary, release_blocker: {
      code: 'DEPENDENCY_UNRELEASED', key: { name: 'Reference', version: '1' }, reason: 'Reference 1 is not released',
    } } });
    expect(view.get('.type-notice').text()).toBe('Release status: Reference 1 is not released');
    expect(view.findAll('button').find(button => button.text() === 'Review release')?.attributes('disabled')).toBeDefined();
  });

  it('counts required cases only and shows supplemental reports on Evidence', async () => {
    const supplemental = { ...item.reports[0]!, case: { ...caseKey, case_id: 'supplemental' } };
    const view = page('overview');
    await view.setProps({ item: { ...item, reports: [supplemental] } });
    expect(view.get('[title="Required cases passing"]').text()).toBe('0/1');
    expect(view.text()).toContain('Required cases: 0 / 1 passing');
    await view.setProps({ tab: 'evidence' });
    expect(view.findAll('#evidence tbody tr')).toHaveLength(2);
    expect(view.get('#evidence').text()).toContain('supplemental');
    expect(view.get('[title="Required cases passing"]').text()).toBe('0/1');
  });

  it('labels a proposed type as ready to lock', async () => {
    const view = page('overview');
    await view.setProps({ item: { ...item, state: 'proposed' }, summary: { ...summary, state: 'proposed' } });
    expect(view.get('.type-heading [role="status"]').text()).toBe('Ready to lock');
  });

  it('does not call a changed definition identical when no fields changed', async () => {
    const view = page('changes', { ...previous, definition: { ...previous.definition, schema: item.definition.schema } });
    expect(view.get('#changes').text()).toContain('Changes since 1');
    expect(view.get('#changes').text()).toContain('No projected fields changed.');
    await view.setProps({ summary: { ...summary, change: 'unchanged' } });
    expect(view.get('#changes').text()).toContain('Definitions are identical.');
  });

  it('retains actual root constraints without an empty structural root row', async () => {
    const view = page('overview');
    await view.setProps({ item: { ...item, definition: { ...item.definition, schema: '{"type":"object","additionalProperties":false}' } } });
    expect(view.get('#fields').text()).toContain('Schema constraints');
    expect(view.get('#fields').text()).toContain('Additional properties false');
  });

});
