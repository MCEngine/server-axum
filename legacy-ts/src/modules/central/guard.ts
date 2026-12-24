import type { Request, RequestHandler } from 'express';
import { errors } from '../../errors.js';
import { rawBodyOf } from '../../http/rawBody.js';
import { grants, sha256Hex, type CentralAuthenticator, type CentralCaller, type CentralScope } from './keys/index.js';

/** The header a streamed upload declares its body's SHA-256 in, since the guard runs before the body is read. */
export const CONTENT_SHA256_HEADER = 'x-mcc-content-sha256';

/**
 * The body hash a signature covers: of the parsed JSON bytes when there were
 * any, otherwise the hash a streamed upload declares (its handler checks the
 * bytes against it), otherwise of zero bytes.
 */
function bodySha256Of(req: Request): string {
  const raw = rawBodyOf(req);
  if (raw.length > 0) return sha256Hex(raw);
  const declared = req.get(CONTENT_SHA256_HEADER);
  return declared !== undefined && /^[0-9a-f]{64}$/.test(declared) ? declared : sha256Hex(raw);
}

/** Where the guard leaves the caller for the middleware after it. */
export const CALLER_LOCAL = 'centralCaller';

/**
 * Admits a request that carries the master key, or an issued key's signature
 * with `scope` among its scopes. A game server is not a person and holds no session, so
 * this is the only credential on the central plugin routes.
 */
export function requireCentralKey(auth: CentralAuthenticator, scope: CentralScope): RequestHandler {
  return (req, res, next) => {
    auth
      .authenticate({ authorization: req.get('authorization'), method: req.method, path: req.originalUrl, bodySha256: bodySha256Of(req) })
      .then((caller: CentralCaller | undefined) => {
        if (caller === undefined) {
          next(errors.unauthorized('invalid_server_token', 'A valid central server key is required.'));
        } else if (!grants(caller.scopes, scope)) {
          next(errors.forbidden('scope_denied', `This key is not scoped to ${scope}.`, { scope }));
        } else {
          res.locals[CALLER_LOCAL] = caller;
          next();
        }
      })
      .catch(next);
  };
}
