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
      row('Draft', '1', 'draft'), row('Done', '1', 'released'),
    ];
    const wrapper = mountPage(rows, filters({ version: '1' }));
    const tabs = wrapper.findAll('nav a').map(a => a.text());
    expect(tabs).toEqual(['Needs you 1', 'Needs evidence 1', 'Draft 1', 'Released 1', 'All 4']);
    expect(wrapper.text()).toContain('QA missing');
    expect(wrapper.text()).toContain('Ready to lock');
    expect(wrapper.text()).toContain('Needs evidence');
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
    expect(wrapper.text()).toContain('Release #4');
    expect(wrapper.text()).toContain('release by reviewer');
    expect(wrapper.get('.change-col').text()).not.toContain('field');
    const link = wrapper.findAll('a').find(a => a.text() === 'Definition changed since 0.1')!;
    expect(link.attributes('href')).toBe('#/type/Alpha/0.2/changes');
    await link.trigger('click');
    expect(wrapper.emitted('open')?.[0]).toEqual([{ name: 'Alpha', version: '0.2' }, 'changes']);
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
    expect(wrapper.emitted('filters')?.at(-1)?.[0]).toEqual(filters());
    await wrapper.setProps({ filters: filters({ query: 'Type0' }) });
    expect(wrapper.emitted('selected')?.at(-1)).toEqual([[]]);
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
