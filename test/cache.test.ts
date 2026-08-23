import { mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { FilesystemCalendarCacheRepository } from '../src/repositories/filesystem-calendar-cache-repository.ts';
import { CalendarService } from '../src/services/calendar-service.ts';
import { RefreshService } from '../src/services/refresh-service.ts';
import type { StoredLiturgicalCalendar } from '../src/domain/calendar.ts';

const calendar: StoredLiturgicalCalendar = {
  calendar: 'colombia-cec',
  timezone: 'America/Bogota',
  fetchedAt: '2026-08-22T13:00:00.000Z',
  validFrom: '2026-08-19',
  validThrough: '2026-08-22',
  days: [
    {
      date: '2026-08-19',
      season: null,
      celebration: { rank: null, names: [] },
      colors: { primary: 'green', alternatives: [], sourceLabel: 'Verde' },
      evening: { transitionsToNextDay: false, reason: null },
    },
  ],
};

describe('calendar cache', () => {
  it('loads the calendar after process restart', async () => {
    const directory = await mkdtemp(join(tmpdir(), 'ordo-cache-'));
    await new FilesystemCalendarCacheRepository(directory).save(calendar);
    expect(
      await new FilesystemCalendarCacheRepository(directory).load(),
    ).toEqual(calendar);
  });

  it('does not replace an existing calendar after provider failure', async () => {
    const directory = await mkdtemp(join(tmpdir(), 'ordo-cache-'));
    const repository = new FilesystemCalendarCacheRepository(directory);
    await repository.save(calendar);
    const service = new CalendarService(repository);
    await service.initialize();
    const refresh = new RefreshService(
      {
        fetchCalendar: vi
          .fn()
          .mockRejectedValue(new Error('secret URL detail')),
      },
      service,
      { info: vi.fn(), error: vi.fn() },
    );
    expect(await refresh.refresh()).toBe(false);
    expect(await repository.load()).toEqual(calendar);
  });

  it('atomically replaces the calendar after a successful refresh', async () => {
    const directory = await mkdtemp(join(tmpdir(), 'ordo-cache-'));
    const repository = new FilesystemCalendarCacheRepository(directory);
    const service = new CalendarService(repository);
    await service.initialize();
    const refresh = new RefreshService(
      { fetchCalendar: vi.fn().mockResolvedValue(calendar) },
      service,
      { info: vi.fn(), error: vi.fn() },
    );
    expect(await refresh.refresh()).toBe(true);
    expect(await repository.load()).toEqual(calendar);
  });
});
