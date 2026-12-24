/**
 * The route families a central API key can be scoped to, one per mount
 * prefix in `mountCentral`. `*` grants every family.
 */
export const CENTRAL_SCOPES = [
  'identity',
  'economy',
  'mcagents',
  'mcmembership',
  'mcagents-chat',
  'mcpackage',
  'mclog',
  'mcstory',
  'mcmultiverse',
  'mcrealm',
] as const;

export type CentralScope = (typeof CENTRAL_SCOPES)[number];

export const EVERY_SCOPE = '*';

const known = new Set<string>([...CENTRAL_SCOPES, EVERY_SCOPE]);

/** Splits a comma separated scope list, refusing an empty list or an unknown family. */
export function parseScopes(raw: string): string[] {
  const scopes = [...new Set(raw.split(',').map((s) => s.trim()).filter((s) => s !== ''))];
  if (scopes.length === 0) throw new Error('Give at least one scope.');
  const unknown = scopes.filter((s) => !known.has(s));
  if (unknown.length > 0) throw new Error(`Unknown scope: ${unknown.join(', ')}. Known: ${[...known].join(', ')}.`);
  return scopes;
}

/** Whether a key holding `scopes` may call a route of `scope`. */
export function grants(scopes: readonly string[], scope: CentralScope): boolean {
  return scopes.includes(EVERY_SCOPE) || scopes.includes(scope);
}
