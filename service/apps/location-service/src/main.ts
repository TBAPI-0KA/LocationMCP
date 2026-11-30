import type { AwilixContainer } from "awilix";
import type { ServiceConfig } from "./config.ts";
import { ConfigError, loadConfig, parseConfigPath } from "./config.ts";
import type { Cradle } from "./container.ts";
import { buildContainer } from "./container.ts";
import { migrateDatabase } from "./database.ts";
import type { IRunningService } from "./service.ts";
import { startService } from "./service.ts";
import type { VersionInfo } from "./version.ts";
import { readVersion } from "./version.ts";

let config: ServiceConfig;
try {
	config = await loadConfig(parseConfigPath(Bun.argv.slice(2)));
} catch (error: unknown) {
	if (error instanceof ConfigError) {
		console.error(error.message);
		process.exit(1);
	}
	throw error;
}

const version: VersionInfo = await readVersion(import.meta.dir);
const container: AwilixContainer<Cradle> = buildContainer(config, version);

/** Runs a step of startup; its failure is fatal: logged, and the process exits with status 1. */
async function startupStep(
	failure: string,
	step: () => Promise<void>,
): Promise<void> {
	try {
		await step();
	} catch (error: unknown) {
		container.cradle.logger.fatal({ err: error }, failure);
		process.exit(1);
	}
}

await startupStep(
	"Database migration failed",
	(): Promise<void> => migrateDatabase(container.cradle.dataSource),
);
await startupStep(
	"Job recovery failed",
	(): Promise<void> => container.cradle.jobRunner.failInterrupted(),
);
const service: IRunningService = startService(container);
container.cradle.logger.info(
	{ host: config.http.host, port: service.port, version: version.commit },
	"Listening",
);
// Only now: had listening failed, these jobs would have been left running, not queued.
await startupStep(
	"Job recovery failed",
	(): Promise<void> => container.cradle.jobRunner.resumeQueued(),
);

for (const signal of ["SIGINT", "SIGTERM"] as const) {
	process.once(signal, (): void => {
		container.cradle.logger.info({ signal }, "Shutting down");
		void service.shutdown().then(
			(): void => {
				process.exit(0);
			},
			(error: unknown): void => {
				container.cradle.logger.fatal({ err: error }, "Shutdown failed");
				process.exit(1);
			},
		);
	});
}
