import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../src/App.vue';
import TypePage from '../src/contracts/Type.vue';
import { createClient } from '../src/contracts/client';
import { clearSession, saveSession } from '../src/contracts/state';
import type { StoredType, TypeSummary } from '../src/contracts/wire';

const key = { name: 'Rust::Type', version: '0.10' };
const pin = { key, digest: 'pin-1' };
const summary: TypeSummary = {
  pin, kind: 'record', state: 'locked', previous: null, before: 'before', after: 'after', change: 'changed', release_blocker: null,
  review_token: 'review-1', released_order: null, released_at: null, passing_languages: ['rust'],
  last_change: { action: 'lock', actor: 'one@team', at: 10 },
};
const stored: StoredType = {
  pin, definition: { kind: 'record', model: 'after', schema: '{"type":"object"}', renderings: { rust: 'struct A;' }, samples: [], layout: null, enum_text: null, references: [], required_cases: [] },
  schema_match: { model_hash: 'model', schema_hash: 'schema', outcome: 'pass', command: 'verify' }, state: 'locked', sign_offs: [],
  lock_id: 'lock-1', evidence_digest: 'evidence-1', review_token: 'review-1', reports: [], history: [], used_by: [],
};
const envelope = (data: unknown, status = 200) => new Response(JSON.stringify(status === 401
  ? { ok: false, error: { code: 'SESSION_REQUIRED', message: 'session expired' } }
  : { ok: true, data }), { status, headers: { 'content-type': 'application/json' } });
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(done => { resolve = done; });
  return { promise, resolve };
}
function typeResponse(row = stored) { return envelope(row); }

enableAutoUnmount(afterEach);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date('2026-12-24T20:00:00Z'));
  window.history.replaceState(null, '', '/');
  clearSession();
});
afterEach(() => { vi.restoreAllMocks(); vi.useRealTimers(); clearSession(); window.history.replaceState(null, '', '/'); document.body.innerHTML = ''; });

describe('HTTP contract client', () => {
  it('uses same-origin credentials and decodes the response envelope', async () => {
    let request: RequestInit | undefined;
    const api = createClient((async (_url: RequestInfo | URL, init?: RequestInit) => { request = init; return envelope([summary]); }) as typeof fetch);
    expect(await api.list()).toEqual([summary]);
    expect(request?.credentials).toBe('same-origin');
  });
});

