import type { CaseKey, CaseReport, SessionInfo, StoredType, TypeSummary } from './wire';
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
const caseId = (item: CaseKey) =>
  JSON.stringify([item.repo, item.language, item.suite, item.case_id]);
export function evidenceCases(item: StoredType) {
  const cases = new Map<string, { key: CaseKey; reports: CaseReport[] }>();
  for (const key of item.definition.required_cases) {
    cases.set(caseId(key), { key, reports: [] });
  }
  for (const report of item.reports) {
    const id = caseId(report.case);
    const found = cases.get(id);
    if (found) found.reports.push(report);
    else cases.set(id, { key: report.case, reports: [report] });
  }
  return [...cases.entries()].map(([id, value]) => ({
    id,
    ...value,
  }));
}
