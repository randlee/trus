import { describe, expect, it } from 'vitest';
import { createClient, TrusError } from './client';

function clientWith(payload: unknown, status = 200) {
  return createClient(async () => new Response(JSON.stringify(payload), { status }));
}

describe('browser response decoder', () => {
  it('a missing error object yields typed UNAVAILABLE', async () => {
    await expect(clientWith({ ok: false }, 502).list()).rejects.toBeInstanceOf(TrusError);
    await expect(clientWith({ ok: false }, 502).list()).rejects.toMatchObject({
      code: 'UNAVAILABLE', message: 'Trus returned HTTP 502.',
    });
  });

  it.each([
    {},
    { ok: 'true', data: [] },
    { ok: true },
    { ok: false, error: 'invalid' },
    { ok: false, error: { code: 'NOT_FOUND', message: 123 } },
  ])('rejects a malformed response object %#', async (payload) => {
    await expect(clientWith(payload).list()).rejects.toMatchObject({
      code: 'UNAVAILABLE', message: 'Trus returned HTTP 200.',
    });
  });

  it('unknown code drops its diagnostic', async () => {
    for (const [code, status] of [['FOREIGN_CODE', 500], ['FOREIGN_CODE', 401], ['toString', 500]] as const) {
      const client = clientWith({ ok: false, error: { code, message: 'internal debug detail' } }, status);
      await expect(client.list()).rejects.toMatchObject({
        code: 'UNAVAILABLE', message: `Trus returned HTTP ${status}.`,
      });
    }
  });

  it('recognized 401 keeps its typed server message', async () => {
    const client = clientWith({
      ok: false, error: { code: 'SESSION_REQUIRED', message: 'This session has expired.' },
    }, 401);
    await expect(client.list()).rejects.toMatchObject({
      code: 'SESSION_REQUIRED', message: 'This session has expired.',
    });
  });

  it('legacy INPUT.INVALID is normalized', async () => {
    const client = clientWith({
      ok: false, error: { code: 'INPUT.INVALID', message: 'Invalid version.' },
    }, 400);
    await expect(client.list()).rejects.toMatchObject({
      code: 'INPUT_INVALID', message: 'Invalid version.',
    });
  });

  it('valid success decodes as before', async () => {
    await expect(clientWith({ ok: true, data: [] }).list()).resolves.toEqual([]);
  });
});
