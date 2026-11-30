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
import type { IJobRepository } from "./repositories/job-repository.ts";
import { JobRepository } from "./repositories/job-repository.ts";
import type { IPlaceRepository } from "./repositories/place-repository.ts";
import { PlaceRepository } from "./repositories/place-repository.ts";
import type { IConversionService } from "./services/conversion-service.ts";
import { ConversionService } from "./services/conversion-service.ts";
import type { IEventBus } from "./services/event-bus.ts";
import { EventBus } from "./services/event-bus.ts";
import type { IJobRunner } from "./services/job-runner.ts";
import { JobRunner } from "./services/job-runner.ts";
import type { IJobService } from "./services/job-service.ts";
import { JobService } from "./services/job-service.ts";
import type { IMeasurementService } from "./services/measurement-service.ts";
import { MeasurementService } from "./services/measurement-service.ts";
import type { IPlaceService } from "./services/place-service.ts";
import { PlaceService } from "./services/place-service.ts";
import type { VersionInfo } from "./version.ts";

export interface Cradle {
	config: ServiceConfig;
	version: VersionInfo;
	logger: Logger;
	dataSource: DataSource;
	databaseProbe: IDatabaseProbe;
	eventBus: IEventBus;
	conversionService: IConversionService;
	measurementService: IMeasurementService;
	placeRepository: IPlaceRepository;
	placeService: IPlaceService;
	jobRepository: IJobRepository;
	jobRunner: IJobRunner;
	jobService: IJobService;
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
		eventBus: asClass(EventBus).singleton(),
		conversionService: asClass(ConversionService).singleton(),
		measurementService: asClass(MeasurementService).singleton(),
		placeRepository: asClass(PlaceRepository).singleton(),
		placeService: asClass(PlaceService).singleton(),
		jobRepository: asClass(JobRepository).singleton(),
		jobRunner: asClass(JobRunner).singleton(),
		jobService: asClass(JobService).singleton(),
	});
	return container;
}
