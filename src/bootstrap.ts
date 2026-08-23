import type { FastifyBaseLogger } from 'fastify';
import type { AppConfig } from './config/env.ts';
import { ColombianOrdoClient } from './providers/colombian-ordo/client.ts';
import { FilesystemCalendarCacheRepository } from './repositories/filesystem-calendar-cache-repository.ts';
import { CalendarService } from './services/calendar-service.ts';
import { RefreshService } from './services/refresh-service.ts';

export async function createServices(
  config: AppConfig,
  logger: Pick<FastifyBaseLogger, 'info' | 'error'>,
) {
  const repository = new FilesystemCalendarCacheRepository(config.DATA_DIR);
  const calendars = new CalendarService(repository);
  await calendars.initialize();
  const provider = new ColombianOrdoClient({
    url: config.ORDO_API_URL,
    apiKey: config.ORDO_API_KEY,
    apiToken: config.ORDO_API_TOKEN,
    apiName: config.ORDO_API_NAME,
    timeoutMs: config.ORDO_TIMEOUT_MS,
  });
  return {
    calendars,
    refresh: new RefreshService(provider, calendars, logger),
  };
}
