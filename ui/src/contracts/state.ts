import type { SessionInfo, TypeSummary } from './wire';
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
