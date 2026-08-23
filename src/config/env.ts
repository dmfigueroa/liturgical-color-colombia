import { z } from 'zod';

const schema = z.object({
  HOST: z.string().default('0.0.0.0'),
  PORT: z.coerce.number().int().min(1).max(65535).default(3000),
  DATA_DIR: z.string().default('/data'),
  LOG_LEVEL: z.string().default('info'),
  ORDO_API_URL: z
    .url()
    .default(
      'https://74j2tngwfd.execute-api.us-east-1.amazonaws.com/api-app/ediciones/obtener-contenido-principal',
    ),
  ORDO_API_KEY: z.string().min(1),
  ORDO_API_TOKEN: z.string().min(1),
  ORDO_API_NAME: z.string().default('APP-ORDO'),
  ORDO_TIMEOUT_MS: z.coerce.number().int().positive().default(15000),
});
export type AppConfig = z.infer<typeof schema>;
export function loadConfig(
  environment: NodeJS.ProcessEnv = process.env,
): AppConfig {
  return schema.parse(environment);
}
