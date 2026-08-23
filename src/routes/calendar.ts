import { createHash } from 'node:crypto';
import type { FastifyInstance, FastifyReply, FastifyRequest } from 'fastify';
import type { CalendarService } from '../services/calendar-service.ts';

const DATE = /^\d{4}-\d{2}-\d{2}$/;
function validDate(value: string): boolean {
  if (!DATE.test(value)) return false;
  const parsed = new Date(`${value}T00:00:00Z`);
  return (
    !Number.isNaN(parsed.valueOf()) &&
    parsed.toISOString().slice(0, 10) === value
  );
}
function etag(value: unknown): string {
  return `"${createHash('sha256').update(JSON.stringify(value)).digest('base64url')}"`;
}
function cache(reply: FastifyReply, tag: string): void {
  reply
    .header('ETag', tag)
    .header('Cache-Control', 'public, max-age=3600, stale-if-error=604800');
}
function matches(request: FastifyRequest, tag: string): boolean {
  return (
    request.headers['if-none-match']
      ?.split(',')
      .map((part) => part.trim())
      .includes(tag) ?? false
  );
}

function nextDate(date: string): string {
  const value = new Date(`${date}T00:00:00Z`);
  value.setUTCDate(value.getUTCDate() + 1);
  return value.toISOString().slice(0, 10);
}

export function registerCalendarRoutes(
  app: FastifyInstance,
  calendars: CalendarService,
): void {
  app.get('/v1/today', async (request, reply) => {
    if (!calendars.hasCalendar()) {
      return reply.code(503).send({ error: 'calendar_unavailable' });
    }
    const date = calendars.getCurrentDate();
    const today = calendars.getDay(date);
    const tomorrow = calendars.getDay(nextDate(date));
    if (!today || !tomorrow) {
      return reply.code(404).send({ error: 'date_not_cached' });
    }
    const response = { date, today, tomorrow };
    const tag = etag(response);
    cache(reply, tag);
    if (matches(request, tag)) return reply.code(304).send();
    return response;
  });

  app.get('/v1/calendar', async (request, reply) => {
    const calendar = calendars.getCalendar();
    if (!calendar)
      return reply.code(503).send({ error: 'calendar_unavailable' });
    const contentIdentity = {
      calendar: calendar.calendar,
      timezone: calendar.timezone,
      validFrom: calendar.validFrom,
      validThrough: calendar.validThrough,
      days: calendar.days,
    };
    const tag = etag(contentIdentity);
    cache(reply, tag);
    if (matches(request, tag)) return reply.code(304).send();
    return calendar;
  });
  app.get<{ Params: { date: string } }>(
    '/v1/calendar/:date',
    async (request, reply) => {
      if (!validDate(request.params.date))
        return reply.code(400).send({ error: 'invalid_date' });
      const day = calendars.getDay(request.params.date);
      if (!day) return reply.code(404).send({ error: 'date_not_cached' });
      const tag = etag(day);
      cache(reply, tag);
      if (matches(request, tag)) return reply.code(304).send();
      return day;
    },
  );
}
