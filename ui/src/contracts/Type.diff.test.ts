import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import TypePage from './Type.vue';
import type { StoredType, TypeSummary } from './wire';

function page(before: string, after: string) {
  const pin = { key: { name: 'Rust::Type', version: '1' }, digest: 'pin-1' };
  const stored = (model: string) => ({
    pin,
    definition: { kind: 'record', model, schema: '', renderings: {}, samples: [], required_cases: [], references: [] },
    schema_match: { outcome: 'pass', command: '', model_hash: '', schema_hash: '' },
    state: 'proposed', sign_offs: [], history: [], used_by: [], reports: [], review_token: 'token', evidence_digest: '',
  }) as StoredType;
  const summary = { pin, kind: 'record', state: 'proposed', previous: null, release_blocker: null } as TypeSummary;
  return mount(TypePage, { props: { item: stored(after), previous: stored(before), summary, open: () => {} } });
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
    expect(text).toContain('− before 0');
    expect(text).toContain('+ after 399');
    expect(text).not.toMatch(/\d+ changed and \d+ unchanged/);
  });
});
