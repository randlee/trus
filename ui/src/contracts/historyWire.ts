import type { Digest, DiscussionEntry, Fault, Outcome, TypeKey } from './wire';

export type ActivityCursor = string;
export type ActivityAction =
  | 'add' | 'replace' | 'drop' | 'first_review' | 'propose' | 'qa' | 'comment'
  | 'reject' | 'withdraw' | 'report' | 'lock' | 'unlock' | 'release';
export type ActivityActor = { name: string; attribution: DiscussionEntry['author']['attribution'] };
export type ActivityTarget = { key: TypeKey; digest: Digest | null; available: boolean };
export type ActivityEvent = {
  id: ActivityCursor;
  at: number;
  action: ActivityAction;
  outcome: Outcome | null;
  actor: ActivityActor | null;
  repository: string | null;
  targets: ActivityTarget[];
};
export type ActivityPage = { events: ActivityEvent[]; next_before: ActivityCursor | null };
export type ActivitySuccess = { ok: true; data: ActivityPage };
export type ActivityFault = { ok: false; error: Fault };
export type LoadHistory = (before?: ActivityCursor, limit?: number) => Promise<ActivityPage>;

export type HistoryWireFixture = {
  request: { before?: ActivityCursor; limit?: number };
  response: ActivitySuccess;
  fault: ActivityFault;
};
