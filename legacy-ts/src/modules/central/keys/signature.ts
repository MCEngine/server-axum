import { createHash } from 'node:crypto';
import { ml_dsa65 } from '@noble/post-quantum/ml-dsa.js';

/** The scheme word in `Authorization: MCC-MLDSA65 key=...,ts=...,nonce=...,sig=...`. */
export const SIGNATURE_SCHEME = 'MCC-MLDSA65';

/** The first line of every signed message, naming the format so it can change later. */
const MESSAGE_VERSION = 'MCC-MLDSA65-v1';

/** What one signed request claims. */
export interface SignedClaim {
  keyId: string;
  /** Milliseconds since the epoch, as the game server's clock read it. */
  timestamp: number;
  nonce: string;
  signature: Uint8Array;
}

/** The request facts a signature covers. */
export interface SignedRequest {
  method: string;
  /** The path and query exactly as sent, `/api/mcrealm/worlds?x=1`. */
  path: string;
  timestamp: number;
  nonce: string;
  /** Lower-case hex SHA-256 of the body bytes. */
  bodySha256: string;
}

const FIELD = /^\s*(key|ts|nonce|sig)=([^,\s]+)\s*$/;

/** Reads a signature header; undefined when it is not a well formed `MCC-MLDSA65` header. */
export function parseSignatureHeader(header: string | undefined): SignedClaim | undefined {
  if (header === undefined || !header.startsWith(`${SIGNATURE_SCHEME} `)) return undefined;
  const fields = new Map<string, string>();
  for (const part of header.slice(SIGNATURE_SCHEME.length + 1).split(',')) {
    const match = FIELD.exec(part);
    if (match === null) return undefined;
    fields.set(match[1]!, match[2]!);
  }
  const [keyId, ts, nonce, sig] = ['key', 'ts', 'nonce', 'sig'].map((k) => fields.get(k));
  if (keyId === undefined || ts === undefined || nonce === undefined || sig === undefined) return undefined;
  if (!/^\d{1,15}$/.test(ts) || !/^[A-Za-z0-9_-]{16,64}$/.test(nonce)) return undefined;
  return { keyId, timestamp: Number(ts), nonce, signature: new Uint8Array(Buffer.from(sig, 'base64url')) };
}

/**
 * The exact bytes a game server signs: the version line, the method, the
 * path with its query, the timestamp, the nonce, and the SHA-256 of the body
 * in hex, joined by newlines.
 */
export function canonicalMessage(req: SignedRequest): Uint8Array {
  const text = [MESSAGE_VERSION, req.method.toUpperCase(), req.path, String(req.timestamp), req.nonce, req.bodySha256].join('\n');
  return new TextEncoder().encode(text);
}

/** The lower-case hex SHA-256 of some bytes, as a signed message carries a body. */
export function sha256Hex(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

/** Whether `signature` is the ML-DSA-65 signature of `message` under `publicKey`. */
export function verifySignature(publicKey: Uint8Array, message: Uint8Array, signature: Uint8Array): boolean {
  try {
    return ml_dsa65.verify(signature, message, publicKey);
  } catch {
    // A malformed signature or key is a failed verification, not a server error.
    return false;
  }
}

/** Signs a request; the plugins do this in Java, and the tests do it here. */
export function signRequest(seed: Uint8Array, req: SignedRequest): Uint8Array {
  return ml_dsa65.sign(canonicalMessage(req), ml_dsa65.keygen(seed).secretKey);
}
