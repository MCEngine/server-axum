import { describe, expect, it } from 'vitest';
import { DummyDriver, Kysely, PostgresAdapter, PostgresIntrospector, PostgresQueryCompiler } from 'kysely';
import { postgresParser } from '../src/db/dialect.js';
import { dialectTypes, migrations } from '../src/db/index.js';

describe('PostgreSQL', () => {
  it('never gives a boolean column a number, which PostgreSQL refuses', async () => {
    const statements: string[] = [];
    const db = new Kysely<unknown>({
      dialect: {
        createAdapter: () => new PostgresAdapter(),
        createDriver: () => new DummyDriver(),
        createIntrospector: (inner) => new PostgresIntrospector(inner),
        createQueryCompiler: () => new PostgresQueryCompiler(),
      },
      log: (event) => void statements.push(event.query.sql),
    });
    for (const migration of Object.values(migrations(dialectTypes('postgresql')))) await migration.up(db);

    expect(statements.join('\n')).toContain('"is_primary" boolean default false');
    expect(statements.filter((s) => /boolean default \d|\bis_\w+"? = \d/.test(s))).toEqual([]);
  });

  it('reads a bigint as a number and leaves JSON as text, as the other drivers do', () => {
    expect(postgresParser(20)!('309')).toBe(309);
    expect(postgresParser(3802)!('{"handle":"acme"}')).toBe('{"handle":"acme"}');
    expect(postgresParser(16)).toBeUndefined();
  });
});
