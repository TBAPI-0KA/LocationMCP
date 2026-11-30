import { afterAll, beforeAll, expect, test } from "bun:test";
import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { Cradle } from "../../../src/container.ts";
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

async function indexesOfPlaces(): Promise<IndexRow[]> {
	return await dataSource.query<IndexRow[]>(
		`SELECT "indexname", "indexdef" FROM "pg_indexes" WHERE "tablename" = 'places' ORDER BY "indexname"`,
	);
}

test("creates places with its key, the unique lowered name and the position index", async () => {
	expect(await appliedMigrations(dataSource)).toContain(
		"CreatePlaces1795996800000",
	);
	const indexes: IndexRow[] = await indexesOfPlaces();
	expect(indexes.map((row: IndexRow): string => row.indexname)).toEqual([
		"places_name_key",
		"places_pkey",
		"places_position_idx",
	]);
	expect(indexes[0]?.indexdef).toContain("UNIQUE INDEX");
	expect(indexes[0]?.indexdef).toContain("lower(name)");
	expect(indexes[2]?.indexdef).toContain("(latitude, longitude)");
});

test("reverts, and applies again", async () => {
	while ((await appliedMigrations(dataSource)).length > 0) {
		await dataSource.undoLastMigration({ transaction: "each" });
	}
	expect(await tableExists(dataSource, "places")).toBe(false);

	await dataSource.runMigrations();
	expect(await tableExists(dataSource, "places")).toBe(true);
	expect(await appliedMigrations(dataSource)).toEqual([
		"CreatePlaces1795996800000",
		"CreateJobs1796000400000",
	]);
});
