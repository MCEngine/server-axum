import { randomBytes } from 'node:crypto';
import { parseKey } from '../src/modules/central/keys/keyMaterial.js';
import { SIGNATURE_SCHEME, sha256Hex, signRequest } from '../src/modules/central/keys/signature.js';

/** The `Authorization` header a game server holding `key` sends for one request. */
export function signedHeader(key: string, method: string, path: string, body: string | Uint8Array, at: Date): string {
  const { id, seed } = parseKey(key)!;
  const nonce = randomBytes(16).toString('base64url');
  const timestamp = at.getTime();
  const signature = signRequest(seed, { method, path, timestamp, nonce, bodySha256: sha256Hex(typeof body === 'string' ? new TextEncoder().encode(body) : body) });
  return `${SIGNATURE_SCHEME} key=${id},ts=${timestamp},nonce=${nonce},sig=${Buffer.from(signature).toString('base64url')}`;
}
