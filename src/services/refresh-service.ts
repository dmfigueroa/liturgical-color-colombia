import type { FastifyBaseLogger } from 'fastify';
import type { CalendarProvider } from '../providers/calendar-provider.ts';
import { CalendarService } from './calendar-service.ts';

export class RefreshService {
  private running: Promise<boolean> | null = null;
  private readonly provider: CalendarProvider;
  private readonly calendars: CalendarService;
  private readonly logger: Pick<FastifyBaseLogger, 'info' | 'error'>;
  constructor(
    provider: CalendarProvider,
    calendars: CalendarService,
    logger: Pick<FastifyBaseLogger, 'info' | 'error'>,
  ) {
    this.provider = provider;
    this.calendars = calendars;
    this.logger = logger;
  }
  refresh(): Promise<boolean> {
    if (this.running) return this.running;
    this.running = this.run().finally(() => {
      this.running = null;
    });
    return this.running;
  }
  private async run(): Promise<boolean> {
    try {
      const calendar = await this.provider.fetchCalendar();
      await this.calendars.replace(calendar);
      this.logger.info(
        { validFrom: calendar.validFrom, validThrough: calendar.validThrough },
        'calendar refreshed',
      );
      return true;
    } catch (error) {
      this.logger.error(
        { err: error },
        'calendar refresh failed; retaining existing cache',
      );
      return false;
    }
  }
}
