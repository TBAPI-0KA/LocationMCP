import { join } from "node:path";
import type { EventPayloads } from "@location-mcp/contracts";
import type { AwilixContainer } from "awilix";
import { asValue } from "awilix";
import type { DestinationStream } from "pino";
import type { ServiceConfig } from "../src/config.ts";
import { loadConfig } from "../src/config.ts";
import type { Cradle } from "../src/container.ts";
import { buildContainer } from "../src/container.ts";
import type { IDatabaseProbe } from "../src/database.ts";
import { createLogger } from "../src/logger.ts";
import type { IConversionService } from "../src/services/conversion-service.ts";
import type {
	IEventBus,
	ISubscription,
	PublishedEventType,
} from "../src/services/event-bus.ts";
import type { IJobService } from "../src/services/job-service.ts";
import type { IMeasurementService } from "../src/services/measurement-service.ts";
import type { IPlaceService } from "../src/services/place-service.ts";
import type { VersionInfo } from "../src/version.ts";
import { DEV_VERSION } from "../src/version.ts";

export const SERVICE_ROOT: string = join(import.meta.dir, "..", "..", "..");
export const REPO_ROOT: string = join(SERVICE_ROOT, "..");

export const BASE_CONFIG: ServiceConfig = {
	http: {
		host: "127.0.0.1",
		port: 0,
		shutdown_grace_ms: 1000,
		max_body_bytes: 1048576,
		idle_timeout_ms: 30000,
	},
	database: {
		host: "127.0.0.1",
		port: 43262,
		name: "location_test",
		user: "location",
		password: "location",
		connect_timeout_ms: 1000,
		readiness_timeout_ms: 1000,
	},
	log: { level: "info" },
	jobs: {
		max_points: 100,
		concurrency: 2,
		point_delay_ms: 0,
		progress_interval_ms: 100,
	},
};

export function loadTestConfig(): Promise<ServiceConfig> {
	return loadConfig(join(REPO_ROOT, "config", "location-service.test.toml"));
}

export interface TestContainerOptions {
	config?: ServiceConfig;
	version?: VersionInfo;
	databaseProbe?: IDatabaseProbe;
	eventBus?: IEventBus;
	conversionService?: IConversionService;
	measurementService?: IMeasurementService;
	placeService?: IPlaceService;
	jobService?: IJobService;
}

export interface TestContainer {
	container: AwilixContainer<Cradle>;
	/** Parsed JSON log lines written so far. */
	logs: Record<string, unknown>[];
}

/** A container whose logger writes to memory and whose parts can be replaced. */
export function createTestContainer(
	options: TestContainerOptions = {},
): TestContainer {
	const config: ServiceConfig = options.config ?? BASE_CONFIG;
	const logs: Record<string, unknown>[] = [];
	const destination: DestinationStream = {
		write(line: string): void {
			logs.push(JSON.parse(line) as Record<string, unknown>);
		},
	};
	const container: AwilixContainer<Cradle> = buildContainer(
		config,
		options.version ?? DEV_VERSION,
	);
	container.register({
		logger: asValue(createLogger(config.log, destination)),
	});
	if (options.databaseProbe !== undefined) {
		container.register({ databaseProbe: asValue(options.databaseProbe) });
	}
	if (options.eventBus !== undefined) {
		container.register({ eventBus: asValue(options.eventBus) });
	}
	if (options.conversionService !== undefined) {
		container.register({
			conversionService: asValue(options.conversionService),
		});
	}
	if (options.measurementService !== undefined) {
		container.register({
			measurementService: asValue(options.measurementService),
		});
	}
	if (options.placeService !== undefined) {
		container.register({ placeService: asValue(options.placeService) });
	}
	if (options.jobService !== undefined) {
		container.register({ jobService: asValue(options.jobService) });
	}
	return { container, logs };
}

/** A published event: its type and its payload. */
export type Published = [PublishedEventType, EventPayloads[PublishedEventType]];

export interface RecordingEventBus {
	eventBus: IEventBus;
	/** What was published so far, in order. */
	published: Published[];
}

/** An event bus that records what is published; its subscriptions end at once. */
export function recordingEventBus(): RecordingEventBus {
	const published: Published[] = [];
	return {
		eventBus: {
			publish: (
				type: PublishedEventType,
				data: EventPayloads[PublishedEventType],
			): void => {
				published.push([type, data]);
			},
			subscribe: (): ISubscription => ({
				ended: Promise.resolve(),
				cancel: (): void => undefined,
			}),
			close: (): void => undefined,
		},
		published,
	};
}

/** The reason the promise rejects with; fails when it resolves. */
export async function rejectionOf(promise: Promise<unknown>): Promise<unknown> {
	try {
		await promise;
	} catch (error: unknown) {
		return error;
	}
	throw new Error("Expected the promise to reject.");
}

/** Polls until the condition holds, failing at the deadline instead of sleeping a fixed time. */
export async function waitFor(
	condition: () => boolean | Promise<boolean>,
	timeoutMs: number = 5000,
): Promise<void> {
	const deadline: number = Date.now() + timeoutMs;
	while (!(await condition())) {
		if (Date.now() > deadline) {
			throw new Error(`Condition not met within ${String(timeoutMs)} ms.`);
		}
		await Bun.sleep(25);
	}
}
