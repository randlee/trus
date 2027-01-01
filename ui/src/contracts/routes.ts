import type { Action, TypeKey } from './wire';
export type CatalogueTab = 'needs-you' | 'needs-evidence' | 'draft' | 'released' | 'all';
export type TypeTab = 'overview' | 'changes' | 'code' | 'evidence' | 'history';
export type Route =
  | { kind: 'catalogue'; tab: CatalogueTab; query: string; version: string; page: number }
  | { kind: 'type'; key: TypeKey; tab: TypeTab; language?: string; expectedDigest?: string }
  | { kind: 'history' }
  | { kind: 'approval'; action: Action }
  | { kind: 'signin' };

const catalogueTabs: CatalogueTab[] = ['needs-you', 'needs-evidence', 'draft', 'released', 'all'];
const typeTabs: TypeTab[] = ['overview', 'changes', 'code', 'evidence', 'history'];
const actions: Action[] = ['lock', 'unlock', 'release'];
const keyPart = /^[A-Za-z0-9._:-]{1,64}$/;
function decode(value: string): string | null {
  try { return decodeURIComponent(value.replace(/\+/g, ' ')); } catch { return null; }
}
function validKey(value: unknown): value is string {
  return typeof value === 'string' && keyPart.test(value);
}
export function parseRoute(hash: string): Route | null {
  const raw = hash.startsWith('#') ? hash.slice(1) : hash;
  const q = raw.indexOf('?');
  const path = q < 0 ? raw : raw.slice(0, q);
  const query = q < 0 ? '' : raw.slice(q + 1);
  const parts = path.split('/');
  if (parts[0] !== '') return null;
  if (parts[1] === 'signin' && parts.length === 2 && !query) return { kind: 'signin' };
  if (parts[1] === 'history' && parts.length === 2 && !query) return { kind: 'history' };
  if (parts[1] === 'approve' && parts.length === 3 && !query && actions.includes(parts[2] as Action)) {
    return { kind: 'approval', action: parts[2] as Action };
  }
  if (parts[1] === 'types' && parts.length <= 3) {
    const tab = parts[2] ? decode(parts[2]) : 'needs-you';
    if (!tab || !catalogueTabs.includes(tab as CatalogueTab)) return null;
    let values: Record<string, string> = {};
    if (query) {
      for (const pair of query.split('&')) {
        const [rawKey, ...rest] = pair.split('=');
        const key = decode(rawKey ?? ''), value = decode(rest.join('='));
        if (!key || value === null || !['q', 'version', 'page'].includes(key) || key in values) return null;
        values[key] = value;
      }
    }
    const page = values.page === undefined ? 1 : Number(values.page);
    if (!Number.isSafeInteger(page) || page < 1 || (values.page !== undefined && !/^[1-9]\d*$/.test(values.page))) return null;
    return { kind: 'catalogue', tab: tab as CatalogueTab, query: values.q ?? '', version: values.version ?? '', page };
  }
  if (parts[1] === 'type' && (parts.length === 5 || parts.length === 6)) {
    const name = decode(parts[2] ?? ''), version = decode(parts[3] ?? ''), tab = decode(parts[4] ?? '');
    const language = parts.length === 6 ? decode(parts[5] ?? '') : undefined;
    if (!name || !version || !validKey(name) || !validKey(version) || !tab || !typeTabs.includes(tab as TypeTab)) return null;
    const params = new URLSearchParams(query);
    const expectedDigest = params.get('digest') ?? undefined;
    if ([...params.keys()].some(key => key !== 'digest') || params.getAll('digest').length > 1 ||
      (expectedDigest !== undefined && !/^[a-f0-9]{64}$/.test(expectedDigest))) return null;
    if (parts.length === 6) {
      if (!language || tab !== 'code') return null;
      return { kind: 'type', key: { name, version }, tab: tab as TypeTab, language, expectedDigest };
    }
    return { kind: 'type', key: { name, version }, tab: tab as TypeTab, expectedDigest };
  }
  return null;
}

export function formatRoute(route: Route): string {
  if (route.kind === 'signin') return '#/signin';
  if (route.kind === 'history') return '#/history';
  if (route.kind === 'approval') {
    if (!actions.includes(route.action)) throw new TypeError('Invalid approval action');
    return `#/approve/${route.action}`;
  }
  if (route.kind === 'catalogue') {
    if (!catalogueTabs.includes(route.tab) || !Number.isSafeInteger(route.page) || route.page < 1) throw new TypeError('Invalid catalogue route');
    const params = new URLSearchParams();
    if (route.query) params.set('q', route.query);
    if (route.version) params.set('version', route.version);
    if (route.page !== 1) params.set('page', String(route.page));
    const suffix = params.toString();
    return `#/types/${route.tab}${suffix ? `?${suffix}` : ''}`;
  }
  if (!validKey(route.key.name) || !validKey(route.key.version) || !typeTabs.includes(route.tab) || (route.language !== undefined && (!route.language || route.tab !== 'code')) ||
    (route.expectedDigest !== undefined && !/^[a-f0-9]{64}$/.test(route.expectedDigest))) throw new TypeError('Invalid type route');
  const base = `#/type/${encodeURIComponent(route.key.name)}/${encodeURIComponent(route.key.version)}/${route.tab}`;
  const path = route.language === undefined ? base : `${base}/${encodeURIComponent(route.language)}`;
  return route.expectedDigest === undefined ? path : `${path}?digest=${route.expectedDigest}`;
}
