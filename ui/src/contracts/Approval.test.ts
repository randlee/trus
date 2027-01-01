import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import Approval, { type ApprovalProps, type ApprovalRow } from './Approval.vue';
import type { GroupReview, StoredType } from './wire';

const pin = (name: string, version = '2') => ({ key: { name, version }, digest: `${name}-pin-${version}` });
const artifact = { path: 'target/exact-report.json', digest: 'b'.repeat(64) };
const commit = 'a'.repeat(40);
const caseKey = { repo: 'team/consumer', language: 'rust', suite: 'wire', case_id: 'exact' };
const stored = (name: string, version = '2', maximum = 9): StoredType => ({
  pin: pin(name, version), review_token: `${name}-token`, lock_id: `${name}-lock`, evidence_digest: `${name}-evidence`, state: 'locked',
  definition: {
    kind: 'record', model: 'submitted model', renderings: {}, samples: [], references: [],
    schema: JSON.stringify({ type: 'object', properties: { count: { type: 'integer', maximum } } }),
    required_cases: [caseKey],
  },
  schema_match: { command: 'verify', model_hash: 'model', schema_hash: 'schema', outcome: 'pass' },
  sign_offs: [
    { stage: 'first', reviewer: 'author@team', notes: 'first notes', outcome: 'pass', at: 10 },
    { stage: 'qa', reviewer: 'qa@team', notes: 'checked exact artifact', outcome: 'pass', at: 20, evidence_digest: `${name}-evidence` },
  ],
  reports: [{ case: caseKey, outcome: 'pass', command: 'cargo test exact',
    repo_url: 'https://example.test/team/consumer', commit, artifacts: [artifact] }],
  history: [], used_by: [],
});
const sample = (id: string, input: string, expected: string, valid = true) => ({ id, input, expected, valid, source: `${id}.json` });
const withSamples = (item: StoredType, samples: StoredType['definition']['samples']): StoredType => ({ ...item, definition: { ...item.definition, samples } });
const current = stored('First');
const base = stored('Second', '2', 12);
const second = { ...base, definition: { ...base.definition, required_cases: [caseKey, { ...caseKey, case_id: 'missing' }] } };
const rows: ApprovalRow[] = [
  { current, prior: stored('First', '1', 3), priorUnavailable: false },
  { current: second, prior: stored('Second', '1', 5), priorUnavailable: false },
];
const review: GroupReview = { group: {
  action: 'release', selection: [current, second].map(({ pin, review_token }) => ({ pin, review_token })),
}, omitted: [{ key: pin('Excluded').key, code: 'EVIDENCE_REQUIRED', reason: 'Missing required QA evidence' }] };
const page = (overrides: Partial<ApprovalProps> = {}) =>
  mount(Approval, { props: { review, rows, acknowledged: false, ready: true, busy: false, ...overrides } });
const confirm = (view: ReturnType<typeof page>) => view.findAll('button').find(button => button.text().startsWith('Confirm'))!;

