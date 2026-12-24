import { parseScopes } from '../modules/central/keys/scopes.js';
import type { ApiKeyRecord, ApiKeyService } from '../modules/central/keys/index.js';

/** One parsed `central-key` invocation. */
export type CentralKeyCommand =
  | { action: 'create'; name: string; scopes: string[] }
  | { action: 'list' }
  | { action: 'revoke'; name: string };

export const USAGE = [
  'Usage:',
  '  central-key create <name> <scopes>   scopes: comma separated families or *',
  '  central-key list',
  '  central-key revoke <name>',
].join('\n');

const NAME = /^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$/;

function nameOf(raw: string | undefined): string {
  if (raw === undefined || !NAME.test(raw)) throw new Error('A key name is 1 to 64 letters, digits, ".", "_" or "-".');
  return raw;
}

/** Turns the command line arguments into a command; throws with a reason when they make none. */
export function parseCentralKeyArgs(args: readonly string[]): CentralKeyCommand {
  const [action, first, second] = args;
  switch (action) {
    case 'create':
      return { action: 'create', name: nameOf(first), scopes: parseScopes(second ?? '') };
    case 'list':
      return { action: 'list' };
    case 'revoke':
      return { action: 'revoke', name: nameOf(first) };
    default:
      throw new Error(USAGE);
  }
}

const describe = (k: ApiKeyRecord): string =>
  `${k.name}\t${k.id}\t${k.scopes.join(',')}\t${k.revoked_at === null ? 'active' : `revoked ${k.revoked_at}`}\tlast used ${k.last_used_at ?? 'never'}`;

/** Runs a command and returns the lines to print. */
export async function runCentralKeyCommand(command: CentralKeyCommand, keys: ApiKeyService): Promise<string[]> {
  switch (command.action) {
    case 'create': {
      const issued = await keys.issue(command.name, command.scopes);
      if (issued === undefined) throw new Error(`A key named ${command.name} already exists.`);
      return [`Created ${command.name} (${command.scopes.join(',')}). Copy the key now, it is not shown again:`, issued.key];
    }
    case 'list': {
      const all = await keys.list();
      return all.length === 0 ? ['No keys.'] : all.map(describe);
    }
    case 'revoke': {
      if (!(await keys.revoke(command.name))) throw new Error(`No active key is named ${command.name}.`);
      return [`Revoked ${command.name}.`];
    }
  }
}
