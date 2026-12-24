import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';
import { createHash } from 'node:crypto';
import { afterEach, describe, expect, it } from 'vitest';
import { createDiskStorage, createMemoryStorage, readObject, StorageLimitError } from '../src/storage/index.js';

const bytes = Buffer.from('a world folder, zipped');
const sha = createHash('sha256').update(bytes).digest('hex');

describe('putStream', () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  const disk = () => {
    const dir = mkdtempSync(join(tmpdir(), 'mcpm-storage-'));
    dirs.push(dir);
    return { dir, storage: createDiskStorage(dir) };
  };

  it('stores a stream with its size and hash on disk and in memory', async () => {
    for (const storage of [disk().storage, createMemoryStorage()]) {
      const stored = await storage.putStream(Readable.from([bytes.subarray(0, 5), bytes.subarray(5)]), 1024);
      expect(stored).toMatchObject({ sizeBytes: bytes.length, sha256: sha });
      expect(await readObject(storage, stored.key)).toEqual(bytes);
    }
  });

  it('refuses a stream past the limit and keeps no file', async () => {
    const { dir, storage } = disk();
    await expect(storage.putStream(Readable.from([bytes]), 4)).rejects.toBeInstanceOf(StorageLimitError);
    const leftover = readdirSync(dir, { recursive: true, withFileTypes: true }).filter((e) => e.isFile());
    expect(leftover).toEqual([]);
  });
});
