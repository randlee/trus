import type { ErrorCode, GroupRequest, GroupReview, SessionInfo, SignInRequest, StoredType, TrusResponse, TypeKey, TypeSummary } from './wire';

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
    const code: string = envelope && !envelope.ok ? envelope.error.code : '';
    const normalized = code === 'INPUT.INVALID' ? 'INPUT_INVALID' : ['INPUT_INVALID', 'NOT_FOUND', 'PIN_MISMATCH', 'STATE_CONFLICT', 'EVIDENCE_REQUIRED', 'DEPENDENCY_UNRELEASED', 'SESSION_REQUIRED', 'UNAVAILABLE'].includes(code) ? code as ErrorCode : 'UNAVAILABLE';
    if (!response.ok || !envelope || !envelope.ok) throw new TrusError(normalized, envelope && !envelope.ok ? envelope.error.message : `Trus returned ${response.status ? `HTTP ${response.status}` : 'an invalid response'}.`);
    return envelope.data;
  }
  return {
    list: () => request<TypeSummary[]>('/trus/types'),
    show: (key: TypeKey) => request<StoredType>(`/trus/type?name=${encodeURIComponent(key.name)}&version=${encodeURIComponent(key.version)}`),
    review: (group: GroupRequest) => request<GroupReview>('/trus/group/review', 'POST', group),
    transition: (group: GroupRequest) => request<StoredType[]>('/trus/group', 'POST', group),
    signIn: (input: SignInRequest) => request<SessionInfo>('/trus/session', 'POST', input),
    signOut: () => request<{signed_out:boolean}>('/trus/session', 'DELETE'),
  };
}
