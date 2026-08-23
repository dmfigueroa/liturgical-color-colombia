import { mkdir, open, readFile, rename } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import {
  liturgicalCalendarSchema,
  type StoredLiturgicalCalendar,
} from '../domain/calendar.ts';
import type { CalendarCacheRepository } from './calendar-cache-repository.ts';

export class FilesystemCalendarCacheRepository implements CalendarCacheRepository {
  readonly filePath: string;
  constructor(dataDir: string) {
    this.filePath = join(dataDir, 'calendar.json');
  }

  async load(): Promise<StoredLiturgicalCalendar | null> {
    try {
      return liturgicalCalendarSchema.parse(
        JSON.parse(await readFile(this.filePath, 'utf8')) as unknown,
      );
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null;
      throw error;
    }
  }

  async save(calendar: StoredLiturgicalCalendar): Promise<void> {
    const valid = liturgicalCalendarSchema.parse(calendar);
    const directory = dirname(this.filePath);
    await mkdir(directory, { recursive: true });
    const temporary = `${this.filePath}.${process.pid}.${Date.now()}.tmp`;
    const handle = await open(temporary, 'wx', 0o600);
    try {
      await handle.writeFile(`${JSON.stringify(valid, null, 2)}\n`);
      await handle.sync();
    } finally {
      await handle.close();
    }
    await rename(temporary, this.filePath);
    const directoryHandle = await open(directory, 'r');
    try {
      await directoryHandle.sync();
    } finally {
      await directoryHandle.close();
    }
  }
}
