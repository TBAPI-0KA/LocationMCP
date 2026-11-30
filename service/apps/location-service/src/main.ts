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
try {
	await migrateDatabase(container.cradle.dataSource);
} catch (error: unknown) {
	container.cradle.logger.fatal({ err: error }, "Database migration failed");
	process.exit(1);
}
await container.cradle.jobRunner.recover();
const service: IRunningService = startService(container);
container.cradle.logger.info(
	{ host: config.http.host, port: service.port, version: version.commit },
	"Listening",
);

for (const signal of ["SIGINT", "SIGTERM"] as const) {
	process.once(signal, (): void => {
		container.cradle.logger.info({ signal }, "Shutting down");
		void service.shutdown().then((): void => {
			process.exit(0);
		});
	});
}
