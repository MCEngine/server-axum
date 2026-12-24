import { createHash, timingSafeEqual } from 'node:crypto';
import { EVERY_SCOPE } from './scopes.js';
import type { ReplayGuard } from './replayGuard.js';
import type { ApiKeyService } from './service.js';
import { canonicalMessage, parseSignatureHeader, verifySignature } from './signature.js';

/** Who sent a central request, and which route families it may call. */
export interface CentralCaller {
  /** `master` for the deployment's master key, otherwise the key's id. */
  id: string;
  scopes: readonly string[];
}

/** The parts of a request authentication reads. */
export interface PresentedRequest {
  authorization: string | undefined;
  method: string;
  /** The path and query exactly as received. */
  path: string;
  /** Lower-case hex SHA-256 of the body the request carries. */
  bodySha256: string;
}

/** Turns a request's credential into a caller, or nothing. */
export interface CentralAuthenticator {
  authenticate(req: PresentedRequest): Promise<CentralCaller | undefined>;
}

const digest = (value: string): Buffer => createHash('sha256').update(value).digest();

/** Reads the bearer secret from an `Authorization` header, if there is one. */
export function bearerOf(header: string | undefined): string | undefined {
  const match = /^Bearer\s+(.+)$/i.exec(header ?? '');
  return match === null ? undefined : match[1]!.trim();
}

/**
 * Accepts two credentials:
 *
 * - `Bearer <MCCENTRAL_SERVER_API_KEY>`, the master key, with every scope. It
 *   is compared on hashes, so the comparison is constant-time.
 * - `MCC-MLDSA65 key=...,ts=...,nonce=...,sig=...`, an issued key's ML-DSA-65
 *   signature over the request, with that key's scopes. The private key never
 *   leaves the game server, and a captured request cannot be replayed.
 */
export function createCentralAuthenticator(masterKey: string, keys: ApiKeyService, replay: ReplayGuard): CentralAuthenticator {
  const master = digest(masterKey);

  const bySignature = async (req: PresentedRequest): Promise<CentralCaller | undefined> => {
    const claim = parseSignatureHeader(req.authorization);
    if (claim === undefined) return undefined;
    const key = await keys.active(claim.keyId);
    if (key === undefined) return undefined;
    const message = canonicalMessage({ method: req.method, path: req.path, timestamp: claim.timestamp, nonce: claim.nonce, bodySha256: req.bodySha256 });
    if (!verifySignature(key.public_key, message, claim.signature)) return undefined;
    // After the signature, so an unsigned request cannot burn another caller's nonce.
    if (!replay.admit(key.id, claim.nonce, claim.timestamp)) return undefined;
    await keys.markUsed(key);
    return { id: key.id, scopes: key.scopes };
  };

  return {
    authenticate: async (req) => {
      const bearer = bearerOf(req.authorization);
      if (bearer !== undefined) return timingSafeEqual(digest(bearer), master) ? { id: 'master', scopes: [EVERY_SCOPE] } : undefined;
      return bySignature(req);
    },
  };
}
