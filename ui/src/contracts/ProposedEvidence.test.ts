import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import App from '../App.vue';
import Approval, { type ApprovalRow } from './Approval.vue';
import TypePage from './Type.vue';
import { clearSession, saveSession } from './state';
import type { GroupReview, StoredType, TypeSummary } from './wire';

const pin = { key: { name: 'Rust::Proposal', version: '2' }, digest: 'proposal-pin-2' };
const cases = [
  { repo: 'team/consumer', language: 'rust', suite: 'wire', case_id: 'passing' },
  { repo: 'team/consumer', language: 'rust', suite: 'wire', case_id: 'failing' },
  { repo: 'team/consumer', language: 'rust', suite: 'wire', case_id: 'skipped' },
  { repo: 'team/consumer', language: 'rust', suite: 'wire', case_id: 'missing' },
];
const proposed: StoredType = {
  pin, state: 'proposed', review_token: 'proposal-token', lock_id: null, evidence_digest: 'proposal-evidence',
  definition: { kind: 'record', model: 'class Proposal: pass', schema: '{"type":"object"}', renderings: {}, samples: [],
    layout: null, enum_text: null, references: [], required_cases: cases },
  schema_match: { command: 'verify', model_hash: 'model', schema_hash: 'schema', outcome: 'pass' },
  sign_offs: [], history: [], used_by: [], reports: [
    { case: cases[0]!, outcome: 'pass', command: 'cargo test passing', repo_url: 'https://example.test/team/consumer', commit: 'a'.repeat(40), artifacts: [] },
    { case: cases[1]!, outcome: 'fail', command: 'cargo test failing', repo_url: 'https://example.test/team/consumer', commit: 'b'.repeat(40), artifacts: [] },
    { case: cases[2]!, outcome: 'skip', command: 'cargo test skipped', repo_url: 'https://example.test/team/consumer', commit: 'c'.repeat(40), artifacts: [] },
  ],
};
const summary: TypeSummary = {
  pin, kind: 'record', state: 'proposed', previous: null, before: 'before', after: 'after', change: 'changed', release_blocker: null,
  review_token: proposed.review_token, released_order: null, released_at: null, passing_languages: [],
  last_change: { action: 'propose', actor: 'author@team', at: 10 },
};
const review: GroupReview = { group: { action: 'lock', selection: [{ pin, review_token: proposed.review_token }] }, omitted: [] };
const envelope = (data: unknown) => new Response(JSON.stringify({ ok: true, data }), { headers: { 'content-type': 'application/json' } });

enableAutoUnmount(afterEach);
afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); clearSession(); window.history.replaceState(null, '', '/'); });

describe('proposed evidence review', () => {
  it('shows exact-pin pass, fail, and Missing states before lock without blocking a failed report', async () => {
    const row: ApprovalRow = { current: proposed, prior: null, priorUnavailable: false };
    const type = mount(TypePage, { props: { item: proposed, summary, previous: null, open: () => {}, tab: 'evidence' } });
    expect(type.get('#evidence').text()).toContain('pass');
    expect(type.get('#evidence').text()).toContain('fail');
    expect(type.get('#evidence').text()).toContain('skip');
    expect(type.get('#evidence').text()).toContain('Missing');

    const approval = mount(Approval, { props: { review, rows: [row], acknowledged: false, ready: true, busy: false } });
    expect(approval.text()).toContain('evidence already collected for this exact pin carries through');
    expect(approval.text()).toContain('team/consumer / rust / wire / passing');
    expect(approval.text()).toContain('pass · https://example.test/team/consumer');
    expect(approval.text()).toContain('team/consumer / rust / wire / failing');
    expect(approval.text()).toContain('fail · https://example.test/team/consumer');
    expect(approval.text()).toContain('team/consumer / rust / wire / skipped');
    expect(approval.text()).toContain('skip · https://example.test/team/consumer');
    expect(approval.text()).toContain('team/consumer / rust / wire / missing');
    expect(approval.text()).toContain('Missing case report.');

    await approval.get('input[type="checkbox"]').setValue(true);
    await approval.setProps({ acknowledged: true });
    const confirm = approval.findAll('button').find(button => button.text() === 'Confirm lock')!;
    expect((confirm.element as HTMLButtonElement).disabled).toBe(false);
    await confirm.trigger('click');
    expect(approval.emitted('confirm')).toEqual([[]]);

    const replacementPin = { ...pin, digest: 'replacement-pin' };
    const replacement = { ...proposed, pin: replacementPin, review_token: 'replacement-token', reports: [] };
    await type.setProps({ item: replacement, summary: { ...summary, pin: replacementPin, review_token: replacement.review_token } });
    expect(type.get('#evidence').text()).toContain('Missing');
    expect(type.text()).not.toContain('cargo test passing');
    expect(type.text()).not.toContain('cargo test failing');
    expect(type.text()).not.toContain('cargo test skipped');
  });

  it('clears visible reports in the same refresh when a human rejects the proposal to Draft', async () => {
    saveSession({ name: 'reviewer@team', expires_at: Date.now() / 1000 + 3600 });
    let currentSummary = summary;
    let currentType = proposed;
    vi.stubGlobal('fetch', (async (url: RequestInfo | URL) => {
      const path = String(url);
      if (path === '/trus/types') return envelope([currentSummary]);
      if (path.startsWith('/trus/type?')) return envelope(currentType);
      if (path === '/trus/types/reject') {
        currentSummary = { ...summary, state: 'draft', review_token: 'draft-token' };
        currentType = { ...proposed, state: 'draft', review_token: 'draft-token', reports: [], sign_offs: [] };
        return envelope(currentType);
      }
      throw new Error(`Unexpected request: ${path}`);
    }) as typeof fetch);
    window.history.replaceState(null, '', '#/type/Rust%3A%3AProposal/2/evidence');
    const view = mount(App);
    await flushPromises();
    expect(view.get('#evidence').text()).toContain('pass');
    expect(view.get('#evidence').text()).toContain('fail');

    await view.findAll('.page-tab').find(tab => tab.text().startsWith('History'))!.trigger('click');
    await view.get('#discussion-draft').setValue('Please revise the proposal.');
    await view.findAll('button').find(button => button.text() === 'Reject proposal')!.trigger('click');
    await flushPromises();

    expect(view.text()).toContain('Status: draft');
    await view.findAll('.page-tab').find(tab => tab.text().startsWith('Evidence'))!.trigger('click');
    expect(view.text()).toContain('Missing');
    expect(view.text()).not.toContain('cargo test passing');
    expect(view.text()).not.toContain('cargo test failing');
  });
});
