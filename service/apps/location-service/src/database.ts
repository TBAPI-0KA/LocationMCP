import { DataSource } from "typeorm";
import type { DatabaseConfig } from "./config.ts";
import type { Cradle } from "./container.ts";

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
	});
}

export interface IDatabaseProbe {
	/** Resolves when the database answers a query in time; rejects otherwise. */
	check(): Promise<void>;
}

/** Connects lazily, so the service can start and report readiness while the database is still down. */
export class DatabaseProbe implements IDatabaseProbe {
	private readonly dataSource: DataSource;
	private readonly timeoutMs: number;
	private initialization: Promise<DataSource> | undefined;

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
			await Promise.race([this.query(), timeout]);
		} finally {
			clearTimeout(timer);
		}
	}

	private async query(): Promise<void> {
		if (!this.dataSource.isInitialized) {
			this.initialization ??= this.dataSource.initialize().finally((): void => {
				this.initialization = undefined;
			});
			await this.initialization;
		}
		await this.dataSource.query("SELECT 1");
	}
}
