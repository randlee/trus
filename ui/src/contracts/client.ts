import type { CommentRequest, ErrorCode, GroupRequest, GroupReview, RejectRequest, SessionInfo, SignInRequest, StoredType, TypeKey, TypeSummary } from './wire';
import type { ActivityCursor, ActivityPage } from './historyWire';

const errorCodes = {
  INPUT_INVALID: true, NOT_FOUND: true, PIN_MISMATCH: true, STATE_CONFLICT: true,
  EVIDENCE_REQUIRED: true, DEPENDENCY_UNRELEASED: true, SESSION_REQUIRED: true, UNAVAILABLE: true,
} satisfies Record<ErrorCode, true>;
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
    let envelope: { ok?: unknown; data: T; error?: { code?: unknown; message?: unknown } } | undefined;
    try { envelope = await response.json(); } catch { /* handled as unknown HTTP response */ }
    if (response.ok && envelope?.ok === true && 'data' in envelope) return envelope.data;
    const fault = envelope?.ok === false && typeof envelope.error === 'object' ? envelope.error : undefined;
    const code = fault?.code === 'INPUT.INVALID' ? 'INPUT_INVALID' : fault?.code;
    if (typeof code === 'string' && Object.hasOwn(errorCodes, code) && typeof fault?.message === 'string') {
      throw new TrusError(code, fault.message);
    }
    throw new TrusError('UNAVAILABLE', `Trus returned ${response.status ? `HTTP ${response.status}` : 'an invalid response'}.`);
  }
  return {
    list: () => request<TypeSummary[]>('/trus/types'),
    show: (key: TypeKey) => request<StoredType>(`/trus/type?name=${encodeURIComponent(key.name)}&version=${encodeURIComponent(key.version)}`),
    review: (group: GroupRequest) => request<GroupReview>('/trus/group/review', 'POST', group),
    transition: (group: GroupRequest) => request<StoredType[]>('/trus/group', 'POST', group),
    comment: (input: CommentRequest) => request<TypeKey>('/trus/types/comment', 'POST', input),
    reject: (input: RejectRequest) => request<StoredType>('/trus/types/reject', 'POST', input),
    loadHistory: (before?: ActivityCursor, limit = 50) => {
      const query = new URLSearchParams({ limit: String(limit) });
      if (before !== undefined) query.set('before', before);
      return request<ActivityPage>(`/trus/history?${query}`);
    },
    signIn: (input: SignInRequest) => request<SessionInfo>('/trus/session', 'POST', input),
    signOut: () => request<{signed_out:boolean}>('/trus/session', 'DELETE'),
  };
}
