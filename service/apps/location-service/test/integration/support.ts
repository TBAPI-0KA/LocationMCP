import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { ServiceConfig } from "../../src/config.ts";
import type { Cradle } from "../../src/container.ts";
import { migrateDatabase } from "../../src/database.ts";
import type { TestContainer, TestContainerOptions } from "../support.ts";
import { createTestContainer, loadTestConfig } from "../support.ts";

/**
 * A container on location_test, connected, with every migration applied; with the changes to
 * the jobs section of the test configuration and the parts replaced.
 */
export async function migratedContainer(
	jobs: Partial<ServiceConfig["jobs"]> = {},
	options: Omit<TestContainerOptions, "config"> = {},
): Promise<AwilixContainer<Cradle>> {
	const config: ServiceConfig = await loadTestConfig();
	const { container }: TestContainer = createTestContainer({
		...options,
		config: { ...config, jobs: { ...config.jobs, ...jobs } },
	});
	await migrateDatabase(container.cradle.dataSource);
	return container;
}

/** Runs the startup steps of the job runner in the order main.ts does: fail the interrupted, then resume the queued. */
export async function recoverJobs(
	container: AwilixContainer<Cradle>,
): Promise<void> {
	await container.cradle.jobRunner.failInterrupted();
	await container.cradle.jobRunner.resumeQueued();
}

/** Empties the table of every entity, so that no test sees the data of another. */
export async function emptyTables(dataSource: DataSource): Promise<void> {
	for (const metadata of dataSource.entityMetadatas) {
		await dataSource.getRepository(metadata.target).clear();
	}
}

/** The names of the migrations the database records as applied, in order. */
export async function appliedMigrations(
	dataSource: DataSource,
): Promise<string[]> {
	const rows: { name: string }[] = await dataSource.query<{ name: string }[]>(
		`SELECT "name" FROM "migrations" ORDER BY "id"`,
	);
	return rows.map((row: { name: string }): string => row.name);
}

/** Whether the table exists in the connected database. */
export async function tableExists(
	dataSource: DataSource,
	table: string,
): Promise<boolean> {
	const [row]: { found: string | null }[] = await dataSource.query<
		{ found: string | null }[]
	>("SELECT to_regclass($1)::text AS found", [table]);
	return row?.found === table;
}
