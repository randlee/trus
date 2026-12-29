import { readFile } from 'node:fs/promises';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/sdk/client/streamableHttp.js';
import { httpClient, mcpClient } from '@synaptic-canvas/runtime-ui';

const [baseUrl, feature] = process.argv.slice(2);
if (!baseUrl || !['default', 'cron'].includes(feature)) {
  throw new Error('PARITY requires a base URL and default or cron feature selection');
}
const cases = JSON.parse(await readFile(new URL('../parity.json', import.meta.url), 'utf8'))
  .filter(item => item.feature === feature);
const output = { http: [], mcp: [] };
if (feature === 'default') {
  const ready = await fetch(new URL('/ready', baseUrl));
  const spec = await fetch(new URL('/openapi.json', baseUrl));
  output.ready = { status: ready.status, body: await ready.json() };
  output.operations = Object.keys((await spec.json()).paths).filter(path => path.startsWith('/ops/'));
}
const rawHttp = [];
const http = httpClient(baseUrl, async (...args) => {
  const response = await fetch(...args);
  rawHttp.push({ status: response.status, body: await response.clone().json() });
  return response;
});
for (const item of cases) {
  const normalized = await http.call(item.op, item.input);
  output.http.push({ raw: rawHttp.shift(), normalized });
}
if (process.env.SC_PARITY_MCP === '1' && cases.length) {
  const client = new Client({ name: 'sc-runtime-ui-parity', version: '0.1.0' });
  const transport = new StreamableHTTPClientTransport(new URL('/mcp', baseUrl));
  await client.connect(transport);
  try {
    const rawMcp = [];
    const mcp = mcpClient(async (name, args) => {
      const result = await client.callTool({ name, arguments: args });
      rawMcp.push({ isError: result.isError, structuredContent: result.structuredContent });
      return result;
    });
    for (const item of cases) {
      const normalized = await mcp.call(item.op, item.input);
      output.mcp.push({ raw: rawMcp.shift(), normalized });
    }
  } finally {
    await client.close();
  }
}
process.stdout.write(`${JSON.stringify(output)}\n`);
