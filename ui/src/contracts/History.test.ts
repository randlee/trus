import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import App from '../App.vue';
import History from './History.vue';
import type { ActivityEvent, ActivityPage, LoadHistory } from './historyWire';
import type { StoredType, TypeSummary } from './wire';
import { createClient } from './client';
import fixture from '../../test/history-wire.json';

const day = Date.UTC(2027, 0, 1, 12) / 1000;
const target = (name: string, available = true, digit = 'a') => ({ key: { name, version: '1' }, digest: available ? digit.repeat(64) : null, available });
const event = (id: number, action: ActivityEvent['action'] = 'add', actor: ActivityEvent['actor'] = null,
  repository: string | null = null, targets = [target(`Type${id}`)], at = day): ActivityEvent => ({
  id: String(id), at, action, outcome: null, actor, repository, targets,
});
const page = (events: ActivityEvent[], next_before: string | null = null): ActivityPage => ({ events, next_before });
const render = (load: LoadHistory) => mount(History, { props: { load, open: vi.fn() } });

describe('global History', () => {
  it('loads typed pages with the decimal cursor intact', async () => {
    let path = '';
    const api = createClient((async (url: RequestInfo | URL) => {
      path = String(url);
      return new Response(JSON.stringify(fixture.response), { headers: { 'content-type': 'application/json' } });
    }) as typeof fetch);
    const loaded = await api.loadHistory(fixture.request.before, fixture.request.limit);
    expect(path).toBe('/trus/history?limit=2&before=9007199254741005');
    expect(loaded.events[0]?.id).toBe('9007199254741004');
    expect(loaded.next_before).toBe('9007199254741003');
  });

  it('coalesces a fixed batch of additions compactly, expands bounded targets, and carries grouping across pages', async () => {
    const first = Array.from({ length: 100 }, (_, index) => event(200 - index)), second = event(100);
    const load = vi.fn().mockResolvedValueOnce(page(first, '101')).mockResolvedValueOnce(page([second]));
    const view = render(load);
    await flushPromises();
    expect(view.findAll('.history-row h2').map(heading => heading.text())).toEqual(['100 additions']);
    expect(view.findAll('.history-row a').filter(link => link.isVisible())).toHaveLength(0);
    await view.get('summary').trigger('click');
    expect(view.findAll('.history-row a')).toHaveLength(5);
    await view.findAll('button').find(button => button.text() === 'Show more')!.trigger('click');
    expect(view.findAll('.history-row a')).toHaveLength(15);
    await view.findAll('button').find(button => button.text() === 'Load more')!.trigger('click');
    await flushPromises();
    expect(load).toHaveBeenLastCalledWith('101', 50);
    expect(view.findAll('.history-row h2').map(heading => heading.text())).toEqual(['101 additions']);
    expect(view.findAll('.history-row a').filter(link => link.isVisible())).toHaveLength(15);
  });

  it('keeps actor provenance, repository, unknown identities, UTC days, and multi-target events distinct', async () => {
    const entries = [
      event(20, 'add', { name: 'same', attribution: 'session' }),
      event(19, 'add', { name: 'same', attribution: 'submitted' }),
      event(18, 'add', { name: 'other', attribution: 'session' }),
      event(17, 'add', null, 'repo-a'), event(16, 'add', null, 'repo-b'),
      event(15), event(14), event(13, 'add', null, null, [target('Tomorrow')], day + 86400),
      event(12, 'release', null, null, [target('Removed', false), target('StillHere')]),
    ];
    const view = render(async () => page(entries));
    await flushPromises();
    expect(view.findAll('.history-row h2').map(heading => heading.text())).toEqual([
      'add', 'add', 'add', 'add', 'add', '2 additions', 'add', 'release',
    ]);
    expect(view.text()).toContain('same · session attribution');
    expect(view.text()).toContain('same · submitted attribution');
    expect(view.text()).toContain('Repository: repo-a');
    expect(view.text()).toContain('Repository: repo-b');
    expect(view.text()).toContain('Actor not recorded');
    const release = view.findAll('.history-row').at(-1)!;
    await release.get('summary').trigger('click');
    expect(release.findAll('a').map(link => link.text())).toEqual(['StillHere · 1']);
    expect(release.text()).toContain('Removed · 1 · unavailable');
  });

  it('shows only the rollout empty state and supports retry after a read fault', async () => {
    let failed = true;
    const load: LoadHistory = async () => {
      if (failed) throw new Error('temporary fault');
      return page([]);
    };
    const view = render(load);
    await flushPromises();
    expect(view.get('[role="alert"]').text()).toContain('temporary fault');
    failed = false;
    await view.get('button').trigger('click');
    await flushPromises();
    expect(view.text()).toContain('Activity is recorded from when History is enabled. Older activity is not available.');
  });

  it('retries a failed appended page with the same cursor and keeps the loaded rows', async () => {
    let calls = 0;
    const load: LoadHistory = async before => {
      calls++;
      if (!before) return page([event(2)], '1');
      if (calls === 2) throw new Error('page fault');
      return page([event(1)]);
    };
    const view = render(load);
    await flushPromises();
    await view.findAll('button').find(button => button.text() === 'Load more')!.trigger('click');
    await flushPromises();
    expect(view.get('[role="alert"]').text()).toContain('page fault');
    await view.findAll('button').find(button => button.text() === 'Retry')!.trigger('click');
    await flushPromises();
    expect(calls).toBe(3);
    expect(view.findAll('.history-row h2').map(heading => heading.text())).toEqual(['2 additions']);
  });

  it('opens only resolvable targets and carries the exact recorded digest', async () => {
    const open = vi.fn();
    const linked = event(3, 'lock', null, null, [target('Exact')]);
    const view = mount(History, { props: { load: async () => page([linked]), open } });
    await flushPromises();
    await view.get('summary').trigger('click');
    await view.get('a').trigger('click');
    expect(open).toHaveBeenCalledWith(linked.targets[0]);
    expect(view.text()).not.toContain('unavailable');
  });

  it('does not display a replacement pin reached from a stale historical target', async () => {
    const current: TypeSummary = {
      pin: { key: { name: 'Exact', version: '1' }, digest: 'b'.repeat(64) }, kind: 'record', state: 'draft', previous: null,
      before: 'before', after: 'after', change: 'unchanged', release_blocker: null, review_token: 'current', released_order: null,
      released_at: null, passing_languages: [], last_change: { action: 'propose', actor: 'author', at: day },
    };
    const fetcher = vi.fn(async () => new Response(JSON.stringify({ ok: true, data: [current] }), { headers: { 'content-type': 'application/json' } }));
    vi.stubGlobal('fetch', fetcher as unknown as typeof fetch);
    window.history.replaceState(null, '', `#/type/Exact/1/overview?digest=${'a'.repeat(64)}`);
    const view = mount(App);
    await flushPromises();
    expect(view.text()).toContain('This historical pin is no longer current. Return to History to inspect the event.');
    expect(view.text()).not.toContain('Kind: record');
    expect(fetcher).toHaveBeenCalledTimes(1);
  });
  it('navigates a live history target through the exact type route with its recorded digest', async () => {
    const digest = 'c'.repeat(64), exact = { key: { name: 'Exact', version: '1' }, digest };
    const current: TypeSummary = {
      pin: exact, kind: 'record', state: 'draft', previous: null, before: 'before', after: 'after', change: 'unchanged',
      release_blocker: null, review_token: 'current', released_order: null, released_at: null, passing_languages: [],
      last_change: { action: 'propose', actor: 'author', at: day },
    };
    const item: StoredType = {
      pin: exact, state: 'draft', review_token: 'current', lock_id: null, evidence_digest: '',
      definition: { kind: 'record', model: 'class Exact: pass', schema: '{"type":"object"}', renderings: {}, samples: [],
        layout: null, enum_text: null, references: [], required_cases: [] },
      schema_match: { command: 'verify', model_hash: 'model', schema_hash: 'schema', outcome: 'pass' },
      sign_offs: [], reports: [], history: [], used_by: [],
    };
    const fetcher = vi.fn(async (url: RequestInfo | URL) => {
      const path = String(url);
      const data = path.startsWith('/trus/history') ? page([event(2, 'lock', null, null, [{ key: exact.key, digest, available: true }])])
        : path === '/trus/types' ? [current] : item;
      return new Response(JSON.stringify({ ok: true, data }), { headers: { 'content-type': 'application/json' } });
    });
    vi.stubGlobal('fetch', fetcher as unknown as typeof fetch);
    window.history.replaceState(null, '', '#/history');
    const view = mount(App);
    await flushPromises();
    await view.get('summary').trigger('click');
    await view.findAll('a').find(link => link.text() === 'Exact · 1')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe(`#/type/Exact/1/overview?digest=${digest}`);
    expect(view.get('h1').text()).toBe('Exact · 1');
    expect(fetcher.mock.calls.map(([url]) => String(url))).toContain('/trus/type?name=Exact&version=1');
  });

  it('keeps the newly selected route when a pending History read finishes out of order', async () => {
    let resolveHistory!: (response: Response) => void;
    const pending = new Promise<Response>(resolve => { resolveHistory = resolve; });
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => String(url).startsWith('/trus/history')
      ? pending : new Response(JSON.stringify({ ok: true, data: [] }), { headers: { 'content-type': 'application/json' } })) as typeof fetch);
    window.history.replaceState(null, '', '#/history');
    const view = mount(App);
    await flushPromises();
    await view.findAll('button').find(button => button.text() === 'Types')!.trigger('click');
    await flushPromises();
    resolveHistory(new Response(JSON.stringify({ ok: true, data: page([event(88, 'release')]) }), { headers: { 'content-type': 'application/json' } }));
    await flushPromises();
    expect(window.location.hash).toBe('#/types/all');
    expect(view.get('h1').text()).toBe('Types');
    expect(view.text()).not.toContain('release');
  });
});
