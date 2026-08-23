import Fastify from 'fastify';
import { createServices } from './bootstrap.ts';
import { loadConfig } from './config/env.ts';

const config = loadConfig();
const loggerApp = Fastify({ logger: { level: config.LOG_LEVEL } });
const { refresh } = await createServices(config, loggerApp.log);
const success = await refresh.refresh();
await loggerApp.close();
if (!success) process.exitCode = 1;
