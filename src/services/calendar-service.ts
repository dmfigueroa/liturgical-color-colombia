import type {
  LiturgicalCalendar,
  LiturgicalDay,
  StoredLiturgicalCalendar,
} from '../domain/calendar.ts';
import type { CalendarCacheRepository } from '../repositories/calendar-cache-repository.ts';

export class CalendarService {
  private calendar: StoredLiturgicalCalendar | null = null;
  private readonly repository: CalendarCacheRepository;
  private readonly now: () => Date;
  constructor(
    repository: CalendarCacheRepository,
    now: () => Date = () => new Date(),
  ) {
    this.repository = repository;
    this.now = now;
  }
  async initialize(): Promise<void> {
    this.calendar = await this.repository.load();
  }
  hasCalendar(): boolean {
    return this.calendar !== null;
  }
  getStored(): StoredLiturgicalCalendar | null {
    return this.calendar;
  }
  getCalendar(): LiturgicalCalendar | null {
    return this.calendar ? { ...this.calendar, stale: this.isStale() } : null;
  }
  getDay(date: string): LiturgicalDay | null {
    return this.calendar?.days.find((day) => day.date === date) ?? null;
  }
  getCurrentDate(): string {
    const parts = new Intl.DateTimeFormat('en-CA', {
      timeZone: 'America/Bogota',
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
    }).formatToParts(this.now());
    const get = (type: Intl.DateTimeFormatPartTypes): string =>
      parts.find((part) => part.type === type)?.value ?? '';
    return `${get('year')}-${get('month')}-${get('day')}`;
  }
  needsRefresh(): boolean {
    return !this.calendar || this.ageMs() > 24 * 60 * 60 * 1000;
  }
  isStale(): boolean {
    return !!this.calendar && this.ageMs() > 48 * 60 * 60 * 1000;
  }
  async replace(calendar: StoredLiturgicalCalendar): Promise<void> {
    await this.repository.save(calendar);
    this.calendar = calendar;
  }
  private ageMs(): number {
    return this.calendar
      ? this.now().getTime() - new Date(this.calendar.fetchedAt).getTime()
      : Infinity;
  }
}
