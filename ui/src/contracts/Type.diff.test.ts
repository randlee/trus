import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import TypePage from './Type.vue';
import type { StoredType, TypeSummary } from './wire';

function page(before: string, after: string, schemaBefore = '', schemaAfter = '', renderingBefore = '', renderingAfter = '') {
  const pin = { key: { name: 'Rust::Type', version: '1' }, digest: 'pin-1' };
  const stored = (model: string, schema: string, rendering: string) => ({
    pin,
    definition: { kind: 'record', model, schema, renderings: { rust: rendering }, samples: [], required_cases: [], references: [] },
    schema_match: { outcome: 'pass', command: '', model_hash: '', schema_hash: '' },
    state: 'proposed', sign_offs: [], history: [], used_by: [], reports: [], review_token: 'token', evidence_digest: '',
  }) as StoredType;
  const summary = { pin, kind: 'record', state: 'proposed', previous: null, release_blocker: null } as TypeSummary;
  return mount(TypePage, { props: { item: stored(after, schemaAfter, renderingAfter), previous: stored(before, schemaBefore, renderingBefore), summary, open: () => {} } });
}

describe('bounded definition diff', () => {
  it('keeps two edits separated by more than the display limit visible', () => {
    const before = Array.from({ length: 200 }, (_, index) => `line ${index}`).join('\n');
    const oldLines = before.split('\n');
    oldLines[0] = 'first old';
    oldLines[199] = 'last old';
    const after = oldLines.map((line, index) => index === 0 ? 'first new' : index === 199 ? 'last new' : line).join('\n');
    const text = page(oldLines.join('\n'), after).get('#changes pre').text();
    expect(text).toContain('− first old');
    expect(text).toContain('+ first new');
    expect(text).toContain('− last old');
    expect(text).toContain('+ last new');
    expect(text).toContain('…');
  });

  it.each([2, 100, 197])('prioritizes a lone replacement at line %i', position => {
    const before = Array.from({ length: 200 }, (_, index) => `line ${index}`);
    const after = [...before];
    before[position] = `old ${position}`;
    after[position] = `new ${position}`;
    const lines = page(before.join('\n'), after.join('\n')).get('#changes pre').text().split('\n');
    expect(lines).toContain(`− old ${position}`);
    expect(lines).toContain(`+ new ${position}`);
    expect(lines.length).toBeLessThanOrEqual(80);
    expect(lines.some(line => line.startsWith('…'))).toBe(true);
  });

  it.each(['insertion', 'removal'] as const)('shows a large-input %s once', operation => {
    const before = Array.from({ length: 400 }, (_, index) => `line ${index}`);
    const after = [...before];
    if (operation === 'insertion') after.splice(200, 0, 'inserted once');
    else after.splice(200, 1);
    const text = page(before.join('\n'), after.join('\n')).get('#changes pre').text();
    const marked = operation === 'insertion' ? '+ inserted once' : '− line 200';
    expect(text.split(marked).length - 1).toBe(1);
    expect(text).toContain('incomplete');
  });

  it('uses neutral excerpts when equal-length fallback alignment is ambiguous', () => {
    const before = Array.from({ length: 400 }, (_, index) => `line ${index}`);
    const after = [...before];
    after.splice(50, 1);
    after.splice(350, 0, 'inserted later');
    const text = page(before.join('\n'), after.join('\n')).get('#changes pre').text();
    expect(text).toContain('incomplete');
    expect(text).not.toContain('− line 51');
    expect(text).not.toContain('+ line 51');
    expect(text).not.toContain('− line 349');
    expect(text).not.toContain('+ line 349');
  });

  it('does not present unchanged lines between edits as replaced', () => {
    const text = page('old first\nstable middle\nold last', 'new first\nstable middle\nnew last').get('#changes pre').text();
    expect(text).not.toContain('− stable middle');
    expect(text).not.toContain('+ stable middle');
    expect(text).toContain('− old last');
    expect(text).toContain('+ new last');
  });

  it('aligns separate insertion and removal around a shared line', () => {
    const text = page('start\nremove me\nkeep me\nend', 'start\nkeep me\ninsert me\nend').get('#changes pre').text();
    expect(text).toContain('− remove me');
    expect(text).toContain('+ insert me');
    expect(text).not.toContain('− keep me');
    expect(text).not.toContain('+ keep me');
  });

  it('marks large comparisons incomplete without claiming an exact omitted count', () => {
    const before = Array.from({ length: 400 }, (_, index) => `before ${index}`).join('\n');
    const after = Array.from({ length: 400 }, (_, index) => `after ${index}`).join('\n');
    const text = page(before, after).get('#changes pre').text();
    expect(text).toContain('Coarse comparison incomplete');
    expect(text).toContain('? Before: before 0');
    expect(text).toContain('? After: after 399');
    expect(text).not.toMatch(/\d+ changed and \d+ unchanged/);
  });

  it('uses the same diff presentation for model, schema and rendering inputs', () => {
    const w = page('model old', 'model new', 'schema old', 'schema new', 'render old', 'render new');
    const diffs = w.get('#changes').findAll('pre').map(node => node.text());
    expect(diffs[0]).toContain('model new');
    expect(diffs[1]).toContain('schema new');
    expect(diffs[2]).toContain('render new');
  });
});
