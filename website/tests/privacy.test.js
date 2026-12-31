import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import test from 'node:test';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');

test("winget's privacy address is a page this site serves", () => {
  const manifest = read('../../packaging/winget/ELYOpenSource.ELYTerminal.locale.en-US.yaml');
  const address = new URL(manifest.match(/^PrivacyUrl: (.+?)\r?$/m)[1]);
  const { routes } = JSON.parse(read('../wrangler.jsonc'));
  assert.equal(address.protocol, 'https:');
  assert.equal(address.hostname, routes[0].pattern);
  assert.ok(existsSync(new URL(`../public${address.pathname}.html`, import.meta.url)), address.pathname);
});
