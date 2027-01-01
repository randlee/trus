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
const proposed = { ...item, state: 'proposed' as const };
const proposedSummary = { ...summary, state: 'proposed' as const };
const session = { name: 'Approver', expires_at: Date.now() / 1000 + 3600 };
const response = (data: unknown, status = 200) => new Response(JSON.stringify({ ok: true, data }), { status });
const failure = (code: string, message: string, status: number) => new Response(JSON.stringify({ ok: false, error: { code, message } }), { status });

const page = (tab: TypeTab, prior: StoredType | null = previous, discussionWrite?: { comment: (text: string) => Promise<boolean>; decision: (action: 'reject' | 'withdraw', reason: string) => Promise<boolean> }) => mount(TypePage, {
  props: { tab, item, summary, previous: prior, open: vi.fn(), discussionWrite },
});

describe('exact type pages', () => {
  afterEach(() => { vi.unstubAllGlobals(); clearSession(); window.history.replaceState(null, '', '/'); });
  it.each(['navigation', 'session'] as const)('handles a late exact-pin rejection response after %s changes', async change => {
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
    const discussion = app.get('[aria-label="Discussion"]');
    await discussion.get('textarea').setValue('Wrong output; reject this pin.');
    const reject = discussion.findAll('button').find(button => button.text() === 'Reject proposal')!;
    await reject.trigger('click');
    await reject.trigger('click');
    expect(writes).toBe(1);
    expect(request).toEqual({ target: { pin, review_token: 'exact-review' }, action: 'reject', reason: 'Wrong output; reject this pin.' });
    if (change === 'navigation') await app.get('.app-nav').findAll('button')[1]!.trigger('click');
    else await app.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    finish(envelope(item));
    await flushPromises();
    if (change === 'navigation') expect(app.text()).toContain('Type rejected. Example · 2');
    else expect(app.text()).not.toContain('Type rejected.');
    expect(typeReads).toBe(initialReads);
    if (change === 'session') expect(app.text()).toContain('Sign in');
    app.unmount();
  });
  it('posts an authenticated exact-pin comment and preserves edits made while refreshing', async () => {
    let finish!: (value: Response) => void, commentWrites = 0;
    const pending = new Promise<Response>(resolve => { finish = resolve; });
    const requests: { url: string; init?: RequestInit }[] = [];
    let typeReads = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path === '/trus/types/comment') return ++commentWrites === 1 ? pending : response(pin.key);
      if (path === '/trus/types') return response([proposedSummary]);
      if (path.startsWith('/trus/type?')) {
        typeReads += 1;
        return response(path.includes('version=1') ? previous : proposed);
      }
      throw new Error(`Unexpected request ${path}`);
    }) as typeof fetch);
    saveSession(session);
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    const discussion = app.get('[aria-label="Discussion"]');
    const comment = discussion.get('textarea');
    await comment.setValue('Exact comment text.');
    const commentButton = discussion.findAll('button').find(button => button.text() === 'Comment')!;
    const submitting = commentButton.trigger('click');
    await flushPromises();
    const request = requests.find(entry => entry.url === '/trus/types/comment');
    expect(request?.init?.credentials).toBe('same-origin');
    expect(JSON.parse(String(request?.init?.body))).toEqual({ pin, text: 'Exact comment text.' });
    expect(JSON.parse(String(request?.init?.body))).not.toHaveProperty('submitted');
    await comment.setValue('Edited while the write was pending.');
    const readsBeforeSuccess = typeReads;
    finish(response(pin.key));
    await submitting;
    await flushPromises();
    expect(typeReads).toBeGreaterThan(readsBeforeSuccess);
    expect(discussion.get('textarea').element).toHaveProperty('value', 'Edited while the write was pending.');
    expect(app.text()).toContain('Comment added. Example · 2');

    await comment.setValue('Clear this submitted text.');
    const clearUnchanged = commentButton.trigger('click');
    await clearUnchanged;
    await flushPromises();
    expect(discussion.get('textarea').element).toHaveProperty('value', '');
    app.unmount();
  });
  it('retains the shared draft on refusal and reports a late unknown result without stale reads', async () => {
    let finishLate!: (value: Response) => void, writes = 0, typeReads = 0;
    const late = new Promise<Response>(resolve => { finishLate = resolve; });
    const requests: { url: string; init?: RequestInit }[] = [];
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path === '/trus/types/comment') return ++writes === 1
        ? failure('STATE_CONFLICT', 'The exact pin changed.', 409) : late;
      if (path === '/trus/types') return response([proposedSummary]);
      if (path.startsWith('/trus/type?')) {
        typeReads += 1;
        return response(path.includes('version=1') ? previous : proposed);
      }
      if (path === '/trus/session' && init?.method === 'DELETE') return response({ signed_out: true });
      throw new Error(`Unexpected request ${path}`);
    }) as typeof fetch);
    saveSession(session);
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    const discussion = app.get('[aria-label="Discussion"]');
    const field = discussion.get('textarea');
    await field.setValue('Retain this comment after refusal.');
    const commentButton = discussion.findAll('button').find(button => button.text() === 'Comment')!;
    await commentButton.trigger('click');
    await flushPromises();
    expect(field.element).toHaveProperty('value', 'Retain this comment after refusal.');
    expect(app.text()).toContain('Comment for Example · 2 refused: The exact pin changed.');
    expect(app.text()).not.toContain('Comment added.');

    const pendingSubmit = commentButton.trigger('click');
    await flushPromises();
    const target = requests.filter(entry => entry.url === '/trus/types/comment')[1];
    expect(JSON.parse(String(target?.init?.body))).toEqual({ pin, text: 'Retain this comment after refusal.' });
    const readsBeforeNavigation = typeReads;
    await app.get('.app-nav').findAll('button')[1]!.trigger('click');
    finishLate(failure('UNAVAILABLE', 'Trus returned HTTP 503.', 503));
    await pendingSubmit;
    await flushPromises();
    expect(typeReads).toBe(readsBeforeNavigation);
    expect(app.text()).toContain('Comment for Example · 2 outcome unknown: Trus returned HTTP 503.');
    expect(app.text()).not.toContain('Comment added.');
    app.unmount();
  });
  it.each([
    ['refused', failure('STATE_CONFLICT', 'The exact pin changed.', 409), 'Rejection for Example · 2 refused: The exact pin changed.'],
    ['unknown', failure('UNAVAILABLE', 'Trus returned HTTP 503.', 503), 'Rejection for Example · 2 outcome unknown: Trus returned HTTP 503.'],
  ] as const)('reports a truthful %s human decision outcome', async (_kind, result, expected) => {
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path === '/trus/types/reject') return result;
      if (path === '/trus/types') return response([proposedSummary]);
      if (path.startsWith('/trus/type?')) return response(path.includes('version=1') ? previous : proposed);
      throw new Error(`Unexpected request ${path}`);
    }) as typeof fetch);
    saveSession(session);
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    const discussion = app.get('[aria-label="Discussion"]');
    const reason = 'Reject this exact proposal.';
    await discussion.get('textarea').setValue(reason);
    await discussion.findAll('button').find(button => button.text() === 'Reject proposal')!.trigger('click');
    await flushPromises();
    expect(app.get('[role="status"]').text()).toBe(expected);
    expect(app.text()).not.toContain('Type rejected.');
    expect(app.text()).not.toContain('Rejection withdrawn.');
    expect(discussion.get('textarea').element).toHaveProperty('value', reason);
    app.unmount();
  });
  it('discards unsent discussion drafts when a post-write refresh changes the exact pin', async () => {
    const changedPin = { ...pin, digest: 'new-exact-pin' };
    const changedItem = { ...proposed, pin: changedPin };
    const changedSummary = { ...proposedSummary, pin: changedPin };
    let catalogueReads = 0;
    const requests: { url: string; init?: RequestInit }[] = [];
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      requests.push({ url: path, init });
      if (path === '/trus/types/comment') return response(pin.key);
      if (path === '/trus/types') return response(++catalogueReads === 1 ? [proposedSummary] : [changedSummary]);
      if (path.startsWith('/trus/type?')) {
        if (path.includes('version=1')) return response(previous);
        return response(catalogueReads === 1 ? proposed : changedItem);
      }
      throw new Error(`Unexpected request ${path}`);
    }) as typeof fetch);
    saveSession(session);
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    let discussion = app.get('[aria-label="Discussion"]');
    await discussion.get('textarea').setValue('Submitted against old pin.');
    await discussion.findAll('button').find(button => button.text() === 'Comment')!.trigger('click');
    await flushPromises();
    discussion = app.get('[aria-label="Discussion"]');
    expect(discussion.get('textarea').element).toHaveProperty('value', '');
    await discussion.get('textarea').setValue('New pin comment.');
    await discussion.findAll('button').find(button => button.text() === 'Comment')!.trigger('click');
    await flushPromises();
    const commentWrites = requests.filter(entry => entry.url === '/trus/types/comment');
    expect(JSON.parse(String(commentWrites[1]?.init?.body))).toEqual({ pin: changedPin, text: 'New pin comment.' });
    app.unmount();
  });
  it('does not let a late expired write clear a replacement session', async () => {
    let finish!: (value: Response) => void;
    const pending = new Promise<Response>(resolve => { finish = resolve; });
    const replacement = { name: 'New approver', expires_at: Date.now() / 1000 + 3600 };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path === '/trus/types/comment') return pending;
      if (path === '/trus/types') return response([proposedSummary]);
      if (path.startsWith('/trus/type?')) return response(path.includes('version=1') ? previous : proposed);
      if (path === '/trus/session' && init?.method === 'DELETE') return response({ signed_out: true });
      if (path === '/trus/session' && init?.method === 'POST') return response(replacement);
      throw new Error(`Unexpected request ${path}`);
    }) as typeof fetch);
    saveSession(session);
    window.history.replaceState(null, '', '#/type/Example/2/history');
    const app = mount(App);
    await flushPromises();
    const discussion = app.get('[aria-label="Discussion"]');
    const comment = discussion.get('textarea');
    await comment.setValue('This write belongs to the old session.');
    const pendingWrite = discussion.findAll('button').find(button => button.text() === 'Comment')!.trigger('click');
    await flushPromises();
    await app.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    const signIn = app.get('form');
    await signIn.get('input[autocomplete="username"]').setValue(replacement.name);
    await signIn.get('input[type="password"]').setValue('replacement-password');
    await signIn.trigger('submit');
    await flushPromises();
    finish(failure('SESSION_REQUIRED', 'Sign in required.', 401));
    await pendingWrite;
    await flushPromises();
    expect(app.text()).toContain('Signed in as');
    expect(app.text()).toContain('New approver');
    expect(app.text()).not.toContain('outcome unknown');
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
      { sequence: 3, pin, kind: 'comment', author: { name: 'Same Name', attribution: 'session' }, text: 'Current note.\nSecond current line.', at: 30 },
    ];
    const session = { name: 'Approver', expires_at: Date.now() / 1000 + 3600 };
    const comment = vi.fn().mockResolvedValue(false), decision = vi.fn().mockResolvedValue(false);
    const view = page('history', previous, { comment, decision });
    await view.setProps({ item: { ...item, state: 'proposed', discussion }, summary: { ...summary, state: 'proposed' }, session });
    const entries = view.get('[aria-label="Discussion"]').findAll('li'), text = view.get('[aria-label="Discussion"]').text();
    expect(text.indexOf('Older rejection; superseded.')).toBeLessThan(text.indexOf('Current note.'));
    expect(entries[0]!.text()).toContain('Earlier pin: Example · 1 (previous-pin)');
    expect(entries[1]!.text()).toContain('Submitted identity: Same Name');
    expect(entries[2]!.text()).toContain('Signed in: Same Name');
    const multiline = 'Please compare this input;\nits line break is preserved.';
    await view.get('[aria-label="Discussion"] textarea').setValue(multiline);
    await view.findAll('button').find(button => button.text() === 'Comment')!.trigger('click');
    expect(comment).toHaveBeenCalledWith(multiline);
    expect(entries[2]!.get('p.discussion-note').element.textContent).toBe('Comment · Current note.\nSecond current line.');
    expect(entries[2]!.get('p.discussion-note').classes()).toContain('discussion-note');
    expect(view.findAll('textarea')).toHaveLength(1);
    expect(view.findAll('button').some(button => button.text() === 'Comment')).toBe(true);
    expect(view.findAll('button').some(button => button.text() === 'Reject proposal')).toBe(true);
    const rejectionText = 'Wrong output;\nreject this pin.';
    await view.get('[aria-label="Discussion"] textarea').setValue(rejectionText);
    await view.findAll('button').find(button => button.text() === 'Reject proposal')!.trigger('click');
    expect(decision).toHaveBeenCalledWith('reject', rejectionText);
    const rejection: DiscussionEntry = { sequence: 4, pin, kind: 'rejected', author: { name: 'Approver', attribution: 'session' }, text: rejectionText, at: 40 };
    await view.setProps({ item: { ...item, state: 'draft', discussion: [...discussion, rejection] }, summary: { ...summary, state: 'draft', current_rejection: rejection } });
    expect(view.get('[aria-label="Discussion"] .type-notice').element.textContent).toContain(rejectionText);
    expect(view.get('[aria-label="Discussion"] .type-notice').classes()).toContain('discussion-note');
    await view.get('[aria-label="Discussion"] textarea').setValue('Resolved; ready for review.');
    await view.findAll('button').find(button => button.text() === 'Withdraw rejection')!.trigger('click');
    expect(decision).toHaveBeenLastCalledWith('withdraw', 'Resolved; ready for review.');
    const withdrawal: DiscussionEntry = { sequence: 5, pin, kind: 'withdrawal', author: { name: 'Approver', attribution: 'session' }, text: 'Resolved; ready for review.', at: 50 };
    await view.setProps({ item: { ...item, state: 'draft', discussion: [...discussion, rejection, withdrawal] }, summary: { ...summary, state: 'draft', current_rejection: null } });
    expect(view.get('[aria-label="Discussion"]').text()).toContain(rejectionText);
    expect(view.findAll('button').some(button => button.text() === 'Withdraw rejection')).toBe(false);
    for (const state of ['locked', 'released'] as const) {
      await view.setProps({ item: { ...item, state }, summary: { ...summary, state, current_rejection: null } });
      expect(view.findAll('button').some(button => ['Reject proposal', 'Withdraw rejection'].includes(button.text()))).toBe(false);
    }
  });

  it('shows only protected, eligible actions and keeps a multiline labelled editor', async () => {
    const comment = vi.fn().mockResolvedValue(false), decision = vi.fn().mockResolvedValue(false);
    const view = page('history', null, { comment, decision });
    expect(view.find('[aria-label="Discussion"] textarea').exists()).toBe(false);
    await view.setProps({ item: proposed, summary: proposedSummary, session });
    const field = view.get('[aria-label="Discussion"] textarea');
    expect(field.attributes('rows')).toBe('10');
    expect(view.get('label[for="discussion-draft"]').text()).toContain('rejection reason');
    let buttons = view.get('[aria-label="Discussion"]').findAll('button');
    expect(buttons.map(button => button.text())).toEqual(['Comment', 'Reject proposal']);
    expect(buttons.every(button => button.attributes('type') === 'button')).toBe(true);
    expect(buttons.every(button => button.attributes('disabled') !== undefined)).toBe(true);
    await field.setValue('line one\nline two');
    expect(field.element).toHaveProperty('value', 'line one\nline two');
    buttons = view.get('[aria-label="Discussion"]').findAll('button');
    await buttons[0]!.trigger('click');
    expect(comment).toHaveBeenCalledWith('line one\nline two');
    expect(decision).not.toHaveBeenCalled();
    const staleReject = buttons[1]!;
    await view.setProps({ item: { ...item, state: 'locked' }, summary: { ...summary, state: 'locked' } });
    expect(view.get('[aria-label="Discussion"]').findAll('button').map(button => button.text())).toEqual(['Comment']);
    await staleReject.trigger('click');
    expect(decision).not.toHaveBeenCalled();
    view.unmount();
  });

  it('discards an unsent shared draft when the exact pin changes', async () => {
    const changedPin = { ...pin, digest: 'replacement-pin' };
    const view = page('history', null, { comment: vi.fn().mockResolvedValue(false), decision: vi.fn().mockResolvedValue(false) });
    await view.setProps({ item: proposed, summary: proposedSummary, session });
    await view.get('[aria-label="Discussion"] textarea').setValue('Unsent old-pin comment.');
    await view.setProps({ item: { ...proposed, pin: changedPin }, summary: { ...proposedSummary, pin: changedPin } });
    expect(view.get('[aria-label="Discussion"] textarea').element).toHaveProperty('value', '');
    view.unmount();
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
