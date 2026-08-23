import Fastify from 'fastify';
import { buildApp } from './app.ts';
import { createServices } from './bootstrap.ts';
import { loadConfig } from './config/env.ts';
import { CalendarRefreshScheduler } from './scheduler/calendar-refresh-scheduler.ts';

const config = loadConfig();
const bootstrapLogger = Fastify({ logger: { level: config.LOG_LEVEL } }).log;
const { calendars, refresh } = await createServices(config, bootstrapLogger);
const app = buildApp(calendars, { logger: { level: config.LOG_LEVEL } });
const scheduler = new CalendarRefreshScheduler(refresh);
if (calendars.needsRefresh()) void refresh.refresh();
scheduler.start();
const shutdown = async (): Promise<void> => {
  scheduler.stop();
  await app.close();
};
process.once('SIGTERM', () => {
  void shutdown();
});
process.once('SIGINT', () => {
  void shutdown();
});
await app.listen({ host: config.HOST, port: config.PORT });
