import { describe, expect, it } from 'vitest';
import { mount } from '@vue/test-utils';
import Approval, { type ApprovalRow } from './Approval.vue';
import CodeBlock from './CodeBlock.vue';
import TypePage from './Type.vue';
import type { GroupReview, StoredType, TypeSummary } from './wire';

const stored = (version: string, model: string, schema: string, rust: string): StoredType => ({
  pin: { key: { name: 'Example', version }, digest: `pin-${version}` }, state: 'locked',
  review_token: `review-${version}`, lock_id: `lock-${version}`, evidence_digest: `evidence-${version}`,
  definition: { kind: 'record', model, schema, renderings: { rust }, references: [], required_cases: [], samples: [] },
  schema_match: { outcome: 'pass', model_hash: `model-${version}`, schema_hash: `schema-${version}`, command: 'check schema' },
  sign_offs: [], reports: [], history: [], used_by: [],
});

const modelBefore = 'class Previous:\n    count: int\n', modelAfter = 'class Current:\n    count: int\n';
const schemaBefore = '{"type":"object","properties":{"count":{"type":"integer"}}}';
const schemaAfter = '{"type":"object","properties":{"count":{"type":"integer","maximum":3}}}';
const prior = stored('1', modelBefore, schemaBefore, 'fn previous() {}');
const current = stored('2', modelAfter, schemaAfter, 'fn current() {}');
const summary: TypeSummary = { pin: current.pin, kind: 'record', state: 'locked', previous: prior.pin,
  release_blocker: null, review_token: current.review_token, before: modelBefore, after: modelAfter,
  change: 'changed', passing_languages: ['rust'] };

describe('CodeBlock', () => {
  it.each([
    ['python', 'def greet(name):\n    return name\n', 'hljs-keyword'],
    ['json', '{"ready": true}', 'hljs-attr'],
    ['rust', 'fn main() {}', 'hljs-keyword'],
    ['c-abi', 'int main(void) { return 0; }', 'hljs-keyword'],
    ['csharp', 'public class Sample {}', 'hljs-keyword'],
    ['go', 'package sample\nfunc main() {}', 'hljs-keyword'],
  ])('highlights the declared %s grammar and preserves source text', (language, code, token) => {
    const view = mount(CodeBlock, { props: { code, language } });
    expect(view.get('code').element.textContent).toBe(code);
    expect(view.find(`.${token}`).exists()).toBe(true);
  });

  it.each(['unknown-format', 'constructor', '__proto__'])('renders markup-like source literally for unsupported %s', language => {
    const code = '<img src=x onerror=alert(1)>\n</script>';
    const view = mount(CodeBlock, { props: { code, language } });
    expect(view.get('code').element.textContent).toBe(code);
    expect(view.find('img').exists()).toBe(false);
    expect(view.find('span').exists()).toBe(false);
  });

  it('treats markup-like source as text even in a registered grammar', () => {
    const code = 'label = "<img src=x onerror=alert(1)>"\n';
    const view = mount(CodeBlock, { props: { code, language: 'python' } });
    expect(view.get('code').element.textContent).toBe(code);
    expect(view.find('.hljs-string').exists()).toBe(true);
    expect(view.find('img').exists()).toBe(false);
  });

  it('highlights the Type source with its selected language and preserves its exact source', async () => {
    const view = mount(TypePage, { props: { item: current, summary, previous: prior, open: () => undefined, tab: 'code' } });
    let code = view.get('#code .code-block code');
    expect(code.element.textContent).toBe(modelAfter);
    expect(code.find('.hljs-keyword').exists()).toBe(true);
    await view.setProps({ language: 'schema' });
    code = view.get('#code .code-block code');
    expect(code.element.textContent).toBe(schemaAfter);
    expect(code.find('.hljs-attr').exists()).toBe(true);
  });

  it('keeps current and previous model, schema, and rendering sources distinct in Approval', () => {
    const rows: ApprovalRow[] = [{ current, prior, priorUnavailable: false }];
    const review: GroupReview = { group: { action: 'lock', selection: [{ pin: current.pin, review_token: current.review_token }] }, omitted: [] };
    const view = mount(Approval, { props: { review, rows, acknowledged: false, ready: true, busy: false } });
    const blocks = view.findAll('.approval-source .code-block code');
    expect(blocks.map(block => block.element.textContent)).toEqual([
      modelAfter, schemaAfter, 'fn current() {}', modelBefore, schemaBefore, 'fn previous() {}',
    ]);
    expect(blocks[0]!.find('.hljs-keyword').exists()).toBe(true);
    expect(blocks[1]!.find('.hljs-attr').exists()).toBe(true);
    expect(blocks[3]!.find('.hljs-keyword').exists()).toBe(true);
    expect(blocks[4]!.find('.hljs-attr').exists()).toBe(true);
  });
});
