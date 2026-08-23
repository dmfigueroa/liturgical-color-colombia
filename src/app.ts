import Fastify, { type FastifyInstance } from 'fastify';
import type { CalendarService } from './services/calendar-service.ts';
import { registerCalendarRoutes } from './routes/calendar.ts';
import { registerHealthRoutes } from './routes/health.ts';

export function buildApp(
  calendars: CalendarService,
  options: { logger?: boolean | object } = {},
): FastifyInstance {
  const app = Fastify({ logger: options.logger ?? false });
  registerHealthRoutes(app, calendars);
  registerCalendarRoutes(app, calendars);
  return app;
}
