import { afterEach, describe, expect, it } from 'vitest';
import { buildCentral, type CentralStack } from './central-helpers.js';
import { parseCentralKeyArgs, runCentralKeyCommand } from '../src/cli/centralKeyCommand.js';

describe('the central-key command', () => {
  let s: CentralStack | undefined;

  afterEach(async () => {
    await s?.destroy();
    s = undefined;
  });

  it('parses create, list and revoke and refuses anything else', () => {
    expect(parseCentralKeyArgs(['create', 'lobby-1', 'mcrealm,mcmultiverse'])).toEqual({
      action: 'create',
      name: 'lobby-1',
      scopes: ['mcrealm', 'mcmultiverse'],
    });
    expect(parseCentralKeyArgs(['list'])).toEqual({ action: 'list' });
    expect(parseCentralKeyArgs(['revoke', 'lobby-1'])).toEqual({ action: 'revoke', name: 'lobby-1' });
    expect(() => parseCentralKeyArgs(['create', 'lobby-1'])).toThrow(/at least one/);
    expect(() => parseCentralKeyArgs(['create', '../x', '*'])).toThrow(/key name/);
    expect(() => parseCentralKeyArgs([])).toThrow(/Usage/);
  });

  it('creates a key shown once, lists it without the key, and revokes it', async () => {
    s = await buildCentral();
    const created = await runCentralKeyCommand({ action: 'create', name: 'lobby-1', scopes: ['mcrealm'] }, s.central.keys);
    const key = created[1]!;
    expect(key).toMatch(/^mcc_/);
    const listed = await runCentralKeyCommand({ action: 'list' }, s.central.keys);
    expect(listed[0]).toContain('lobby-1');
    expect(listed[0]).not.toContain(key);
    await expect(runCentralKeyCommand({ action: 'create', name: 'lobby-1', scopes: ['*'] }, s.central.keys)).rejects.toThrow(/exists/);
    expect(await runCentralKeyCommand({ action: 'revoke', name: 'lobby-1' }, s.central.keys)).toEqual(['Revoked lobby-1.']);
    await expect(runCentralKeyCommand({ action: 'revoke', name: 'lobby-1' }, s.central.keys)).rejects.toThrow(/No active key/);
  });
});
