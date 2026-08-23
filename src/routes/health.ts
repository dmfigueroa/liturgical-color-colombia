import type { FastifyInstance } from 'fastify';
import type { CalendarService } from '../services/calendar-service.ts';

export function registerHealthRoutes(
  app: FastifyInstance,
  calendars: CalendarService,
): void {
  app.get('/health', () => ({ status: 'ok' }));
  app.get('/readiness', async (_request, reply) => {
    const calendar = calendars.getStored();
    if (!calendar) return reply.code(503).send({ status: 'not-ready' });
    return {
      status: 'ready',
      calendar: {
        validFrom: calendar.validFrom,
        validThrough: calendar.validThrough,
        fetchedAt: calendar.fetchedAt,
      },
    };
  });
}
