import { iso, type Clock } from '../../../lib/clock.js';
import { formatKey, generateKeyMaterial, publicKeyOf } from './keyMaterial.js';
import type { ActiveApiKey, ApiKeyRecord, ApiKeyRepository } from './repository.js';

/** How often `last_used_at` is written for one key, at most. */
const TOUCH_INTERVAL_MS = 60_000;

export interface IssuedKey {
  record: ApiKeyRecord;
  /** `mcc_<id>.<seed>`: the whole private key. It is shown once and never stored. */
  key: string;
}

/** Issues, lists and revokes scoped central API keys, and finds the one a request names. */
export interface ApiKeyService {
  /** Undefined when another key already has this name. */
  issue(name: string, scopes: string[]): Promise<IssuedKey | undefined>;
  list(): Promise<ApiKeyRecord[]>;
  revoke(name: string): Promise<boolean>;
  /** The active key with this id. */
  active(id: string): Promise<ActiveApiKey | undefined>;
  /** Records that a key was just used, at most once a minute. */
  markUsed(key: ApiKeyRecord): Promise<void>;
}

export function createApiKeyService(repo: ApiKeyRepository, clock: Clock): ApiKeyService {
  const now = () => iso(clock.now());

  return {
    issue: async (name, scopes) => {
      const material = generateKeyMaterial();
      const stored = { id: material.id, name, public_key: publicKeyOf(material.seed), scopes };
      if (!(await repo.insert(stored, now()))) return undefined;
      const { public_key: _publicKey, ...record } = (await repo.findActive(material.id))!;
      return { record, key: formatKey(material) };
    },

    list: () => repo.list(),

    revoke: (name) => repo.revoke(name, now()),

    active: (id) => repo.findActive(id),

    markUsed: async (key) => {
      const last = key.last_used_at === null ? 0 : new Date(key.last_used_at).getTime();
      if (clock.now().getTime() - last >= TOUCH_INTERVAL_MS) await repo.touch(key.id, now());
    },
  };
}
