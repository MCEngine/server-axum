import type { IncomingMessage } from 'node:http';

const RAW_BODY = Symbol('rawBody');

type WithRawBody = IncomingMessage & { [RAW_BODY]?: Buffer };

/** The `verify` hook of `express.json`: keeps the exact bytes a body arrived as. */
export function keepRawBody(req: IncomingMessage, _res: unknown, buffer: Buffer): void {
  (req as WithRawBody)[RAW_BODY] = buffer;
}

/** The bytes a body arrived as, or an empty buffer when there was none. */
export function rawBodyOf(req: IncomingMessage): Uint8Array {
  return (req as WithRawBody)[RAW_BODY] ?? new Uint8Array(0);
}
