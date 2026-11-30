import { DataSource } from "typeorm";
import type { DatabaseConfig } from "./config.ts";
import type { Cradle } from "./container.ts";
import { jobEntity } from "./entities/job.ts";
import { placeEntity } from "./entities/place.ts";
import { CreatePlaces1795996800000 } from "./migrations/1795996800000-create-places.ts";
import { CreateJobs1796000400000 } from "./migrations/1796000400000-create-jobs.ts";

/** Entities and migrations are listed here: the service ships as one bundle, where globs find nothing. */
export function createDataSource(config: DatabaseConfig): DataSource {
	return new DataSource({
		type: "postgres",
		host: config.host,
		port: config.port,
		database: config.name,
		username: config.user,
		password: config.password,
		connectTimeoutMS: config.connect_timeout_ms,
		synchronize: false,
		entities: [placeEntity, jobEntity],
		migrations: [CreatePlaces1795996800000, CreateJobs1796000400000],
		migrationsTransactionMode: "each",
	});
}

/** Connects and applies the pending migrations, each in its own transaction. */
export async function migrateDatabase(dataSource: DataSource): Promise<void> {
	await dataSource.initialize();
	await dataSource.runMigrations();
}

export interface IDatabaseProbe {
	/** Resolves when the database answers a query in time; rejects otherwise. */
	check(): Promise<void>;
}

/** Queries through the data source that startup connected. */
export class DatabaseProbe implements IDatabaseProbe {
	private readonly dataSource: DataSource;
	private readonly timeoutMs: number;

	public constructor({ dataSource, config }: Cradle) {
		this.dataSource = dataSource;
		this.timeoutMs = config.database.readiness_timeout_ms;
	}

	public async check(): Promise<void> {
		let timer: Timer | undefined;
		const timeout: Promise<never> = new Promise<never>(
			(_resolve: unknown, reject: (reason: Error) => void): void => {
				timer = setTimeout((): void => {
					reject(
						new Error(
							`Database did not answer within ${String(this.timeoutMs)} ms.`,
						),
					);
				}, this.timeoutMs);
			},
		);
		try {
			await Promise.race([this.dataSource.query("SELECT 1"), timeout]);
		} finally {
			clearTimeout(timer);
		}
	}
}
