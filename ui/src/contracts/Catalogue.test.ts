import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import Catalogue from './Catalogue.vue';
import type { Route } from './routes';
import type { Pin, TypeSummary } from './wire';

type Filters = Extract<Route, { kind: 'catalogue' }>;
const filters = (overrides: Partial<Filters> = {}): Filters => ({ kind: 'catalogue', tab: 'all', query: '', version: '', page: 1, ...overrides });
function row(name: string, version: string, state: TypeSummary['state'], extra: Partial<TypeSummary> = {}): TypeSummary {
  return { pin: { key: { name, version }, digest: `${name}-${version}` }, kind: 'struct', state,
    previous: null, before: null, after: 'struct: item', change: 'added', release_blocker: null,
    review_token: 'token', released_order: null, released_at: null, passing_languages: [], last_change: null, field_names: [], ...extra };
}
const mountPage = (rows: TypeSummary[], filter = filters(), selected: Pin[] = [], stale = false) =>
  mount(Catalogue, { props: { rows, filters: filter, selected, stale } });
const button = (wrapper: ReturnType<typeof mountPage>, text: string) => wrapper.findAll('button').find(item => item.text() === text)!;

describe('catalogue', () => {
  it('counts mixed statuses after literal name, nested field and exact version filters', async () => {
    const rows = [
      row('Alpha', '1', 'proposed', { field_names: ['deep.name'] }),
      row('Alpha', '2', 'locked', { field_names: ['other'] }),
      row('Blocked', '1', 'locked', { release_blocker: { code: 'EVIDENCE_REQUIRED', key: { name: 'Blocked', version: '1' }, reason: 'QA missing' } }),
      row('Waiting', '1', 'locked', { release_blocker: { code: 'DEPENDENCY_UNRELEASED', key: { name: 'Base', version: '1' }, reason: 'Base 1 is not released' } }),
      row('Draft', '1', 'draft'), row('Done', '1', 'released'),
    ];
    const wrapper = mountPage(rows, filters({ version: '1' }));
    const tabs = wrapper.findAll('nav a').map(a => a.text());
    expect(tabs).toEqual(['Needs you 1', 'Needs evidence 1', 'Draft 1', 'Released 1', 'All 5']);
    expect(wrapper.text()).toContain('Ready to lock');
    expect(wrapper.text()).toContain('QA missing');
    const waiting = wrapper.findAll('tbody tr').find(entry => entry.get('a.catalogue-type').text() === 'Waiting')!;
    expect(waiting.get('.status-col').text()).toBe('Locked');
    expect(waiting.get('.next-col').text()).toContain('Base 1 is not released');
    await wrapper.setProps({ filters: filters({ version: '1', tab: 'needs-evidence' }) });
    expect(wrapper.findAll('tbody tr')).toHaveLength(1);
    expect(wrapper.get('tbody').text()).toContain('Blocked');
    expect(wrapper.get('tbody .status-col').text()).toBe('Needs evidence');
    expect(wrapper.get('tbody').text()).not.toContain('Waiting');
    await wrapper.setProps({ filters: filters({ version: '1', query: 'DEEP.' }) });
    expect(wrapper.findAll('tbody tr')).toHaveLength(1);
    expect(wrapper.text()).toContain('Alpha');
    expect(wrapper.findAll('nav a').map(a => a.text())).toEqual(['Needs you 1', 'Needs evidence 0', 'Draft 0', 'Released 0', 'All 1']);
    await wrapper.setProps({ filters: filters({ query: 'deepX' }) });
    expect(wrapper.text()).toContain('No types match');
  });

  it('renders exact version metadata and opens individual changes', async () => {
    const previous = { key: { name: 'Alpha', version: '0.1' }, digest: 'old' };
    const item = row('Alpha', '0.2', 'released', { previous, change: 'changed', before: 'old', after: 'new', field_names: ['field'], released_order: 4, released_at: 1, last_change: { action: 'release', actor: 'reviewer', at: 2 } });
    const wrapper = mountPage([item, row('Alpha', '0.1', 'draft')]);
    expect(wrapper.text()).toContain('Definition changed since 0.1');
    expect(wrapper.text()).toContain('No released predecessor');
    expect(wrapper.text()).toContain('Release #4');
    expect(wrapper.text()).toContain('release by reviewer');
    expect(wrapper.get('.change-col').text()).not.toContain('field');
    const link = wrapper.findAll('a').find(a => a.text() === 'Definition changed since 0.1')!;
    expect(link.attributes('href')).toBe('#/type/Alpha/0.2/changes');
    await link.trigger('click');
    expect(wrapper.emitted('open')?.[0]).toEqual([{ name: 'Alpha', version: '0.2' }, 'changes']);
  });

  it('shows only an exact current-pin rejection in status and its reason', async () => {
    const rejectedPin = row('Rejected', '1', 'draft').pin;
    const reason = 'Schema is unsafe;\nrevise it.';
    const rejection = { sequence: 1, pin: rejectedPin, kind: 'rejected' as const, author: { name: 'Reviewer', attribution: 'session' as const }, text: reason, at: 10 };
    const current = row('Rejected', '1', 'draft', { current_rejection: rejection });
    const older = row('Rejected', '2', 'draft', { current_rejection: rejection });
    const wrapper = mountPage([current, older]);
    const compactReason = wrapper.findAll('tbody .status-col')[0]!.get('.discussion-note');
    expect(compactReason.element.textContent).toBe(reason);
    expect(compactReason.classes()).toContain('discussion-note');
    expect(wrapper.findAll('tbody .status-col')[1]!.text()).not.toContain('Rejected');
    await wrapper.setProps({ rows: [{ ...current, current_rejection: null }, older] });
    expect(wrapper.findAll('tbody .status-col')[0]!.text()).toBe('Draft');
  });

  it('retains exact off-page pins, clears on filter changes, and clamps after refresh', async () => {
    const rows = Array.from({ length: 51 }, (_, i) => row(`Type${String(i).padStart(2, '0')}`, '1', 'proposed'));
    const wrapper = mountPage(rows);
    expect(wrapper.text()).toContain('1–50 of 51');
    await wrapper.get('input[aria-label="Select this page"]').setValue(true);
    const first = wrapper.emitted('selected')?.at(-1)?.[0] as Pin[];
    expect(first).toHaveLength(50);
    await wrapper.setProps({ selected: first });
    await wrapper.setProps({ filters: filters({ page: 2 }) });
    expect(wrapper.emitted('selected')).toHaveLength(1);
    expect(wrapper.text()).toContain('51–51 of 51');
    await wrapper.get('input[aria-label="Select this page"]').setValue(true);
    const both = wrapper.emitted('selected')?.at(-1)?.[0] as Pin[];
    expect(both).toHaveLength(51);
    expect(both[0]).toEqual(first[0]);
    await wrapper.setProps({ selected: both });
    await wrapper.get('input[aria-label="Select this page"]').setValue(false);
    expect(wrapper.emitted('selected')?.at(-1)).toEqual([first]);
    await wrapper.setProps({ selected: both, rows: rows.slice(0, 50) });
    expect(wrapper.emitted('filters')).toBeUndefined();
    expect(wrapper.text()).toContain('Page 1 of 1');
    expect(button(wrapper, 'Previous').attributes('disabled')).toBeDefined();
    expect(button(wrapper, 'Next').attributes('disabled')).toBeDefined();
    await wrapper.setProps({ filters: filters({ query: 'Type0' }) });
    expect(wrapper.emitted('selected')?.at(-1)).toEqual([[]]);
  });

  it('preserves the requested page while rows load and navigates from the rendered page', async () => {
    const rows = Array.from({ length: 51 }, (_, i) => row(`Type${String(i).padStart(2, '0')}`, '1', 'proposed'));
    const wrapper = mountPage([], filters({ page: 2 }));
    expect(wrapper.emitted('filters')).toBeUndefined();
    await wrapper.setProps({ rows });
    expect(wrapper.get('tbody').text()).toContain('Type50');
    expect(wrapper.text()).toContain('Page 2 of 2');
    expect(wrapper.emitted('filters')).toBeUndefined();
    await wrapper.setProps({ filters: filters({ page: 8 }) });
    expect(wrapper.text()).toContain('Page 2 of 2');
    expect(wrapper.emitted('filters')).toBeUndefined();
    await button(wrapper, 'Previous').trigger('click');
    expect(wrapper.emitted('filters')).toEqual([[filters()]]);
  });

  it('shows changed or missing selections and blocks stale review without replacing pins', async () => {
    const item = row('Alpha', '1', 'proposed');
    const wrapper = mountPage([item], filters(), [item.pin]);
    expect(button(wrapper, 'Review to lock').attributes('disabled')).toBeUndefined();
    await wrapper.setProps({ stale: true });
    expect(button(wrapper, 'Review to lock').attributes('disabled')).toBeDefined();
    await wrapper.setProps({ stale: false, rows: [{ ...item, pin: { ...item.pin, digest: 'new' } }] });
    expect(wrapper.get('[role="alert"]').text()).toContain('Alpha 1');
    expect(wrapper.get('input[aria-label="Select Alpha 1"]').element).toHaveProperty('checked', false);
    expect(wrapper.emitted('selected')).toBeUndefined();
    await wrapper.setProps({ rows: [] });
    expect(wrapper.get('[role="alert"]').text()).toContain('Alpha 1');
  });

  it('hides the fixed selection bar until exact pins are selected', async () => {
    const item = row('Alpha', '1', 'proposed');
    const wrapper = mountPage([item]);
    expect(wrapper.find('.page-actionbar').exists()).toBe(false);
    await wrapper.get('input[aria-label="Select Alpha 1"]').setValue(true);
    await wrapper.setProps({ selected: [item.pin] });
    expect(wrapper.find('.page-actionbar').exists()).toBe(true);
    expect(wrapper.get('.page-actionbar').text()).toContain('Review to lock');
  });
});
