import type { AwilixContainer } from "awilix";
import {
	asClass,
	asFunction,
	asValue,
	createContainer,
	InjectionMode,
} from "awilix";
import type { Logger } from "pino";
import type { DataSource } from "typeorm";
import type { ServiceConfig } from "./config.ts";
import type { IDatabaseProbe } from "./database.ts";
import { createDataSource, DatabaseProbe } from "./database.ts";
import { createLogger } from "./logger.ts";
import type { IConversionService } from "./services/conversion-service.ts";
import { ConversionService } from "./services/conversion-service.ts";
import type { IMeasurementService } from "./services/measurement-service.ts";
import { MeasurementService } from "./services/measurement-service.ts";
import type { VersionInfo } from "./version.ts";

export interface Cradle {
	config: ServiceConfig;
	version: VersionInfo;
	logger: Logger;
	dataSource: DataSource;
	databaseProbe: IDatabaseProbe;
	conversionService: IConversionService;
	measurementService: IMeasurementService;
}

/** The composition root: the only place that knows which implementation backs which name. */
export function buildContainer(
	config: ServiceConfig,
	version: VersionInfo,
): AwilixContainer<Cradle> {
	const container: AwilixContainer<Cradle> = createContainer<Cradle>({
		injectionMode: InjectionMode.PROXY,
		strict: true,
	});
	container.register({
		config: asValue(config),
		version: asValue(version),
		logger: asFunction(
			({ config: { log } }: Cradle): Logger => createLogger(log),
		).singleton(),
		dataSource: asFunction(
			({ config: { database } }: Cradle): DataSource =>
				createDataSource(database),
		)
			.singleton()
			.disposer(async (dataSource: DataSource): Promise<void> => {
				if (dataSource.isInitialized) {
					await dataSource.destroy();
				}
			}),
		databaseProbe: asClass(DatabaseProbe).singleton(),
		conversionService: asClass(ConversionService).singleton(),
		measurementService: asClass(MeasurementService).singleton(),
	});
	return container;
}
