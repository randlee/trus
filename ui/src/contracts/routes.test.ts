import { describe, expect, it } from 'vitest';
import { formatRoute, parseRoute, type CatalogueTab, type TypeTab } from './routes';
describe('route codec', () => {
  it('round trips every catalogue tab and exact controls', () => {
    const tabs: CatalogueTab[] = ['needs-you', 'needs-evidence', 'draft', 'released', 'all'];
    for (const tab of tabs) {
      const route = { kind: 'catalogue' as const, tab, query: 'a & b/λ', version: '0.2-rc+1', page: 17 };
      expect(parseRoute(formatRoute(route))).toEqual(route);
    }
    expect(parseRoute('#/types')).toEqual({ kind: 'catalogue', tab: 'needs-you', query: '', version: '', page: 1 });
  });
  it('round trips every type tab and key labels', () => {
    const tabs: TypeTab[] = ['overview', 'changes', 'code', 'evidence', 'history'];
    for (const tab of tabs) {
      const route = { kind: 'type' as const, key: { name: 'trus::Pin', version: '0.2:rc' }, tab };
      expect(parseRoute(formatRoute(route))).toEqual(route);
    }
    const code = { kind: 'type' as const, key: { name: 'Type.Name', version: '1.0' }, tab: 'code' as const, language: 'rust+wasm' };
    expect(parseRoute(formatRoute(code))).toEqual(code);
  });
  it('round trips global History and exact historical target pins', () => {
    const digest = 'a'.repeat(64);
    const target = { kind: 'type' as const, key: { name: 'trus::Pin', version: '2' }, tab: 'overview' as const, expectedDigest: digest };
    expect(parseRoute('#/history')).toEqual({ kind: 'history' });
    expect(parseRoute(formatRoute(target))).toEqual(target);
    expect(parseRoute('#/type/trus%3A%3APin/2/overview?digest=not-a-digest')).toBeNull();
    expect(parseRoute('#/type/trus%3A%3APin/2/overview?digest=' + digest + '&digest=' + digest)).toBeNull();
  });
  it('rejects malformed escapes, keys, tabs, and pages', () => {
    for (const hash of ['#/type/%/1/overview', '#/type/a%2Fb/1/overview', '#/type/a/1/code/', '#/type/a/1/overview/rust', '#/types/nope', '#/types/all?page=0', '#/types/all?page=01', '#/types/all?q=%', '#/types/all?q=x&q=y']) expect(parseRoute(hash)).toBeNull();
  });
  it('keeps direct approval and sign-in routes', () => {
    expect(parseRoute('#/approve/unlock')).toEqual({ kind: 'approval', action: 'unlock' });
    expect(parseRoute('#/signin')).toEqual({ kind: 'signin' });
    expect(parseRoute('#/approve/nope')).toBeNull();
  });
});
