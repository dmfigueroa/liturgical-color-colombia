import { readFile } from 'node:fs/promises';
import { describe, expect, it } from 'vitest';

describe('local startup scripts', () => {
  it('loads the local env file without requiring the tsx watch IPC server', async () => {
    const packageJson = JSON.parse(
      await readFile(new URL('../package.json', import.meta.url), 'utf8'),
    ) as {
      scripts: Record<string, string>;
    };

    expect(packageJson.scripts.dev).toBe('node --env-file=.env src/server.ts');
    expect(packageJson.scripts.start).toBe(
      'node --env-file-if-exists=.env dist/server.js',
    );
  });
});
