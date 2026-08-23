import type { RefreshService } from '../services/refresh-service.ts';

export class CalendarRefreshScheduler {
  private timer?: NodeJS.Timeout;
  private refreshedOn: string | null = null;
  private readonly refresh: RefreshService;
  private readonly now: () => Date;
  constructor(refresh: RefreshService, now: () => Date = () => new Date()) {
    this.refresh = refresh;
    this.now = now;
  }
  start(): void {
    this.timer = setInterval(
      () => {
        void this.tick();
      },
      15 * 60 * 1000,
    );
    this.timer.unref();
    void this.tick();
  }
  stop(): void {
    if (this.timer) clearInterval(this.timer);
  }
  private async tick(): Promise<void> {
    const parts = new Intl.DateTimeFormat('en-CA', {
      timeZone: 'America/Bogota',
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      hourCycle: 'h23',
    }).formatToParts(this.now());
    const get = (type: Intl.DateTimeFormatPartTypes): string =>
      parts.find((part) => part.type === type)?.value ?? '';
    const date = `${get('year')}-${get('month')}-${get('day')}`;
    if (get('hour') === '03' && this.refreshedOn !== date) {
      this.refreshedOn = date;
      await this.refresh.refresh();
    }
  }
}
