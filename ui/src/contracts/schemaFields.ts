type Schema = Record<string, unknown>;
export type SchemaField = { pointer: string; label: string; type: string; required: boolean; limits: Record<string, unknown>; description?: string };
export type SchemaFields = { status: 'complete' | 'partial' | 'unavailable'; rows: SchemaField[] };
export type FieldChange = { kind: 'added' | 'removed' | 'changed'; before?: SchemaField; after?: SchemaField };

const isObject = (value: unknown): value is Schema => value !== null && typeof value === 'object' && !Array.isArray(value);
const escape = (key: string) => key.replaceAll('~', '~0').replaceAll('/', '~1');
const limits = ['minimum', 'exclusiveMinimum', 'maximum', 'exclusiveMaximum', 'multipleOf', 'minLength', 'maxLength', 'pattern', 'minItems', 'maxItems', 'uniqueItems', 'enum', 'const', 'additionalProperties'];
const annotations = ['$schema', '$defs', 'definitions', 'title', 'description', 'default', 'examples', 'example', '$comment'];
const supported = new Set([...annotations, ...limits, 'type', '$ref', 'anyOf', 'properties', 'required', 'items']);
const types = ['object', 'array', 'string', 'boolean', 'integer', 'number', 'null'];
const canonical = (value: unknown) => JSON.stringify(value, (_, entry: unknown) =>
  isObject(entry) ? Object.fromEntries(Object.keys(entry).sort().map(key => [key, entry[key]])) : entry,
);

function resolve(root: Schema, ref: string): unknown {
  if (ref === '#') return root;
  if (!ref.startsWith('#/')) return undefined;
  try {
    const parts = decodeURIComponent(ref.slice(2)).split('/');
    return parts.reduce<unknown>((node, part) => {
      const key = part.replaceAll('~1', '/').replaceAll('~0', '~');
      if (/~(?![01])/.test(part)) return undefined;
      if (Array.isArray(node)) return /^(0|[1-9]\d*)$/.test(key) ? node[Number(key)] : undefined;
      return isObject(node) && Object.hasOwn(node, key) ? node[key] : undefined;
    }, root);
  } catch { return undefined; }
}

export function projectFields(schema: string): SchemaFields {
  let root: unknown;
  try { root = JSON.parse(schema); } catch { return { status: 'unavailable', rows: [] }; }
  if (!isObject(root)) return { status: typeof root === 'boolean' ? 'partial' : 'unavailable', rows: [] };
  const rows: SchemaField[] = [], active = new Set<Schema>();
  let partial = false, visited = 0;
  function visit(node: unknown, pointer: string, label: string, required: boolean, depth: number, nullable = false, description?: string) {
    if (!isObject(node) || depth > 32 || ++visited > 2000 || active.has(node)) { partial = true; return; }
    active.add(node);
    const doc = description ?? (typeof node.description === 'string' ? node.description : undefined);
    if (Object.keys(node).some(key => !supported.has(key))) partial = true;
    if ('$ref' in node) {
      if (Object.keys(node).some(key => key !== '$ref' && !annotations.includes(key))) partial = true;
      visit(typeof node.$ref === 'string' ? resolve(root as Schema, node.$ref) : undefined, pointer, label, required, depth + 1, nullable, doc);
    } else if ('anyOf' in node) {
      const isNull = (branch: unknown) => isObject(branch) && branch.type === 'null' && Object.keys(branch).every(key => key === 'type' || annotations.includes(key));
      const choices = Array.isArray(node.anyOf) ? node.anyOf : [];
      const value = choices.find(branch => !isNull(branch));
      if (choices.length === 2 && choices.some(isNull) && isObject(value) &&
          Object.keys(node).every(key => key === 'anyOf' || annotations.includes(key))) visit(value, pointer, label, required, depth + 1, true, doc);
      else partial = true;
    } else {
      const fields = isObject(node.properties) ? node.properties : undefined;
      const names = Array.isArray(node.required) ? node.required : [];
      const type = node.type ?? (fields ? 'object' : 'any');
      const typeList = Array.isArray(type) ? type : [type];
      if (!typeList.length || typeList.some(value => typeof value !== 'string' || (!types.includes(value) && value !== 'any')) ||
          ('properties' in node && !fields) || ('required' in node && (!Array.isArray(node.required) || names.some(name => typeof name !== 'string'))) ||
          isObject(node.additionalProperties)) partial = true;
      const fieldLimits = Object.fromEntries(limits.filter(key => Object.hasOwn(node, key)).map(key => [key, node[key]]));
      const displayType = [...new Set([...typeList.filter(value => typeof value === 'string'), ...(nullable ? ['null'] : [])])].sort().join(' | ');
      rows.push({ pointer, label, type: displayType, required, limits: fieldLimits, ...(doc === undefined ? {} : { description: doc }) });
      for (const [name, property] of Object.entries(fields ?? {})) {
        visit(property, `${pointer}/properties/${escape(name)}`, pointer ? `${label}.${name}` : name, names.includes(name), depth + 1);
      }
      if ('items' in node) visit(node.items, `${pointer}/items`, `${label}[]`, false, depth + 1);
    }
    active.delete(node);
  }
  visit(root, '', 'Root', true, 0);
  return { status: partial ? 'partial' : 'complete', rows };
}

export function compareFields(before: SchemaFields, after: SchemaFields): FieldChange[] {
  if (before.status !== 'complete' || after.status !== 'complete') return [];
  const prior = new Map(before.rows.map(field => [field.pointer, field]));
  const next = new Map(after.rows.map(field => [field.pointer, field]));
  const changes: FieldChange[] = [];
  for (const [pointer, field] of prior) {
    const current = next.get(pointer);
    if (!current) changes.push({ kind: 'removed', before: field });
    else if (canonical(field) !== canonical(current)) changes.push({ kind: 'changed', before: field, after: current });
  }
  for (const [pointer, field] of next) if (!prior.has(pointer)) changes.push({ kind: 'added', after: field });
  return changes;
}
