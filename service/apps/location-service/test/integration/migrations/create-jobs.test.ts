import { afterAll, beforeAll, expect, test } from "bun:test";
import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { Cradle } from "../../../src/container.ts";
import { rejectionOf } from "../../support.ts";
import {
	appliedMigrations,
	migratedContainer,
	tableExists,
} from "../support.ts";

interface IndexRow {
	indexname: string;
	indexdef: string;
}

let container: AwilixContainer<Cradle>;
let dataSource: DataSource;

beforeAll(async (): Promise<void> => {
	container = await migratedContainer();
	dataSource = container.cradle.dataSource;
});

afterAll(async (): Promise<void> => {
	await container.dispose();
});

async function indexesOfJobs(): Promise<IndexRow[]> {
	return await dataSource.query<IndexRow[]>(
		`SELECT "indexname", "indexdef" FROM "pg_indexes" WHERE "tablename" = 'jobs' ORDER BY "indexname"`,
	);
}

/** Inserts a minimal row with the status, as no repository would. */
async function insertWithStatus(status: string): Promise<void> {
	await dataSource.query(
		`INSERT INTO "jobs" ("id", "status", "from_frame", "to_frame", "points", "total", "processed", "created_at", "updated_at")
		VALUES ($1, $2, 'llh', 'ecef', '[]', 0, 0, now(), now())`,
		[Bun.randomUUIDv7(), status],
	);
}

test("creates jobs with its key and the index on status and id", async () => {
	expect(await appliedMigrations(dataSource)).toContain(
		"CreateJobs1796000400000",
	);
	const indexes: IndexRow[] = await indexesOfJobs();
	expect(indexes.map((row: IndexRow): string => row.indexname)).toEqual([
		"jobs_pkey",
		"jobs_status_id_idx",
	]);
	expect(indexes[1]?.indexdef).toContain("(status, id)");
});

test("accepts the five statuses only", async () => {
	for (const status of [
		"queued",
		"running",
		"completed",
		"failed",
		"cancelled",
	]) {
		await insertWithStatus(status);
	}
	expect(String(await rejectionOf(insertWithStatus("paused")))).toContain(
		"jobs_status_check",
	);
	await dataSource.query(`DELETE FROM "jobs"`);
});

test("reverts, and applies again", async () => {
	await dataSource.undoLastMigration({ transaction: "each" });
	expect(await tableExists(dataSource, "jobs")).toBe(false);
	expect(await tableExists(dataSource, "places")).toBe(true);

	await dataSource.runMigrations();
	expect(await tableExists(dataSource, "jobs")).toBe(true);
	expect(await appliedMigrations(dataSource)).toEqual([
		"CreatePlaces1795996800000",
		"CreateJobs1796000400000",
	]);
});