describe('route driven App', () => {
  it('restores exact catalogue filters and page from browser history without another read', async () => {
    const rows = Array.from({ length: 51 }, (_, index) => ({ ...summary, pin: { ...pin, key: { name: `Type${index}`, version: '1' }, digest: `pin-${index}` } }));
    let lists = 0;
    vi.stubGlobal('fetch', (async () => { lists += 1; return envelope(rows); }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.findAll('.page-tab').find(tab => tab.text().includes('All'))!.trigger('click');
    await w.get('[aria-label="Find a type or field"]').setValue('Type');
    await w.get('[aria-label="Version filter"]').setValue('1');
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Next')!.trigger('click');
    expect(window.location.hash).toBe('#/types/all?q=Type&version=1&page=2');
    expect(w.get('.app-nav').get('[aria-label="Find a type or field"]').element).toBeDefined();
    expect(w.text()).toContain('50 selected');
    const count = lists;
    window.history.replaceState(null, '', '#/types/all?q=Type&version=1');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(window.location.hash).toBe('#/types/all?q=Type&version=1');
    expect(w.text()).toContain('50 selected');
    window.history.replaceState(null, '', '#/types/released?q=Type&version=1');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.find('.page-actionbar').exists()).toBe(false);
    expect(lists).toBe(count);
  });

  it('loads the exact type route, changes tabs and encodes the selected language', async () => {
    const requests: string[] = [];
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      requests.push(String(url));
      return String(url).startsWith('/trus/types') ? envelope([summary]) : typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    expect(w.text()).toContain('Rust::Type · 0.10');
    expect(requests).toContain('/trus/type?name=Rust%3A%3AType&version=0.10');
    await w.findAll('.page-tab').find(tab => tab.text() === 'Code')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe('#/type/Rust%3A%3AType/0.10/code');
    await w.get('select').setValue('rust');
    expect(window.location.hash).toBe('#/type/Rust%3A%3AType/0.10/code/rust');
    await w.findAll('.page-tab').find(tab => tab.text() === 'Changes')!.trigger('click');
    expect(window.location.hash).toBe('#/type/Rust%3A%3AType/0.10/changes');
  });

  it('shows an explicit malformed type address and returns a direct approval address to selection', async () => {
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/type/%/0.10/overview');
    const malformed = mount(App);
    expect(malformed.get('[role="alert"]').text()).toContain('malformed');
    malformed.unmount();
    window.history.replaceState(null, '', '#/approve/unlock');
    const direct = mount(App);
    await flushPromises();
    expect(window.location.hash).toBe('#/types/all');
    expect(direct.get('h1').text()).toBe('Types');
  });

  it('retries an unavailable first catalogue read and reviews only the fresh exact pin', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, reviews = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 1
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'try again' } }), { status: 503 })
        : envelope([summary]);
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: JSON.parse(String(init?.body)), omitted: [] }); }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    expect(w.text()).toContain('Catalogue unavailable');
    expect(w.text()).not.toContain('No types match these filters');
    expect(w.text()).not.toContain('Showing retained catalogue rows');
    expect(w.findAll('[role="alert"]')).toHaveLength(1);
    await w.findAll('button').find(button => button.text() === 'Retry')!.trigger('click');
    await flushPromises();
    expect(w.findAll('[role="alert"]')).toHaveLength(0);
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(true);
    expect(reviews).toBe(1);
    expect(lists).toBe(3);
  });

  it('owns a failed review refresh once and keeps an unrelated review failure through retry', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const pendingReview = deferred<Response>();
    let lists = 0, reviews = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 2
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'refresh failed' } }), { status: 503 })
        : envelope([summary]);
      if (path === '/trus/group/review') {
        if (++reviews === 1) return new Response(JSON.stringify({ ok: false, error: { code: 'STATE_CONFLICT', message: 'review failed' } }), { status: 409 });
        return pendingReview.promise;
      }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.findAll('[role="alert"]')).toHaveLength(1);
    expect(w.get('[role="alert"]').text()).toBe('refresh failed');
    await w.findAll('button').find(button => button.text() === 'Retry')!.trigger('click');
    await flushPromises();
    expect(w.findAll('[role="alert"]')).toHaveLength(0);

    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toBe('review failed');
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toBe('review failed');
    pendingReview.resolve(envelope({ group: { action: 'release', selection: [{ pin, review_token: 'review-1' }] }, omitted: [] }));
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(true);
  });

  it('shows a failed review refresh on the type page without a hidden catalogue alert', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      if (String(url).startsWith('/trus/types')) return ++lists === 2
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'type refresh failed' } }), { status: 503 })
        : envelope([summary]);
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Review release')!.trigger('click');
    await flushPromises();
    expect(w.get('h1').text()).toBe('Rust::Type · 0.10');
    expect(w.findAll('[role="alert"]')).toHaveLength(1);
    expect(w.get('[role="alert"]').text()).toBe('type refresh failed');
  });

  it('shows an actually empty catalogue after a successful empty read', async () => {
    vi.stubGlobal('fetch', (async () => envelope([])) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    expect(w.text()).toContain('No types match these filters.');
    expect(w.text()).not.toContain('Catalogue unavailable');
    expect(w.text()).not.toContain('Showing retained catalogue rows');
  });

  it('reports a lost transition response as unknown and reads state without retrying the POST', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, transitions = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(++lists === 3 ? [{ ...summary, state: 'proposed', review_token: 'review-2' }] : [summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') { transitions += 1; return new Response('', { status: 503 }); }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('unlock outcome unknown');
    expect(transitions).toBe(1);
    expect(lists).toBe(3);
  });

  it('shows a terminal view error when the post-transition exact list read fails', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    let lists = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 4
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'list offline' } }), { status: 503 })
        : envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await w.get('nav').findAll('button').find(button => button.text() === 'Evidence')!.trigger('click');
    await flushPromises();
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Rust::Type · 0.10');
    expect(w.get('[role="alert"]').text()).toContain('list offline');
    expect(w.text()).not.toContain('Loading type…');
  });

  it('clears a malformed route error when history returns to the same valid route', async () => {
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    window.history.replaceState(null, '', '#/types/nope');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('malformed');
    window.history.replaceState(null, '', '#/types/all');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.find('[role="alert"]').exists()).toBe(false);
    window.history.replaceState(null, '', '#/types/nope');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Types')!.trigger('click');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('replaces a signed-out restored approval so Back reaches its earlier route', async () => {
    const draft = { action: 'unlock', pins: [pin] };
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    window.history.pushState(draft, '', '#/approve/unlock');
    const replace = vi.spyOn(window.history, 'replaceState');
    const w = mount(App);
    await flushPromises();
    expect(window.location.hash).toBe('#/signin');
    expect(replace).toHaveBeenCalledWith(null, '', '#/signin');
    window.history.replaceState(null, '', '#/types/all');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Types');
  });

  it.each(['filter', 'search'] as const)('clears a malformed route alert on valid catalogue %s navigation', async action => {
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/types/nope');
    const w = mount(App);
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('malformed');
    if (action === 'filter') await w.findAll('.page-tab').find(tab => tab.text().includes('All'))!.trigger('click');
    else await w.get('[aria-label="Find a type or field"]').setValue('Rust');
    expect(window.location.hash).toContain('#/types/');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('clears a malformed route alert when review pushes a valid approval address', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      return path.startsWith('/trus/type?') ? typeResponse() : envelope([summary]);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/nope');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe('#/approve/release');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('clears Loading after a held exact read loses its stale stamp to a failed owned refresh', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), original = deferred<Response>();
    let lists = 0, shows = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 4
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'list offline' } }), { status: 503 })
        : envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      if (path.startsWith('/trus/type?')) return ++shows === 2 ? original.promise : typeResponse();
      return envelope([summary]);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    window.history.pushState(null, '', '#/type/Rust%3A%3AType/0.10/evidence');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('list offline');
    expect(w.text()).not.toContain('Loading type…');
    original.resolve(typeResponse());
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('list offline');
    expect(w.text()).not.toContain('Loading type…');
  });

  it('treats a missing fragment on browser history as the default catalogue', async () => {
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => String(url).startsWith('/trus/type?') ? typeResponse() : envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    window.history.replaceState(null, '', '/');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Types');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('pushes the first header search from a type and replaces later query edits', async () => {
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => String(url).startsWith('/trus/type?') ? typeResponse() : envelope([summary])) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/history');
    const w = mount(App);
    await flushPromises();
    const push = vi.spyOn(window.history, 'pushState');
    const replace = vi.spyOn(window.history, 'replaceState');
    const search = w.get('[aria-label="Find a type or field"]');
    await search.setValue('di');
    expect(push).toHaveBeenCalledWith(null, '', '#/types/all?q=di');
    await search.setValue('diff');
    expect(replace).toHaveBeenCalledWith(null, '', '#/types/all?q=diff');
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/history');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Rust::Type · 0.10');
    expect(window.location.hash).toBe('#/type/Rust%3A%3AType/0.10/history');
  });

  it('cancels a standalone blocked Unlock without adding its pin to catalogue selection', async () => {
    const blocked = { ...summary, release_blocker: { code: 'EVIDENCE_REQUIRED' as const, key, reason: 'QA missing' } };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([blocked]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      return typeResponse();
    }) as typeof fetch);
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect(w.find('[role="alert"]').exists()).toBe(false);
    expect(w.find('.page-actionbar').exists()).toBe(false);
    expect((w.get('input[aria-label="Select Rust::Type 0.10"]').element as HTMLInputElement).checked).toBe(false);
  });

  it('preserves valid exact catalogue pins when a lock review is cancelled', async () => {
    const proposed = { ...summary, state: 'proposed' as const };
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (String(_url) === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (String(_url).startsWith('/trus/type?')) return typeResponse({ ...stored, state: 'proposed' });
      return envelope([proposed]);
    }) as typeof fetch);
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select Rust::Type 0.10"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to lock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect((w.get('input[aria-label="Select Rust::Type 0.10"]').element as HTMLInputElement).checked).toBe(true);
    expect(w.text()).toContain('1 selected');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('returns a successful still-owned approval to the catalogue without replaying it', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let transitions = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') { transitions += 1; return envelope([stored]); }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe('#/types/all');
    expect(w.get('[role="status"]').text()).toContain('unlock succeeded');
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(transitions).toBe(1);
  });

  it('leaves a newer exact route active when a successful approval POST completes late', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const b = { ...summary, pin: { key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, b]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return typeResponse(path.includes('Type%3A%3AB') ? { ...stored, pin: b.pin } : stored);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    window.history.pushState(null, '', '#/type/Type%3A%3AB/1/history');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    transition.resolve(envelope([stored]));
    await flushPromises();
    expect(window.location.hash).toBe('#/type/Type%3A%3AB/1/history');
    expect(w.get('h1').text()).toBe('Type::B · 1');
    expect(w.text()).toContain('unlock succeeded');
  });

  it.each(['failed prior', 'wrong prior digest'] as const)('keeps current details readable when the %s cannot be verified', async priorMode => {
    const expected = { key: { name: 'Rust::Type', version: '0.9' }, digest: 'prior-pin' };
    const current = { ...summary, previous: expected };
    const prior = { ...stored, pin: { key: expected.key, digest: priorMode === 'failed prior' ? 'prior-pin' : 'wrong-pin' } };
    const requests: string[] = [];
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      requests.push(path);
      if (path.startsWith('/trus/types')) return envelope([current]);
      if (new URL(path, 'http://test').searchParams.get('version') === '0.9') {
        return priorMode === 'failed prior' ? new Response('', { status: 404 }) : typeResponse(prior);
      }
      return typeResponse({ ...stored, pin: current.pin });
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/changes');
    const w = mount(App);
    await flushPromises();
    expect(w.get('h1').text()).toBe('Rust::Type · 0.10');
    expect(w.text()).toContain('Previous version unavailable. Comparison unavailable.');
    expect(w.find('[role="alert"]').exists()).toBe(false);
    expect(requests).toContain('/trus/type?name=Rust%3A%3AType&version=0.9');
  });

  it('passes exact available type versions from catalogue rows without a second catalogue read', async () => {
    const older = { ...summary, pin: { key: { ...key, version: '0.9' }, digest: 'pin-0.9' } };
    let lists = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) { lists += 1; return envelope([summary, older]); }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    expect(w.getComponent(TypePage).props('versions')).toEqual(['0.10', '0.9']);
    expect(w.get('select[aria-label="Type version"]').findAll('option').map(option => option.element.value)).toEqual(['0.10', '0.9']);
    expect(lists).toBe(1);
  });

  it('stores only exact pins for approval, re-reviews on restore, and never replays a transition', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const nativePushState = window.history.pushState.bind(window.history);
    vi.spyOn(window.history, 'pushState').mockImplementation((state, title, url) => { structuredClone(state); nativePushState(state, title, url); });
    let reviews = 0, transitions = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: JSON.parse(String(init?.body)), omitted: [] }); }
      if (path === '/trus/group') { transitions += 1; return envelope([stored]); }
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App, { attachTo: document.body });
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe('#/approve/unlock');
    expect(window.history.state).toEqual({ action: 'unlock', pins: [pin] });
    expect(JSON.stringify(window.history.state)).not.toContain('review-1');
    const draft = window.history.state;
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    expect(transitions).toBe(1);
    w.unmount();
    window.history.replaceState(draft, '', '#/approve/unlock');
    const restored = mount(App);
    await flushPromises();
    expect(reviews).toBe(2);
    expect(transitions).toBe(1);
    expect(restored.findAll('button').some(button => button.text() === 'Confirm unlock')).toBe(true);
  });

  it.each(['overview', 'evidence'] as const)('keeps a pending public detail read on /%s after a protected transition rejects the session', async tab => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), pending = deferred<Response>();
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, b]);
      if (path.startsWith('/trus/type')) return new URL(path, 'http://test').searchParams.get('name') === 'Type::B' ? pending.promise : typeResponse();
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    window.history.pushState(null, '', `#/type/Type%3A%3AB/1/${tab}`);
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    transition.resolve(envelope(undefined, 401));
    await flushPromises();
    pending.resolve(typeResponse({ ...stored, pin: b.pin }));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Type::B · 1');
    expect(w.get('nav').text()).toContain('Sign in');
    expect(w.text()).toContain('unlock refused: session expired');
  });

  it.each([
    ['Type', 'old response first'], ['Type', 'new response first'],
    ['Evidence', 'old response first'], ['Evidence', 'new response first'],
  ] as const)('keeps the accepted transition snapshot on %s when the %s', async (target, order) => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), oldDetail = deferred<Response>(), newDetail = deferred<Response>();
    const oldReport = { case: { repo: 'old/repo', language: 'rust', suite: 'wire', case_id: 'old-case' }, commit: 'old-commit', outcome: 'pass' as const,
      command: 'old evidence command', repo_url: 'https://old.example.test/report', artifacts: [{ path: 'old-result.json', digest: 'old-artifact' }] };
    const immutableDefinition = { ...stored.definition, required_cases: [oldReport.case] };
    const oldStored = { ...stored, definition: immutableDefinition, reports: [oldReport], sign_offs: [{ stage: 'qa' as const, outcome: 'pass' as const, at: 20, reviewer: 'old-qa@team', notes: 'old QA sign-off' }] };
    const freshSummary = { ...summary, review_token: 'review-2', state: 'proposed' as const };
    const freshStored = { ...stored, definition: immutableDefinition, review_token: 'review-2', state: 'proposed' as const, reports: [], sign_offs: [] };
    let lists = 0, shows = 0, reviews = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(++lists < 4 ? [summary] : [freshSummary]);
      if (path.startsWith('/trus/type')) {
        shows += 1;
        return shows === 3 ? oldDetail.promise : shows === 4 ? newDetail.promise : typeResponse(shows > 4 ? freshStored : oldStored);
      }
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: JSON.parse(String(init?.body)), omitted: [] }); }
      if (path === '/trus/group') return transition.promise;
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    const tab = target === 'Type' ? 'overview' : 'evidence';
    window.history.pushState(null, '', `#/type/Rust%3A%3AType/0.10/${tab}`);
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(shows).toBe(3);
    expect(reviews).toBe(1);
    transition.resolve(envelope([freshStored]));
    await flushPromises();
    expect(shows).toBe(4);
    if (order === 'old response first') {
      oldDetail.resolve(typeResponse(oldStored));
      await flushPromises();
      newDetail.resolve(typeResponse(freshStored));
    } else {
      newDetail.resolve(typeResponse(freshStored));
      await flushPromises();
        oldDetail.resolve(typeResponse(oldStored));
    }
    await flushPromises();
    expect(window.location.hash).toBe(`#/type/Rust%3A%3AType/0.10/${tab}`);
    expect(w.text()).toContain('Ready to lock');
    expect(w.text()).toContain('pin-1');
    expect(w.text()).not.toContain('old-result.json');
    expect(w.text()).not.toContain('old QA sign-off');
    expect(w.text()).not.toContain('old evidence command');
    const accepted = w.getComponent(TypePage).props('item') as StoredType;
    expect(accepted.state).toBe('proposed');
    expect(accepted.review_token).toBe('review-2');
    expect(accepted.reports).toEqual([]);
    expect(accepted.sign_offs).toEqual([]);
    if (target === 'Evidence') {
      expect(w.text()).toContain('Missing');
      expect(w.find('[role="alert"]').exists()).toBe(false);
      expect(w.text()).not.toContain('Loading type…');
    }
  });

  it.each(['held list first', 'post-transition list first'] as const)('supersedes only the pre-transition exact list when the %s', async order => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>(), held = deferred<Response>(), fresh = deferred<Response>();
    const next = { ...summary, state: 'proposed' as const, review_token: 'review-2' };
    const latest = { ...stored, state: 'proposed' as const, review_token: 'review-2', definition: { ...stored.definition, model: 'fresh model' } };
    let lists = 0, shows = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) {
        const number = ++lists;
        return number === 3 ? held.promise : number === 4 ? fresh.promise : envelope(number < 4 ? [summary] : [next]);
      }
      if (path.startsWith('/trus/type')) { shows += 1; return typeResponse(shows > 2 ? latest : stored); }
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    window.history.pushState(null, '', '#/type/Rust%3A%3AType/0.10/changes');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    transition.resolve(envelope([latest]));
    await flushPromises();
    if (order === 'held list first') {
      held.resolve(envelope([summary]));
      await flushPromises();
      fresh.resolve(envelope([next]));
    } else {
      fresh.resolve(envelope([next]));
      await flushPromises();
      held.resolve(envelope([summary]));
    }
    await flushPromises();
    expect(shows).toBe(3);
    expect(w.text()).toContain('fresh model');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it.each(['same session', 'newer session'] as const)('ignores a protected review response after navigation for the %s', async identity => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const review = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return review.promise;
      if (path === '/trus/session') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return typeResponse();
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    await w.get('nav').findAll('button').find(button => button.text() === 'one@team')!.trigger('click');
    if (identity === 'newer session') {
      await w.get('input[autocomplete="username"]').setValue('two');
      await w.get('input[type="password"]').setValue('password');
      await w.get('form').trigger('submit');
      await flushPromises();
    }
    review.resolve(envelope(undefined, 401));
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.text()).not.toContain('session expired');
    expect(w.get('nav').text()).toContain(identity === 'newer session' ? 'two@team' : 'Sign in');
  });

  it('keeps a newer session and reports a generic refusal from the older transition', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      if (path === '/trus/session' && init?.method === 'POST') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await w.get('nav').findAll('button').find(button => button.text() === 'one@team')!.trigger('click');
    await w.get('input[autocomplete="username"]').setValue('two');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code: 'SESSION_REQUIRED', message: 'older credential revoked' } }), { status: 401 }));
    await flushPromises();
    expect(w.get('nav').text()).toContain('two@team');
    expect(w.text()).toContain('unlock refused: session expired');
    expect(w.text()).not.toContain('older credential revoked');
  });

  it('disables approval after the controlled session expiry', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 1 });
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      return envelope([summary]);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await vi.advanceTimersByTimeAsync(1000);
    await flushPromises();
    expect(w.findAll('button').some(button => button.text() === 'Confirm unlock')).toBe(false);
    expect(window.location.hash).toBe('#/signin');
    expect(w.get('[role="alert"]').text()).toBe('Your session expired. Sign in again.');
  });

  it('treats SESSION_REQUIRED on sign-out as a completed sign-out', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let signOuts = 0;
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') { signOuts += 1; return envelope(undefined, 401); }
      return envelope([summary]);
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(signOuts).toBe(1);
    expect(window.location.hash).toBe('#/signin');
    expect(w.get('nav').text()).toContain('Sign in');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('keeps a newer session when sign-out for the prior session finishes late', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const signOut = deferred<Response>();
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') return signOut.promise;
      if (init?.method === 'POST') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope([summary]);
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await w.get('nav').findAll('button').find(button => button.text() === 'one@team')!.trigger('click');
    await w.get('input[autocomplete="username"]').setValue('two');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    signOut.resolve(envelope(undefined, 401));
    await flushPromises();
    expect(w.get('nav').text()).toContain('two@team');
    expect(window.location.hash).toBe('#/types/needs-you');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('does not let an earlier expiry timer clear a newer session', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 1 });
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'POST') return envelope({ name: 'two@team', expires_at: Date.now() / 1000 + 3600 });
      return envelope([summary]);
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.get('nav').findAll('button').find(button => button.text() === 'one@team')!.trigger('click');
    await w.get('input[autocomplete="username"]').setValue('two');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    await vi.advanceTimersByTimeAsync(1000);
    await flushPromises();
    expect(w.get('nav').text()).toContain('two@team');
    expect(window.location.hash).toBe('#/types/needs-you');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('does not let a late list response replace the exact route opened while it was pending', async () => {
    const older = deferred<Response>();
    let lists = 0;
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 1 ? older.promise : envelope([b]);
      return typeResponse({ ...stored, pin: b.pin });
    }) as typeof fetch);
    const w = mount(App);
    window.history.pushState(null, '', '#/type/Type%3A%3AB/1/overview');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Type::B · 1');
    older.resolve(envelope([summary]));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Type::B · 1');
    expect(w.text()).not.toContain('Rust::Type');
  });

  it('publishes only the latest overlapping exact review and cancels a superseded prompt', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const older = deferred<Response>(), newer = deferred<Response>();
    let reviews = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') return (++reviews === 1 ? older : newer).promise;
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App, { attachTo: document.body });
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    const body = { action: 'unlock', selection: [{ pin, review_token: 'review-1' }] };
    const result = (reason: string) => envelope({ group: body, omitted: [{ key: { name: 'Old', version: '1' }, code: 'NOT_FOUND', reason }] });
    newer.resolve(result('newer review')); await flushPromises();
    const typesButton = w.get('nav').findAll('button').find(button => button.text() === 'Types')!;
    typesButton.element.focus();
    await w.get('input[type="checkbox"]').setValue(true);
    older.resolve(result('older review')); await flushPromises();
    expect(reviews).toBe(2);
    expect(window.location.hash).toBe('#/approve/unlock');
    expect(w.text()).toContain('newer review');
    expect(w.text()).not.toContain('older review');
    expect((w.get('input[type="checkbox"]').element as HTMLInputElement).checked).toBe(true);
    expect(document.activeElement).toBe(typesButton.element);
    await w.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect(window.location.hash).toBe('#/types/all');
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.find('.page-actionbar').exists()).toBe(false);
    expect((w.get('input[aria-label="Select Rust::Type 0.10"]').element as HTMLInputElement).checked).toBe(false);
  });

  it('keeps a refusal visible and refreshes the affected type after navigation during the transition', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    let latest = summary, latestType = stored, reviews = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([latest]);
      if (path.startsWith('/trus/type')) return typeResponse(latestType);
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: JSON.parse(String(init?.body)), omitted: [] }); }
      if (path === '/trus/group') return transition.promise;
      return envelope([latest]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    window.history.pushState(null, '', '#/type/Rust%3A%3AType/0.10/changes');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    latest = { ...summary, state: 'proposed', review_token: 'review-2' };
    latestType = { ...stored, state: 'proposed', review_token: 'review-2' };
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    expect(reviews).toBe(1);
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code: 'STATE_CONFLICT', message: 'changed elsewhere' } }), { status: 409 }));
    await flushPromises();
    expect(w.text()).toContain('unlock refused: changed elsewhere');
    expect(w.text()).toContain('Status: Ready to lock');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('keeps a successful outcome when the following catalogue refresh fails', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, transitions = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return ++lists === 3 ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message: 'refresh failed' } }), { status: 503 }) : envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') { transitions += 1; return envelope([stored]); }
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await flushPromises();
    expect(transitions).toBe(1);
    expect(w.get('[role="status"]').text()).toContain('unlock succeeded');
    expect(w.text()).toContain('Showing retained catalogue rows; data is stale');
    expect((w.get('input[aria-label="Select Rust::Type 0.10"]').element as HTMLInputElement).disabled).toBe(true);
  });

  it('keeps a same-message sign-out error after catalogue Retry succeeds', async () => {
    const message = 'The daemon could not complete the request.';
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, signOuts = 0;
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (String(_url).startsWith('/trus/types')) return ++lists === 1
        ? new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message } }), { status: 503 })
        : envelope([summary]);
      if (init?.method === 'DELETE') {
        signOuts += 1;
        return new Response(JSON.stringify({ ok: false, error: { code: 'UNAVAILABLE', message } }), { status: 503 });
      }
      return typeResponse();
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(signOuts).toBe(1);
    expect(w.get('nav').text()).toContain('one@team');
    await w.findAll('button').find(button => button.text() === 'Retry')!.trigger('click');
    await flushPromises();
    expect(w.findAll('[role="alert"]')).toHaveLength(1);
    expect(w.get('[role="alert"]').text()).toBe(message);
    expect(w.get('nav').text()).toContain('one@team');
  });

  it.each([
    ['conflict', 'STATE_CONFLICT', 'lock refused', 409],
    ['current session 401', 'SESSION_REQUIRED', 'expired current session', 401],
  ] as const)('keeps a refusal visible on the Types list after navigation during the POST (%s)', async (_kind, code, message, status) => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const transition = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path === '/trus/group/review') return envelope({ group: JSON.parse(String(init?.body)), omitted: [] });
      if (path === '/trus/group') return transition.promise;
      return typeResponse();
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/overview');
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Unlock')!.trigger('click');
    await flushPromises();
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm unlock')!.trigger('click');
    await w.get('nav').findAll('button').find(button => button.text() === 'Types')!.trigger('click');
    transition.resolve(new Response(JSON.stringify({ ok: false, error: { code, message } }), { status }));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Types');
    expect(w.text()).toContain(`unlock refused: ${message}`);
    expect(w.get('nav').text()).toContain(status === 401 ? 'Sign in' : 'one@team');
  });

  it.each(['pending', 'failed'] as const)('never shows version 1 evidence while the selected version 2 detail is %s', async mode => {
    const versionOne = { ...summary, pin: { key, digest: 'digest-1' }, previous: null };
    const versionTwoKey = { name: key.name, version: '0.20' };
    const versionTwo = { ...summary, pin: { key: versionTwoKey, digest: 'digest-2' }, previous: null };
    const oldReport = { case: { repo: 'v1-only/repo', language: 'rust', suite: 'wire', case_id: 'v1-artifact' }, commit: 'v1-commit', outcome: 'pass' as const,
      command: 'v1-only-command', repo_url: 'https://v1.example.test/report', artifacts: [{ path: 'v1-only-result.json', digest: 'v1-artifact-digest' }] };
    const versionOneStored = { ...stored, pin: versionOne.pin, definition: { ...stored.definition, required_cases: [oldReport.case] }, reports: [oldReport] };
    const pending = deferred<Response>();
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([versionOne, versionTwo]);
      if (path.startsWith('/trus/type')) {
        const requested = new URL(path, 'http://test').searchParams.get('version');
        if (requested === versionTwoKey.version) return mode === 'pending' ? pending.promise : new Response('', { status: 404 });
        return typeResponse(versionOneStored);
      }
      return envelope([versionOne, versionTwo]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AType/0.10/evidence');
    const w = mount(App);
    await flushPromises();
    expect(w.text()).toContain('v1-only-result.json');
    window.history.pushState(null, '', '#/type/Rust%3A%3AType/0.20/evidence');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    expect(w.text()).not.toContain('v1-only-result.json');
    expect(w.text()).not.toContain('v1-only-command');
    if (mode === 'pending') {
      expect(w.text()).toContain('Rust::Type · 0.20');
      expect(w.text()).toContain('Loading type…');
    } else expect(w.text()).toContain('HTTP 404');
  });

  it('shows an exact digest omission and never submits a replacement pin', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, reviews = 0, transitions = 0;
    const changed = { ...summary, pin: { ...pin, digest: 'replacement' }, review_token: 'review-2' };
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(++lists === 1 ? [summary] : [changed]);
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: { action: 'release', selection: [] }, omitted: [] }); }
      if (path === '/trus/group') { transitions += 1; return envelope([]); }
      return typeResponse();
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(window.location.hash).toBe('#/approve/release');
    expect(w.text()).toContain('selected pin changed');
    expect(reviews).toBe(0);
    expect(transitions).toBe(0);
    expect((w.findAll('button').find(button => button.text() === 'Confirm release')!.element as HTMLButtonElement).disabled).toBe(true);
  });

  it('sends the fresh review token for an existing exact pin and transitions that reviewed group', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const old = { ...summary, review_token: 'old-token' };
    const fresh = { ...summary, review_token: 'fresh-token' };
    let lists = 0, reviewBody: unknown, transitionBody: unknown;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(++lists === 1 ? [old] : [fresh]);
      if (path.startsWith('/trus/type')) return typeResponse({ ...stored, review_token: 'fresh-token' });
      if (path === '/trus/group/review') {
        reviewBody = JSON.parse(String(init?.body));
        return envelope({ group: reviewBody, omitted: [] });
      }
      if (path === '/trus/group') { transitionBody = JSON.parse(String(init?.body)); return envelope([stored]); }
      return envelope([fresh]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    const body = reviewBody as { action: string; selection: { pin: typeof pin; review_token: string }[] };
    expect(body.action).toBe('release');
    expect(body.selection).toEqual([{ pin, review_token: 'fresh-token' }]);
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await flushPromises();
    expect(transitionBody).toEqual(reviewBody);
  });

  it('blocks confirmation when the review response returns a different token', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let transitions = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary]);
      if (path.startsWith('/trus/type')) return typeResponse();
      if (path === '/trus/group/review') {
        const submitted = JSON.parse(String(init?.body));
        return envelope({ group: { ...submitted, selection: submitted.selection.map((entry: { pin: typeof pin }) => ({ ...entry, review_token: 'mismatched-token' })) }, omitted: [] });
      }
      if (path === '/trus/group') { transitions += 1; return envelope([stored]); }
      return envelope([summary]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.find('[aria-label="Group confirmation"]').exists()).toBe(false);
    expect(w.text()).toContain('reviewed type snapshot no longer matches');
    expect(w.findAll('button').some(button => button.text().startsWith('Confirm'))).toBe(false);
    expect(transitions).toBe(0);
  });

  it('sends two exact selected pins together in one group request', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    const second = { ...summary, pin: { key: { name: 'Other::Type', version: '2' }, digest: 'pin-2' }, review_token: 'review-2' };
    const secondStored = { ...stored, pin: second.pin, review_token: 'review-2' };
    let reviewBody: unknown, transitionBody: unknown, reviewCount = 0, transitionCount = 0;
    const fetcher = (async (url: RequestInfo | URL, init?: RequestInit) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, second]);
      if (path.startsWith('/trus/type')) {
        const name = new URL(path, 'http://test').searchParams.get('name');
        return typeResponse(name === second.pin.key.name ? secondStored : stored);
      }
      if (path === '/trus/group/review') { reviewCount += 1; reviewBody = JSON.parse(String(init?.body)); return envelope({ group: reviewBody, omitted: [] }); }
      if (path === '/trus/group') { transitionCount += 1; transitionBody = JSON.parse(String(init?.body)); return envelope([stored, secondStored]); }
      return envelope([summary, second]);
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    const expected = [
      { pin, review_token: 'review-1' },
      { pin: second.pin, review_token: 'review-2' },
    ];
    expect(reviewCount).toBe(1);
    expect((reviewBody as { selection: unknown[] }).selection).toHaveLength(2);
    expect((reviewBody as { selection: unknown[] }).selection).toEqual(expect.arrayContaining(expected));
    await w.get('input[type="checkbox"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Confirm release')!.trigger('click');
    await flushPromises();
    expect(transitionCount).toBe(1);
    expect((transitionBody as { selection: unknown[] }).selection).toHaveLength(2);
    expect((transitionBody as { selection: unknown[] }).selection).toEqual(expect.arrayContaining(expected));
  });

  it('reports a missing exact selection without sending an empty group', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    let lists = 0, reviews = 0;
    const fetcher = (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope(++lists === 1 ? [summary] : []);
      if (path === '/trus/group/review') { reviews += 1; return envelope({ group: { action: 'release', selection: [] }, omitted: [] }); }
      return typeResponse();
    }) as typeof fetch;
    vi.stubGlobal('fetch', fetcher);
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    await flushPromises();
    expect(w.text()).toContain('The selected type is no longer in the catalogue.');
    expect(reviews).toBe(0);
    expect(w.findAll('button').find(button => button.text() === 'Confirm release')!.element).toHaveProperty('disabled', true);
  });

  it('clears an operation alert on navigation and hides a failed detail alert outside its exact view', async () => {
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([b]);
      if (path.startsWith('/trus/type')) return new Response(JSON.stringify({ ok: false, error: { code: 'NOT_FOUND', message: 'B detail unavailable' } }), { status: 404 });
      return envelope([summary]);
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.findAll('tbody tr').find(row => row.text().includes('Type::B'))!.get('a').trigger('click');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toContain('B detail unavailable');
    await w.get('nav').findAll('button').find(button => button.text() === 'Needs you')!.trigger('click');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });
  it('clears the sign-in prompt when leaving the selection route', async () => {
    vi.stubGlobal('fetch', (async () => envelope([summary])) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.get('input[aria-label="Select this page"]').setValue(true);
    await w.findAll('button').find(button => button.text() === 'Review to release')!.trigger('click');
    expect(w.get('[role="alert"]').text()).toBe('Sign in to review this group');
    await w.get('nav').findAll('button').find(button => button.text() === 'Types')!.trigger('click');
    expect(w.find('[role="alert"]').exists()).toBe(false);
  });

  it('retains the signed-in identity after rejected credentials and unavailable sign-out', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'POST') return envelope(undefined, 401);
      if (init?.method === 'DELETE') return new Response('', { status: 503 });
      return envelope([summary]);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/signin');
    const w = mount(App);
    await w.get('input[autocomplete="username"]').setValue('wrong');
    await w.get('input[type="password"]').setValue('wrong');
    await w.get('form').trigger('submit');
    await flushPromises();
    expect(w.get('[role="alert"]').text()).toBe('Name or password was not accepted.');
    expect(w.get('nav').text()).toContain('one@team');
    await w.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(w.get('nav').text()).toContain('one@team');
    expect(w.get('[role="alert"]').text()).toContain('HTTP 503');
  });

  it('keeps the signed-in identity after a sign-out network failure', async () => {
    saveSession({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 });
    vi.stubGlobal('fetch', (async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') throw new TypeError('network unavailable');
      return envelope([summary]);
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.findAll('button').find(button => button.text() === 'Sign out')!.trigger('click');
    await flushPromises();
    expect(w.get('nav').text()).toContain('one@team');
    expect(w.get('[role="alert"]').text()).toBe('Cannot connect to Trus.');
  });

  it('refreshes catalogue rows after a successful sign-in', async () => {
    let signedIn = false, lists = 0;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL, init?: RequestInit) => {
      if (String(url).startsWith('/trus/types')) { lists += 1; return envelope([signedIn ? { ...summary, state: 'proposed' as const } : summary]); }
      if (String(url) === '/trus/session' && init?.method === 'POST') { signedIn = true; return envelope({ name: 'one@team', expires_at: Date.now() / 1000 + 3600 }); }
      return typeResponse();
    }) as typeof fetch);
    const w = mount(App);
    await flushPromises();
    await w.get('nav').findAll('button').find(button => button.text() === 'Sign in')!.trigger('click');
    await w.get('input[autocomplete="username"]').setValue('one');
    await w.get('input[type="password"]').setValue('password');
    await w.get('form').trigger('submit');
    await flushPromises();
    expect(lists).toBe(2);
    expect(w.text()).toContain('Ready to lock');
  });

  it('does not let a late exact detail replace a newer route', async () => {
    const late = deferred<Response>();
    const b = { ...summary, pin: { ...pin, key: { name: 'Type::B', version: '1' }, digest: 'pin-b' } };
    const c = { ...summary, pin: { ...pin, key: { name: 'Type::C', version: '1' }, digest: 'pin-c' } };
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path.startsWith('/trus/types')) return envelope([summary, b, c]);
      const name = new URL(path, 'http://test').searchParams.get('name');
      if (name === 'Type::B') return late.promise;
      return typeResponse({ ...stored, pin: name === 'Type::C' ? c.pin : summary.pin });
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/types/all');
    const w = mount(App);
    await flushPromises();
    window.history.pushState(null, '', '#/type/Type%3A%3AB/1/overview');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    window.history.pushState(null, '', '#/type/Type%3A%3AC/1/overview');
    window.dispatchEvent(new PopStateEvent('popstate'));
    await flushPromises();
    late.resolve(typeResponse({ ...stored, pin: b.pin }));
    await flushPromises();
    expect(w.get('h1').text()).toBe('Type::C · 1');
    expect(w.text()).toContain('pin-c');
    expect(w.text()).not.toContain('pin-b');
  });
});
