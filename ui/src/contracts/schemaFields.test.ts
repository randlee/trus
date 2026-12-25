import { describe, expect, it } from 'vitest';
import { compareFields, projectFields } from './schemaFields';

const project = (value: unknown) => projectFields(JSON.stringify(value));

describe('schema field projection', () => {
  it('compares limits and uses escaped pointer identity rather than dotted labels', () => {
    const before = project({ type: 'object', properties: {
      'data.item': { type: 'string', minLength: 1 },
      data: { type: 'object', properties: { item: { type: 'integer', minimum: 0 } } },
      'old/~': { type: 'boolean' },
    } });
    const after = project({ type: 'object', properties: {
      'data.item': { minLength: 2, type: 'string' },
      data: { type: 'object', properties: { item: { minimum: 0, type: 'integer' } } },
      'new/~': { type: 'string', enum: ['ready', 'done'] },
    } });
    expect(before.status).toBe('complete');
    expect(after.status).toBe('complete');
    expect(compareFields(before, after)).toMatchObject([
      { kind: 'changed', before: { pointer: '/properties/data.item', limits: { minLength: 1 } }, after: { limits: { minLength: 2 } } },
      { kind: 'removed', before: { pointer: '/properties/old~1~0' } },
      { kind: 'added', after: { pointer: '/properties/new~1~0', limits: { enum: ['ready', 'done'] } } },
    ]);
    expect(after.rows.filter(row => row.label === 'data.item').map(row => row.pointer)).toEqual([
      '/properties/data.item', '/properties/data/properties/item',
    ]);
  });

  it('resolves local Pydantic and legacy definitions inside arrays and nullable alternatives', () => {
    const fields = project({ type: 'object', required: ['records'], properties: {
      records: { type: 'array', minItems: 1, maxItems: 3, items: { $ref: '#/$defs/Entry~1~0' } },
    }, $defs: { 'Entry/~': { type: 'object', properties: {
      value: { anyOf: [{ $ref: '#/definitions/Count%20limit' }, { type: 'null' }], description: 'Count or null' },
    } } }, definitions: { 'Count limit': { type: 'integer', exclusiveMinimum: 0, maximum: 7 } } });
    expect(fields.status).toBe('complete');
    expect(fields.rows).toEqual(expect.arrayContaining([
      { pointer: '/properties/records', label: 'records', type: 'array', required: true, limits: { minItems: 1, maxItems: 3 } },
      { pointer: '/properties/records/items/properties/value', label: 'records[].value', type: 'integer | null',
        required: false, description: 'Count or null', limits: { exclusiveMinimum: 0, maximum: 7 } },
    ]));
  });

  it.each([
    { $ref: '#/$defs/Missing' },
    { $ref: 'https://example.test/schema' },
    { $ref: '#/constructor' },
    { $ref: '#' },
    { allOf: [{ type: 'string' }, { minLength: 1 }] },
    { anyOf: [{ type: 'string' }, { type: 'integer' }] },
  ])('marks unsupported branches partial and never asserts changed fields across them (%j)', branch => {
    const partial = project({ type: 'object', properties: { hidden: branch, visible: { type: 'boolean' } } });
    expect(partial.status).toBe('partial');
    expect(partial.rows.some(row => row.label === 'visible')).toBe(true);
    const complete = project({ type: 'object', properties: { hidden: { type: 'string' } } });
    expect(compareFields(partial, complete)).toEqual([]);
    expect(compareFields(complete, partial)).toEqual([]);
  });

  it('distinguishes unreadable JSON from a valid unsupported boolean schema', () => {
    expect(projectFields('{')).toEqual({ status: 'unavailable', rows: [] });
    expect(project(false)).toEqual({ status: 'partial', rows: [] });
  });
});
