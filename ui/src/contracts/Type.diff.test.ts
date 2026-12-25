import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import TypePage from './Type.vue';
import type { StoredType, TypeSummary } from './wire';

function page(before: string, after: string, schemaBefore = '', schemaAfter = '', renderingBefore = '', renderingAfter = '') {
  const pin = { key: { name: 'Rust::Type', version: '2' }, digest: 'pin-2' };
  const previousPin = { key: { ...pin.key, version: '1' }, digest: 'pin-1' };
  const stored = (model: string, schema: string, rendering: string) => ({
    pin,
    definition: { kind: 'record', model, schema, renderings: { rust: rendering }, samples: [], required_cases: [], references: [] },
    schema_match: { outcome: 'pass', command: '', model_hash: '', schema_hash: '' },
    state: 'proposed', sign_offs: [], history: [], used_by: [], reports: [], review_token: 'token', evidence_digest: '',
  }) as StoredType;
  const previous = before || schemaBefore || renderingBefore
    ? { ...stored(before, schemaBefore, renderingBefore), pin: previousPin } : null;
  const summary = { pin, kind: 'record', state: 'proposed', previous: previous?.pin ?? null, release_blocker: null } as TypeSummary;
  return mount(TypePage, { props: { item: stored(after, schemaAfter, renderingAfter), previous, summary, tab: 'changes', open: () => {} } });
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

  it.each([400, 1])('shows the longer neutral replacement tail with %i old lines', oldLength => {
    const context = Array.from({ length: 400 }, (_, index) => `stable ${index}`);
    const oldLines = Array.from({ length: oldLength }, (_, index) => `old ${index}`);
    const newLines = Array.from({ length: oldLength === 1 ? 300 : 500 }, (_, index) => `new ${index}`);
    const wrap = (lines: string[]) => [...context.slice(0, 200), ...lines, ...context.slice(200)].join('\n');
    const lines = page(wrap(oldLines), wrap(newLines)).get('#changes pre').text().split('\n');
    expect(lines).toContain(`? Before: old ${oldLength - 1}`);
    expect(lines).toContain(`? After: new ${newLines.length - 1}`);
    expect(lines.every(line => line.startsWith('?') || line.startsWith('…'))).toBe(true);
    expect(lines.filter(line => line.includes('incomplete'))).toHaveLength(1);
    expect(lines.length).toBeLessThanOrEqual(80);
  });

  it('keeps every line of a 60-line first definition', () => {
    const after = Array.from({ length: 60 }, (_, index) => `new ${index}`);
    const added = page('', after.join('\n')).get('#changes pre').text().split('\n');
    expect(added).toEqual(after.map(line => `+ ${line}`));
  });

  it('keeps a contiguous 60 changed rows and their context markers', () => {
    const before = Array.from({ length: 100 }, (_, index) => `line ${index}`);
    const after = before.map((line, index) => index >= 35 && index < 65 ? `new ${index}` : line);
    const lines = page(before.join('\n'), after.join('\n')).get('#changes pre').text().split('\n');
    expect(lines.filter(line => /^[+−]/.test(line))).toEqual(
      before.slice(35, 65).flatMap((line, index) => [`− ${line}`, `+ new ${index + 35}`]),
    );
    expect(lines.filter(line => line.startsWith('…'))).toEqual(Array(2).fill('… unchanged lines omitted'));
    expect(lines.length).toBeLessThanOrEqual(80);
  });

  it('marks each omitted context span once around an isolated replacement', () => {
    const before = Array.from({ length: 200 }, (_, index) => `line ${index}`);
    const after = before.map((line, index) => index === 100 ? 'new middle' : line);
    const lines = page(before.join('\n'), after.join('\n')).get('#changes pre').text().split('\n');
    expect(lines.filter(line => line.startsWith('…'))).toEqual(Array(2).fill('… unchanged lines omitted'));
  });

  it('bounds widely separated edits and describes each omitted span', () => {
    const before = Array.from({ length: 300 }, (_, index) => `line ${index}`);
    const after = before.map((line, index) => index % 5 === 2 ? `new ${index}` : line);
    const expected = before.flatMap((line, index) =>
      line === after[index] ? [`= ${line}`] : [`− ${line}`, `+ ${after[index]}`],
    );
    const lines = page(before.join('\n'), after.join('\n')).get('#changes pre').text().split('\n');
    expect(lines.length).toBeLessThanOrEqual(80);
    let cursor = 0;
    for (const [index, line] of lines.entries()) {
      if (!line.startsWith('…')) {
        expect(line).toBe(expected[cursor++]);
        continue;
      }
      const next = lines[index + 1];
      const end = next === undefined ? expected.length : expected.indexOf(next, cursor);
      expect(end).toBeGreaterThan(cursor);
      const gap = expected.slice(cursor, end);
      const kinds = [gap.some(row => /^[+−]/.test(row)) ? 'changed' : '', gap.some(row => row.startsWith('=')) ? 'unchanged' : ''].filter(Boolean);
      expect(line).toBe(`… ${kinds.join(' and ')} lines omitted`);
      cursor = end;
    }
    expect(cursor).toBe(expected.length);
    expect(lines).toContain('… changed and unchanged lines omitted');
    expect(lines).toContain('… unchanged lines omitted');
  });

  it('uses the same diff presentation for model, schema and rendering inputs', () => {
    const w = page('model old', 'model new', 'schema old', 'schema new', 'render old', 'render new');
    const diffs = w.get('#changes').findAll('pre').map(node => node.text());
    expect(diffs[0]).toContain('model new');
    expect(diffs[1]).toContain('schema new');
    expect(diffs[2]).toContain('render new');
  });
});