describe('group approval', () => {
  it('shows ordered previous and current examples for a sample-only change', () => {
    const prior = withSamples(stored('First', '1'), [sample('removed', 'old input', 'old expected'), sample('same', 'stable input', 'old expected')]), after = withSamples(current, [sample('same', 'stable input', 'new expected', false), sample('added', 'new input', 'new expected')]);
    const card = page({ rows: [{ current: after, prior, priorUnavailable: false }, rows[1]!] }).findAll('article')[0]!;
    expect(card.get('[aria-label="Sample comparison"] [role="status"]').text()).toBe('Only examples changed; projected fields are unchanged.');
    const currentExamples = card.get('[aria-label="Current samples"]'), previousExamples = card.get('[aria-label="Previous samples"]');
    expect([currentExamples, previousExamples].map(samples => samples.findAll('article h5').map(heading => heading.text()))).toEqual([['same', 'added'], ['removed', 'same']]);
    expect(currentExamples.findAll('pre').map(block => block.element.textContent)).toEqual(['stable input', 'new expected', 'new input', 'new expected']);
    expect(previousExamples.findAll('pre').map(block => block.element.textContent)).toEqual(['old input', 'old expected', 'stable input', 'old expected']);
    expect([currentExamples.get('article').text(), previousExamples.get('article').text()]).toEqual(expect.arrayContaining([expect.stringContaining('Source: same.json · Valid: false'), expect.stringContaining('Source: removed.json · Valid: true')]));
  });

  it.each(['unchanged', 'kind', 'references', 'required_cases'] as const)(
    'does not claim examples-only for %s', change => {
      const original = [sample('before', 'old input', 'old output')];
      const prior = withSamples(stored('First', '1'), original);
      const after = withSamples(current, change === 'unchanged' ? original : [sample('after', 'new input', 'new output')]);
      if (change === 'kind') after.definition.kind = 'enum';
      if (change === 'references') after.definition.references = [{ name: 'Dependency', version: '1' }];
      if (change === 'required_cases') after.definition.required_cases = [{ ...caseKey, case_id: 'different' }];
      const card = page({ rows: [{ current: after, prior, priorUnavailable: false }, rows[1]!] }).findAll('article')[0]!;
      expect(card.get('[aria-label="Sample comparison"]').text()).not.toContain('Only examples changed');
    },
  );

  it('shows current examples and reports an unavailable prior without inventing samples', () => {
    const after = withSamples(current, [sample('current', 'same input', 'same output')]), card = page({ rows: [{ current: after, prior: null, priorUnavailable: true }, rows[1]!] }).findAll('article')[0]!;
    expect(card.text()).toContain('Previous version unavailable.');
    expect([card.get('[aria-label="Current samples"] pre').element.textContent, card.find('[aria-label="Previous samples"]').exists()]).toEqual(['same input', false]);
  });

  it('does not claim examples-only when a supplied prior is unavailable', () => {
    const prior = withSamples(stored('First', '1'), [sample('before', 'old', 'old')]);
    const after = withSamples(current, [sample('after', 'new', 'new')]);
    const card = page({ rows: [{ current: after, prior, priorUnavailable: true }, rows[1]!] }).findAll('article')[0]!;
    expect(card.text()).toContain('Previous version unavailable.');
    expect(card.text()).not.toContain('Only examples changed');
  });

  it('shows both exact selected pins, field changes, exclusions, and evidence', () => {
    const supplemental = { ...current.reports[0]!, case: { ...caseKey, case_id: 'supplemental' } };
    const view = page({ rows: [rows[1]!, { ...rows[0]!, current: { ...current, reports: [...current.reports, supplemental] } }] });
    const included = view.findAll('article');
    expect(included.map(row => row.get('h2').text())).toEqual(['First · 2', 'Second · 2']);
    expect(view.get('h1').text()).toBe('Release 2 types?');
    expect(included[0]!.get('[aria-label="Field changes"] tbody').findAll('th, td').map(cell => cell.text())).toEqual([
      'count', 'changed', 'integer · optional · {"maximum":3}', 'integer · optional · {"maximum":9}',
    ]);
    for (const fact of ['First-pin-2', 'Compared with 1', '1/1 required cases passed', '1/1 QA sign-offs passed', 'team/consumer / rust / wire / exact',
      commit, 'cargo test exact', artifact.path, artifact.digest, 'qa@team', 'checked exact artifact', 'First-evidence']) {
      expect(included[0]!.text()).toContain(fact);
    }
    expect(included[0]!.get('a').attributes('href')).toBe('https://example.test/team/consumer');
    expect(included[0]!.text()).toContain('supplemental');
    expect(included[0]!.findAll('details summary').map(summary => summary.text())).toEqual(['Exact stored source', 'Evidence and sign-offs']);
    expect(included[0]!.text().split('First-evidence')).toHaveLength(2);
    expect(included[1]!.get('[aria-label="Field changes"] tbody').findAll('td').map(cell => cell.text())).toEqual([
      'changed', 'integer · optional · {"maximum":5}', 'integer · optional · {"maximum":12}',
    ]);
    expect(included[1]!.text()).toContain('1/2 required cases passed');
    expect(included[1]!.text()).toContain('Missing case report.');
    expect(view.get('[aria-label="Excluded types"]').text()).toContain('Excluded · 2 · EVIDENCE_REQUIRED · Missing required QA evidence');
    expect(view.text()).toContain('none are released');
  });

  it('shows failed and missing reports and blocks a stale or unavailable row', async () => {
    const failed = { ...current, reports: [{ ...current.reports[0]!, outcome: 'fail' as const }],
      definition: { ...current.definition, required_cases: [caseKey, { ...caseKey, case_id: 'missing' }] } };
    const details = [{ current: failed, prior: null, priorUnavailable: true },
      { ...rows[1]!, current: { ...second, review_token: 'stale-token' } }];
    const view = page({ rows: details, acknowledged: true });
    expect(view.findAll('article')[0]!.text()).toContain('Previous version unavailable.');
    expect(view.findAll('article')[0]!.text()).toContain('fail ·');
    expect(view.findAll('article')[0]!.text()).toContain('Missing case report.');
    expect(view.findAll('article')[1]!.text()).toContain('Selected type details unavailable.');
    expect(confirm(view).attributes('disabled')).toBeDefined();
    await confirm(view).trigger('click');
    expect(view.emitted('confirm')).toBeUndefined();
  });

  it('offers the exact source for a first version with a date-time constraint', () => {
    const definition = {
      ...current.definition, model: 'class Stamped:\n    created: datetime\n',
      schema: '{"type":"object","properties":{"created":{"type":"string","format":"date-time"}}}',
    };
    const view = page({ rows: [{ current: { ...current, definition }, prior: null, priorUnavailable: false }, rows[1]!] });
    const card = view.findAll('article')[0]!;
    expect(card.text()).toContain('Field comparison incomplete.');
    const source = card.get('[aria-label="Current version 2"]');
    expect(source.findAll('pre').map(block => block.element.textContent)).toEqual([definition.model, definition.schema]);
    expect(card.find('[aria-label="Previous version 1"]').exists()).toBe(false);
    expect(confirm(view).attributes('disabled')).toBeDefined();
    expect(view.get('input').attributes('disabled')).toBeUndefined();
  });

  it('identifies source changes outside identical projected fields', () => {
    const prior = stored('First', '1');
    prior.definition.renderings = { rust: 'pub struct Before;\n', python: 'class Before: ...' };
    const definition = { ...current.definition, model: 'changed model\n',
      renderings: { rust: 'pub struct After;\n', typescript: 'interface After {}' } };
    const view = page({ rows: [{ current: { ...current, definition }, prior, priorUnavailable: false }, rows[1]!] });
    const card = view.findAll('article')[0]!;
    expect(card.text()).toContain('Stored source changed outside the field table.');
    for (const [label, exact] of [['Current version 2', definition], ['Previous version 1', prior.definition]] as const) {
      expect(card.get(`[aria-label="${label}"]`).findAll('pre').map(block => block.element.textContent))
        .toEqual([exact.model, exact.schema, ...Object.values(exact.renderings)]);
    }
  });

  it.each(['current', 'prior'] as const)('keeps evidence alongside a partial %s projection', partialSide => {
    const partial = (item: StoredType): StoredType => ({ ...item, definition: { ...item.definition, schema: '{"allOf":[{"type":"object"}]}' } });
    const prior = stored('First', '1');
    const view = page({ rows: [{
      current: partialSide === 'current' ? partial(current) : current,
      prior: partialSide === 'prior' ? partial(prior) : prior,
      priorUnavailable: false,
    }, rows[1]!] });
    const card = view.findAll('article')[0]!;
    expect(card.text()).toContain('Field comparison incomplete.');
    expect(card.get('[aria-label="Current version 2"] pre').element.textContent).toBe(current.definition.model);
    expect(card.get('[aria-label="Previous version 1"] pre').element.textContent).toBe(prior.definition.model);
    expect(card.get('li').text()).toBe(`${artifact.path} · ${artifact.digest}`);
  });

  it('shows exact model and renderings even when field changes are projected', () => {
    const before = { ...rows[0]!.prior!, definition: { ...rows[0]!.prior!.definition,
      model: 'validate_before(value)\n', renderings: { rust: 'struct Before;\n' },
    } };
    const after = { ...current, definition: { ...current.definition,
      model: 'validate_after(value)\n', renderings: { rust: 'struct After;\n' },
    } };
    const card = page({ rows: [{ current: after, prior: before, priorUnavailable: false }, rows[1]!] }).findAll('article')[0]!;
    expect(card.get('[aria-label="Field changes"]').text()).toContain('changed');
    expect(card.get('details summary').text()).toBe('Exact stored source');
    for (const [label, record] of [['Current version 2', after], ['Previous version 1', before]] as const) {
      expect(card.get(`[aria-label="${label}"]`).findAll('pre').map(pre => pre.element.textContent))
        .toEqual([record.definition.model, record.definition.schema, record.definition.renderings.rust]);
    }
  });

  it.each([
    { key: 'layout', label: 'Stored layout', priorValue: { size: 4 }, currentValue: { size: 8 } },
    { key: 'enum_text', label: 'Stored enum text', priorValue: { A: 'old' }, currentValue: { A: 'new' } },
    { key: 'enum_text', label: 'Stored enum text', priorValue: { A: 'old' }, currentValue: undefined },
  ])('identifies and shows exact $key metadata on the pinned sides', ({ key, label, priorValue, currentValue }) => {
    const prior = stored('First', '1');
    prior.definition = { ...prior.definition, [key]: priorValue };
    const after = { ...current, definition: { ...current.definition, [key]: currentValue } };
    const card = page({ rows: [{ current: after, prior, priorUnavailable: false }, rows[1]!] }).findAll('article')[0]!;
    expect(card.text()).toContain('Stored source changed outside the field table.');
    for (const [version, value] of [['Current version 2', currentValue], ['Previous version 1', priorValue]] as const) {
      const side = card.get(`[aria-label="${version}"]`);
      expect(side.text()).toContain(label);
      if (value === undefined) {
        expect(side.text()).toContain('Not stored.');
        expect(side.findAll('pre')).toHaveLength(2);
      } else {
        expect(side.findAll('pre').at(-1)?.element.textContent).toBe(JSON.stringify(value, null, 2));
      }
    }
  });

  it('shows current source and keeps an expected unavailable prior unready', () => {
    const view = page({ rows: [{ ...rows[0]!, prior: null, priorUnavailable: true }, rows[1]!], acknowledged: true });
    const card = view.findAll('article')[0]!;
    expect(card.text()).toContain('Previous version unavailable.');
    expect(card.get('[aria-label="Current version 2"] pre').element.textContent).toBe(current.definition.model);
    expect(card.find('[aria-label="Previous version 1"]').exists()).toBe(false);
    expect(view.get('input').attributes('disabled')).toBeDefined();
    expect(confirm(view).attributes('disabled')).toBeDefined();
  });

  it('emits acknowledgement and confirms only when the current snapshot is ready and idle', async () => {
    const view = page();
    await confirm(view).trigger('click');
    expect(view.emitted('confirm')).toBeUndefined();
    await view.get('input').setValue(true);
    expect(view.emitted('acknowledgement')).toEqual([[true]]);
    await view.setProps({ acknowledged: true, ready: false });
    expect(confirm(view).attributes('disabled')).toBeDefined();
    await view.setProps({ ready: true, busy: true });
    expect(confirm(view).attributes('disabled')).toBeDefined();
    expect(view.get('input').attributes('disabled')).toBeDefined();
    await confirm(view).trigger('click');
    expect(view.emitted('confirm')).toBeUndefined();
    await view.setProps({ busy: false });
    await confirm(view).trigger('click');
    expect(view.emitted('confirm')).toEqual([[]]);
    await view.findAll('button').find(button => button.text() === 'Cancel')!.trigger('click');
    expect(view.emitted('cancel')).toEqual([[]]);
  });

  it.each(['lock', 'unlock'] as const)('shows the relevant sign-offs and consequence for %s', action => {
    const view = page({ review: { ...review, group: { ...review.group, action } },
      rows: [rows[0]!, { current: second, prior: null, priorUnavailable: false }] });
    expect(view.get('[aria-label="Current version fields"]').text()).toContain('count');
    expect(view.findAll('article')[1]!.text()).toContain('No released predecessor.');
    expect(view.text()).toContain(action === 'lock' ? 'author@team' : 'qa@team');
    expect(view.text()).toContain(action === 'lock' ? 'evidence already collected for this exact pin carries through, and the definition stays fixed' : 'clear their reports and QA sign-offs');
  });
});
