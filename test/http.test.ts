import { beforeEach, describe, expect, it } from 'vitest';
import { buildApp } from '../src/app.ts';
import { CalendarService } from '../src/services/calendar-service.ts';
import type { CalendarCacheRepository } from '../src/repositories/calendar-cache-repository.ts';
import type { StoredLiturgicalCalendar } from '../src/domain/calendar.ts';

const stored: StoredLiturgicalCalendar = {
  calendar: 'colombia-cec',
  timezone: 'America/Bogota',
  fetchedAt: '2026-08-22T13:00:00.000Z',
  validFrom: '2026-08-22',
  validThrough: '2026-08-23',
  days: [
    {
      date: '2026-08-22',
      season: 'II TIEMPO ORDINARIO',
      celebration: {
        rank: 'Memoria obligatoria',
        names: ['Bienaventurada Virgen María'],
      },
      colors: { primary: 'white', alternatives: [], sourceLabel: 'Blanco' },
      evening: { transitionsToNextDay: true, reason: 'first-vespers' },
    },
    {
      date: '2026-08-23',
      season: 'II TIEMPO ORDINARIO',
      celebration: { rank: null, names: [] },
      colors: { primary: 'green', alternatives: [], sourceLabel: 'Verde' },
      evening: { transitionsToNextDay: false, reason: null },
    },
  ],
};

describe('HTTP API', () => {
  let service: CalendarService;
  beforeEach(async () => {
    const repository: CalendarCacheRepository = {
      load: async () => stored,
      save: async () => undefined,
    };
    service = new CalendarService(
      repository,
      () => new Date('2026-08-22T14:00:00Z'),
    );
    await service.initialize();
  });
  it('reports liveness and cached readiness', async () => {
    const app = buildApp(service);
    expect((await app.inject({ url: '/health' })).json()).toEqual({
      status: 'ok',
    });
    const ready = await app.inject({ url: '/readiness' });
    expect(ready.statusCode).toBe(200);
    expect(ready.json().status).toBe('ready');
    await app.close();
  });
  it('serves the normalized calendar and honors If-None-Match', async () => {
    const app = buildApp(service);
    const first = await app.inject({ url: '/v1/calendar' });
    expect(first.statusCode).toBe(200);
    expect(first.json().days).toHaveLength(2);
    expect(first.headers['cache-control']).toContain('stale-if-error=604800');
    const conditional = await app.inject({
      url: '/v1/calendar',
      headers: { 'if-none-match': first.headers.etag! },
    });
    expect(conditional.statusCode).toBe(304);
    expect(conditional.body).toBe('');
    await app.close();
  });
  it('serves a day and distinguishes invalid and absent dates', async () => {
    const app = buildApp(service);
    expect(
      (await app.inject({ url: '/v1/calendar/2026-08-22' })).json().colors
        .primary,
    ).toBe('white');
    expect(
      (await app.inject({ url: '/v1/calendar/2026-02-30' })).statusCode,
    ).toBe(400);
    expect(
      (await app.inject({ url: '/v1/calendar/2026-08-24' })).statusCode,
    ).toBe(404);
    await app.close();
  });

  it('serves today and tomorrow for wallpaper clients with conditional caching', async () => {
    const app = buildApp(service);
    const response = await app.inject({ url: '/v1/today' });
    expect(response.statusCode).toBe(200);
    expect(response.json()).toMatchObject({
      date: '2026-08-22',
      today: { date: '2026-08-22', colors: { primary: 'white' } },
      tomorrow: { date: '2026-08-23', colors: { primary: 'green' } },
    });
    const conditional = await app.inject({
      url: '/v1/today',
      headers: { 'if-none-match': response.headers.etag! },
    });
    expect(conditional.statusCode).toBe(304);
    expect(conditional.body).toBe('');
    await app.close();
  });
  it('returns unavailable readiness when there is no cache', async () => {
    const empty = new CalendarService({
      load: async () => null,
      save: async () => undefined,
    });
    await empty.initialize();
    const app = buildApp(empty);
    expect((await app.inject({ url: '/readiness' })).statusCode).toBe(503);
    expect((await app.inject({ url: '/v1/today' })).statusCode).toBe(503);
    await app.close();
  });
});
