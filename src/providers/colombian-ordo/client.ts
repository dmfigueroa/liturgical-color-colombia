import type { CalendarProvider } from '../calendar-provider.ts';
import type { StoredLiturgicalCalendar } from '../../domain/calendar.ts';
import { cecResponseSchema } from './schema.ts';
import { normalizeCecCalendar } from './normalizer.ts';

export interface OrdoClientConfig {
  url: string;
  apiKey: string;
  apiToken: string;
  apiName: string;
  timeoutMs: number;
}

export class ColombianOrdoClient implements CalendarProvider {
  private readonly config: OrdoClientConfig;
  private readonly fetcher: typeof fetch;
  constructor(config: OrdoClientConfig, fetcher: typeof fetch = fetch) {
    this.config = config;
    this.fetcher = fetcher;
  }
  async fetchCalendar(): Promise<StoredLiturgicalCalendar> {
    try {
      const response = await this.fetcher(this.config.url, {
        headers: {
          'Content-Type': 'application/json',
          'API-KEY': this.config.apiKey,
          'API-TOKEN': this.config.apiToken,
          'API-NAME': this.config.apiName,
        },
        signal: AbortSignal.timeout(this.config.timeoutMs),
      });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const raw = JSON.parse(await response.text()) as unknown;
      return normalizeCecCalendar(
        cecResponseSchema.parse(raw),
        new Date().toISOString(),
      );
    } catch (error) {
      const reason = error instanceof Error ? error.name : 'unknown error';
      throw new Error(`CEC calendar refresh failed (${reason})`);
    }
  }
}
