import type { CaseKey, SessionInfo, StoredType, TypeSummary } from './wire';
const key = 'trus-session';
export function readSession(storage: Storage = sessionStorage): SessionInfo | undefined {
  const raw = storage.getItem(key); if (!raw) return;
  try { const value = JSON.parse(raw) as SessionInfo; if (value.expires_at <= Date.now() / 1000) { storage.removeItem(key); return; } return value; }
  catch { storage.removeItem(key); return; }
}
export function saveSession(value: SessionInfo, storage: Storage = sessionStorage) { storage.setItem(key, JSON.stringify(value)); }
export function clearSession(storage: Storage = sessionStorage) { storage.removeItem(key); }
export function displayStatus(item: TypeSummary) {
  return item.state === 'locked' ? (item.release_blocker ? 'locked' : 'ready') : item.state;
}
export function readable(at: number | undefined, missing = '—') {
  return at === undefined ? missing : new Date(at * 1000).toLocaleString('en-US', { timeZone: 'UTC', timeZoneName: 'short' });
}
const caseId = (item: CaseKey) =>
  JSON.stringify([item.repo, item.language, item.suite, item.case_id]);
export function evidenceCases(item: StoredType) {
  const required = item.definition.required_cases;
  return [
    ...required.map(key => ({ id: caseId(key), key, report: item.reports.find(report => caseId(report.case) === caseId(key)) })),
    ...item.reports.filter(report => !required.some(key => caseId(report.case) === caseId(key)))
      .map(report => ({ id: caseId(report.case), key: report.case, report })),
  ];
}
