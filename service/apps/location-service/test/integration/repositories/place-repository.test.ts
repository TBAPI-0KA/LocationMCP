import {
	afterAll,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { Cradle } from "../../../src/container.ts";
import type { PlaceRecord } from "../../../src/entities/place.ts";
import type { IPlaceRepository } from "../../../src/repositories/place-repository.ts";
import { PlaceNameConflictError } from "../../../src/repositories/place-repository.ts";
import { rejectionOf } from "../../support.ts";
import { emptyTables, migratedContainer } from "../support.ts";

let container: AwilixContainer<Cradle>;
let dataSource: DataSource;
let repository: IPlaceRepository;

beforeAll(async (): Promise<void> => {
	container = await migratedContainer();
	dataSource = container.cradle.dataSource;
	repository = container.cradle.placeRepository;
});

beforeEach(async (): Promise<void> => {
	await emptyTables(dataSource);
});

afterAll(async (): Promise<void> => {
	await container.dispose();
});

function place(
	name: string,
	overrides: Partial<PlaceRecord> = {},
): PlaceRecord {
	const now: Date = new Date();
	return {
		id: Bun.randomUUIDv7(),
		name,
		description: null,
		latitude: 0,
		longitude: 0,
		height: 0,
		tags: [],
		createdAt: now,
		updatedAt: now,
		...overrides,
	};
}

/** Places whose ids increase in the order of the names. */
function places(...names: string[]): PlaceRecord[] {
	return names.map((name: string): PlaceRecord => place(name));
}

function idsOf(records: PlaceRecord[]): string[] {
	return records.map((record: PlaceRecord): string => record.id);
}

describe("insert and findById", () => {
	test("store and read every column as it was", async () => {
		const louvre: PlaceRecord = place("Louvre", {
			description: "Art",
			latitude: 48.86061131241,
			longitude: 2.33764429578,
			height: 35.25,
			tags: ["museum", "art"],
			createdAt: new Date("2026-03-14T09:26:53.589Z"),
			updatedAt: new Date("2026-03-15T10:00:00.001Z"),
		});
		await repository.insert(louvre);
		expect(await repository.findById(louvre.id)).toEqual(louvre);
	});

	test("find nothing for an unknown id", async () => {
		expect(await repository.findById(Bun.randomUUIDv7())).toBeUndefined();
	});

	test("refuse a name another place holds, in any case", async () => {
		await repository.insert(place("Louvre"));
		expect(
			await rejectionOf(repository.insert(place("LOUVRE"))),
		).toBeInstanceOf(PlaceNameConflictError);
	});

	test("let exactly one of concurrent inserts of one name succeed", async () => {
		const results: PromiseSettledResult<void>[] = await Promise.allSettled(
			["Orsay", "orsay", "ORSAY", "Orsay", "oRSAY"].map(
				(name: string): Promise<void> => repository.insert(place(name)),
			),
		);
		const rejected: unknown[] = results
			.filter(
				(result: PromiseSettledResult<void>): boolean =>
					result.status === "rejected",
			)
			.map(
				(result: PromiseSettledResult<void>): unknown =>
					(result as PromiseRejectedResult).reason,
			);
		expect(rejected).toHaveLength(4);
		for (const reason of rejected) {
			expect(reason).toBeInstanceOf(PlaceNameConflictError);
		}
	});
});

describe("update", () => {
	test("stores the change and answers it", async () => {
		const louvre: PlaceRecord = place("Louvre");
		await repository.insert(louvre);
		const changed: PlaceRecord | undefined = await repository.update(
			louvre.id,
			(current: PlaceRecord): PlaceRecord => ({
				...current,
				height: 7,
				tags: ["museum"],
			}),
		);
		expect(changed).toEqual({ ...louvre, height: 7, tags: ["museum"] });
		expect(await repository.findById(louvre.id)).toEqual(changed);
	});

	test("answers undefined for an unknown id", async () => {
		expect(
			await repository.update(
				Bun.randomUUIDv7(),
				(current: PlaceRecord): PlaceRecord => current,
			),
		).toBeUndefined();
	});

	test("refuses a rename to a name another place holds and keeps the place", async () => {
		const [louvre, orsay]: PlaceRecord[] = places("Louvre", "Orsay");
		for (const record of [louvre, orsay]) {
			if (record !== undefined) {
				await repository.insert(record);
			}
		}
		const id: string = orsay?.id ?? "";
		expect(
			await rejectionOf(
				repository.update(
					id,
					(current: PlaceRecord): PlaceRecord => ({
						...current,
						name: "louvre",
					}),
				),
			),
		).toBeInstanceOf(PlaceNameConflictError);
		expect(await repository.findById(id)).toEqual(orsay);
	});

	test("accepts the place's own name in another case", async () => {
		const louvre: PlaceRecord = place("louvre");
		await repository.insert(louvre);
		expect(
			(
				await repository.update(
					louvre.id,
					(current: PlaceRecord): PlaceRecord => ({
						...current,
						name: "Louvre",
					}),
				)
			)?.name,
		).toBe("Louvre");
	});

	test("applies concurrent changes one after the other", async () => {
		const louvre: PlaceRecord = place("Louvre");
		await repository.insert(louvre);
		await Promise.all(
			["a", "b", "c", "d", "e"].map(
				(tag: string): Promise<PlaceRecord | undefined> =>
					repository.update(
						louvre.id,
						(current: PlaceRecord): PlaceRecord => ({
							...current,
							tags: [...current.tags, tag],
						}),
					),
			),
		);
		expect((await repository.findById(louvre.id))?.tags.toSorted()).toEqual([
			"a",
			"b",
			"c",
			"d",
			"e",
		]);
	});
});

describe("delete", () => {
	test("deletes the place and answers it as it was, then finds none to delete", async () => {
		const louvre: PlaceRecord = place("Louvre", {
			description: "Art",
			tags: ["museum"],
		});
		await repository.insert(louvre);
		expect(await repository.delete(louvre.id)).toEqual(louvre);
		expect(await repository.findById(louvre.id)).toBeUndefined();
		expect(await repository.delete(louvre.id)).toBeUndefined();
	});

	test("answers the place as a concurrent change left it, or the change finds none", async () => {
		for (let round: number = 0; round < 20; round++) {
			const louvre: PlaceRecord = place(`Louvre ${String(round)}`);
			await repository.insert(louvre);
			const [changed, deleted]: [
				PlaceRecord | undefined,
				PlaceRecord | undefined,
			] = await Promise.all([
				repository.update(
					louvre.id,
					(current: PlaceRecord): PlaceRecord => ({
						...current,
						tags: ["changed"],
					}),
				),
				repository.delete(louvre.id),
			]);
			expect(deleted).toEqual(changed ?? louvre);
		}
	});
});

describe("listAfter", () => {
	test("lists in id order from the first, up to the limit", async () => {
		const records: PlaceRecord[] = places("a", "b", "c", "d", "e");
		for (const record of records.toReversed()) {
			await repository.insert(record);
		}
		expect(idsOf(await repository.listAfter(undefined, 3))).toEqual(
			idsOf(records.slice(0, 3)),
		);
	});

	test("continues after an id, also one that no longer exists", async () => {
		const records: PlaceRecord[] = places("a", "b", "c", "d", "e");
		for (const record of records) {
			await repository.insert(record);
		}
		const [, second, third]: PlaceRecord[] = records;
		expect(idsOf(await repository.listAfter(second?.id, 10))).toEqual(
			idsOf(records.slice(2)),
		);
		await repository.delete(third?.id ?? "");
		expect(idsOf(await repository.listAfter(third?.id, 10))).toEqual(
			idsOf(records.slice(3)),
		);
	});
});

describe("findInBox", () => {
	async function insertAt(
		name: string,
		latitude: number,
		longitude: number,
	): Promise<void> {
		await repository.insert(place(name, { latitude, longitude }));
	}

	function namesOf(records: PlaceRecord[]): string[] {
		return records.map((record: PlaceRecord): string => record.name).sort();
	}

	test("selects the latitude band and the longitude range, bounds included", async () => {
		await insertAt("inside", 10, 10);
		await insertAt("on the bounds", 15, 5);
		await insertAt("north of it", 15.001, 10);
		await insertAt("east of it", 10, 15.001);
		expect(
			namesOf(
				await repository.findInBox({
					latitudes: { min: 5, max: 15 },
					longitudes: [{ min: 5, max: 15 }],
				}),
			),
		).toEqual(["inside", "on the bounds"]);
	});

	test("selects both longitude ranges across the antimeridian", async () => {
		await insertAt("west of it", 0, 179.5);
		await insertAt("east of it", 0, -179.5);
		await insertAt("far away", 0, 0);
		expect(
			namesOf(
				await repository.findInBox({
					latitudes: { min: -1, max: 1 },
					longitudes: [
						{ min: 179, max: 180 },
						{ min: -180, max: -179 },
					],
				}),
			),
		).toEqual(["east of it", "west of it"]);
	});
});
