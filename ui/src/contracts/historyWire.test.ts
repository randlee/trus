import { expect, it } from 'vitest';
import fixture from '../../test/history-wire.json';
import type { HistoryWireFixture } from './historyWire';

it('preserves the shared history wire fixture without rounding event IDs', () => {
  const wire = fixture as HistoryWireFixture;
  const [release, report] = wire.response.data.events;
  expect(BigInt(release.id) - BigInt(report.id)).toBe(1n);
  expect(wire.response.data.next_before).toBe(report.id);
  expect(release.targets.map(target => target.available)).toEqual([false, true]);
  expect(report.actor).toBeNull();
  expect(report.outcome).toBe('pass');
});
