import type { GroupRequest, GroupReview, SessionInfo, SignInRequest, StoredType, TrusResponse, TypeKey, TypeSummary } from './wire';

export class TrusError extends Error {
  constructor(readonly code: string, message: string) { super(message); }
}
export type Fetcher = typeof fetch;
export function createClient(fetcher: Fetcher = fetch) {
  async function request<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
    let response: Response;
    try {
      response = await fetcher(path, { method, credentials: 'same-origin', headers: body === undefined ? undefined : { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
    } catch { throw new TrusError('CONNECTION', 'Cannot connect to Trus.'); }
    let envelope: TrusResponse<T> | undefined;
    try { envelope = await response.json() as TrusResponse<T>; } catch { /* handled as unknown HTTP response */ }
    if (response.status === 401) throw new TrusError('SESSION_REQUIRED', 'Sign in again.');
    if (!response.ok) throw new TrusError(envelope && !envelope.ok ? envelope.error.code : 'HTTP_ERROR', envelope && !envelope.ok ? envelope.error.message : `Trus returned HTTP ${response.status}.`);
    if (!envelope || !envelope.ok) throw new TrusError('HTTP_ERROR', 'Trus returned an invalid response.');
    return envelope.data;
  }
  return {
    list: (version?: string) => request<TypeSummary[]>(`/trus/types${version ? `?version=${encodeURIComponent(version)}` : ''}`),
    show: (key: TypeKey) => request<StoredType>(`/trus/type?name=${encodeURIComponent(key.name)}&version=${encodeURIComponent(key.version)}`),
    review: (group: GroupRequest) => request<GroupReview>('/trus/group/review', 'POST', group),
    transition: (group: GroupRequest) => request<StoredType[]>('/trus/group', 'POST', group),
    signIn: (input: SignInRequest) => request<SessionInfo>('/trus/session', 'POST', input),
    signOut: () => request<{signed_out:boolean}>('/trus/session', 'DELETE'),
  };
}
export type ContractClient = ReturnType<typeof createClient>;
