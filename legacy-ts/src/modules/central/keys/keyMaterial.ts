import { randomBytes, randomUUID } from 'node:crypto';
import { ml_dsa65 } from '@noble/post-quantum/ml-dsa.js';

/** Every issued key starts with this, so a leaked key is easy to recognise in a scan. */
export const KEY_PREFIX = 'mcc_';

const SEED_BYTES = 32;
const TOKEN = /^mcc_([0-9a-f-]{36})\.([A-Za-z0-9_-]{43})$/;

/** The parts of an issued key: its id and the 32 byte ML-DSA-65 seed. */
export interface KeyMaterial {
  id: string;
  seed: Uint8Array;
}

/** A new key: a UUID and 32 random bytes the whole ML-DSA-65 key pair is derived from. */
export function generateKeyMaterial(): KeyMaterial {
  return { id: randomUUID(), seed: new Uint8Array(randomBytes(SEED_BYTES)) };
}

/** The one string an operator stores: `mcc_<id>.<seed in base64url>`. */
export function formatKey(key: KeyMaterial): string {
  return `${KEY_PREFIX}${key.id}.${Buffer.from(key.seed).toString('base64url')}`;
}

/** Splits a key string back into its parts; undefined when it is not one. */
export function parseKey(token: string): KeyMaterial | undefined {
  const match = TOKEN.exec(token.trim());
  if (match === null) return undefined;
  const seed = Buffer.from(match[2]!, 'base64url');
  return seed.length === SEED_BYTES ? { id: match[1]!, seed: new Uint8Array(seed) } : undefined;
}

/** The ML-DSA-65 public key of a seed, as the server stores it. */
export function publicKeyOf(seed: Uint8Array): Uint8Array {
  return ml_dsa65.keygen(seed).publicKey;
}
