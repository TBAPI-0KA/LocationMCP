import { afterEach, describe, expect, setSystemTime, test } from "bun:test";
import type {
	NearbyPlace,
	NearbyPlaceList,
	Place,
	PlaceCreate,
	PlaceList,
	ProblemDetails,
	ValidationProblem,
} from "@location-mcp/contracts";
import type { BoundingBox, Llh } from "@location-mcp/geodesy";
import { boundingBox, geodesicDirect } from "@location-mcp/geodesy";
import type { PlaceRecord } from "../../../src/entities/place.ts";
import { ProblemError } from "../../../src/problem.ts";
import type {
	IPlaceRepository,
	Written,
} from "../../../src/repositories/place-repository.ts";
import { PlaceNameConflictError } from "../../../src/repositories/place-repository.ts";
import type { IEventBus } from "../../../src/services/event-bus.ts";
import type { IPlaceService } from "../../../src/services/place-service.ts";
import { PlaceService } from "../../../src/services/place-service.ts";
import type { Published, RecordingEventBus } from "../../support.ts";
import { recordingEventBus, rejectionOf } from "../../support.ts";

const NOW: Date = new Date("2026-03-14T09:26:53.589Z");
const ID: string = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";
const UUID_V7: RegExp =
	/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

const CREATE: PlaceCreate = {
	name: "Louvre",
	latitude: 48.8606,
	longitude: 2.3376,
	height: 0,
	tags: [],
};

function stored(overrides: Partial<PlaceRecord> = {}): PlaceRecord {
	return {
		id: ID,
		name: "Louvre",
		description: null,
		latitude: 48.8606,
		longitude: 2.3376,
		height: 35,
		tags: ["museum"],
		createdAt: NOW,
		updatedAt: NOW,
		...overrides,
	};
}

/** A repository answering as the test says; by default it finds nothing and stores everything. */
function repository(
	overrides: Partial<IPlaceRepository> = {},
): IPlaceRepository {
	return {
		insert: (place: PlaceRecord, written?: Written): Promise<void> => {
			written?.(place);
			return Promise.resolve();
		},
		findById: (): Promise<PlaceRecord | undefined> =>
			Promise.resolve(undefined),
		update: (): Promise<PlaceRecord | undefined> => Promise.resolve(undefined),
		delete: (): Promise<PlaceRecord | undefined> => Promise.resolve(undefined),
		listAfter: (): Promise<PlaceRecord[]> => Promise.resolve([]),
		findInBox: (): Promise<PlaceRecord[]> => Promise.resolve([]),
		...overrides,
	};
}

/** A repository whose update applies the change to the given record. */
function updating(current: PlaceRecord): IPlaceRepository {
	return repository({
		update: (
			_id: string,
			change: (place: PlaceRecord) => PlaceRecord,
			written?: Written,
		): Promise<PlaceRecord | undefined> => {
			const changed: PlaceRecord = change(current);
			written?.(changed);
			return Promise.resolve(changed);
		},
	});
}

function serviceWith(
	placeRepository: IPlaceRepository,
	eventBus: IEventBus = recordingEventBus().eventBus,
): IPlaceService {
	return new PlaceService({ placeRepository, eventBus });
}

async function problemOf(promise: Promise<unknown>): Promise<ProblemDetails> {
	const error: unknown = await rejectionOf(promise);
	expect(error).toBeInstanceOf(ProblemError);
	return (error as ProblemError).problem;
}

function cursorOf(id: string): string {
	return Buffer.from(id).toString("base64url");
}

afterEach((): void => {
	setSystemTime();
});

describe("create", () => {
	test("gives a UUIDv7 id, trims the name and sets both timestamps to now", async () => {
		setSystemTime(NOW);
		const inserted: PlaceRecord[] = [];
		const service: IPlaceService = serviceWith(
			repository({
				insert: (place: PlaceRecord): Promise<void> => {
					inserted.push(place);
					return Promise.resolve();
				},
			}),
		);
		const place: Place = await service.create({
			...CREATE,
			name: "  Louvre ",
		});
		expect(place.id).toMatch(UUID_V7);
		expect(place).toEqual({
			id: place.id,
			name: "Louvre",
			latitude: 48.8606,
			longitude: 2.3376,
			height: 0,
			tags: [],
			createdAt: "2026-03-14T09:26:53.589Z",
			updatedAt: "2026-03-14T09:26:53.589Z",
		});
		expect(inserted).toEqual([
			{
				...CREATE,
				id: place.id,
				description: null,
				createdAt: NOW,
				updatedAt: NOW,
			},
		]);
	});

	test("keeps a description", async () => {
		const place: Place = await serviceWith(repository()).create({
			...CREATE,
			description: "Art museum",
		});
		expect(place.description).toBe("Art museum");
	});

	test("gives ids that sort in creation order", async () => {
		const service: IPlaceService = serviceWith(repository());
		const ids: string[] = [];
		for (const name of ["a", "b", "c"]) {
			ids.push((await service.create({ ...CREATE, name })).id);
		}
		expect(ids.toSorted()).toEqual(ids);
		expect(new Set(ids).size).toBe(3);
	});

	test("publishes place.created with the place it answers, before the insert commits", async () => {
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		const atCommit: Published[] = [];
		const place: Place = await serviceWith(
			repository({
				insert: (record: PlaceRecord, written?: Written): Promise<void> => {
					written?.(record);
					atCommit.push(...published);
					return Promise.resolve();
				},
			}),
			eventBus,
		).create(CREATE);
		expect(published).toEqual([["place.created", place]]);
		expect(atCommit).toEqual(published);
	});

	test("answers a name the repository finds taken with 409 place-name-taken, publishing nothing", async () => {
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		const service: IPlaceService = serviceWith(
			repository({
				insert: (): Promise<void> =>
					Promise.reject(new PlaceNameConflictError()),
			}),
			eventBus,
		);
		expect(await problemOf(service.create(CREATE))).toMatchObject({
			type: "/api/v1/problems/place-name-taken",
			title: "Place Name Taken",
			status: 409,
		});
		expect(published).toEqual([]);
	});

	test("lets other failures of the repository through", async () => {
		const failure: Error = new Error("connection lost");
		const service: IPlaceService = serviceWith(
			repository({ insert: (): Promise<void> => Promise.reject(failure) }),
		);
		expect(await rejectionOf(service.create(CREATE))).toBe(failure);
	});
});

describe("get", () => {
	test("answers the place, without a description it does not have", async () => {
		const service: IPlaceService = serviceWith(
			repository({
				findById: (): Promise<PlaceRecord | undefined> =>
					Promise.resolve(stored()),
			}),
		);
		expect(await service.get(ID)).toEqual({
			id: ID,
			name: "Louvre",
			latitude: 48.8606,
			longitude: 2.3376,
			height: 35,
			tags: ["museum"],
			createdAt: "2026-03-14T09:26:53.589Z",
			updatedAt: "2026-03-14T09:26:53.589Z",
		});
	});

	test("answers an unknown id with 404", async () => {
		expect(await problemOf(serviceWith(repository()).get(ID))).toEqual({
			type: "about:blank",
			title: "Not Found",
			status: 404,
			detail: "No place has this id.",
		});
	});
});

describe("update", () => {
	const LATER: Date = new Date(NOW.getTime() + 60_000);

	test("changes only the members given, advances updatedAt and keeps createdAt", async () => {
		setSystemTime(LATER);
		const place: Place = await serviceWith(updating(stored())).update(ID, {
			height: 99,
		});
		expect(place).toEqual({
			id: ID,
			name: "Louvre",
			latitude: 48.8606,
			longitude: 2.3376,
			height: 99,
			tags: ["museum"],
			createdAt: NOW.toISOString(),
			updatedAt: LATER.toISOString(),
		});
	});

	test("changes every member given, the name trimmed", async () => {
		const place: Place = await serviceWith(updating(stored())).update(ID, {
			name: " Musée du Louvre ",
			description: "Art",
			latitude: 1,
			longitude: 2,
			height: 3,
			tags: [],
		});
		expect(place).toMatchObject({
			name: "Musée du Louvre",
			description: "Art",
			latitude: 1,
			longitude: 2,
			height: 3,
			tags: [],
		});
	});

	test("removes the description for null and keeps it when absent", async () => {
		const withDescription: PlaceRecord = stored({ description: "Art" });
		expect(
			await serviceWith(updating(withDescription)).update(ID, {
				description: null,
			}),
		).not.toHaveProperty("description");
		expect(
			(await serviceWith(updating(withDescription)).update(ID, { tags: [] }))
				.description,
		).toBe("Art");
	});

	test("moves updatedAt past the stored value when the clock has not", async () => {
		setSystemTime(NOW);
		const place: Place = await serviceWith(updating(stored())).update(ID, {
			height: 1,
		});
		expect(place.updatedAt).toBe("2026-03-14T09:26:53.590Z");
		expect(place.createdAt).toBe("2026-03-14T09:26:53.589Z");
	});

	test("asks the repository to change the place with that id", async () => {
		const ids: string[] = [];
		await serviceWith(
			repository({
				update: (id: string): Promise<PlaceRecord | undefined> => {
					ids.push(id);
					return Promise.resolve(stored());
				},
			}),
		).update(ID, { height: 1 });
		expect(ids).toEqual([ID]);
	});

	test("publishes place.updated with the new values and updatedAt, before the update commits", async () => {
		setSystemTime(LATER);
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		const atCommit: Published[] = [];
		const place: Place = await serviceWith(
			repository({
				update: (
					_id: string,
					change: (place: PlaceRecord) => PlaceRecord,
					written?: Written,
				): Promise<PlaceRecord | undefined> => {
					const changed: PlaceRecord = change(stored());
					written?.(changed);
					atCommit.push(...published);
					return Promise.resolve(changed);
				},
			}),
			eventBus,
		).update(ID, { height: 99 });
		expect(published).toEqual([["place.updated", place]]);
		expect(atCommit).toEqual(published);
		expect(place).toMatchObject({
			height: 99,
			updatedAt: LATER.toISOString(),
		});
	});

	test("answers an unknown id with 404, publishing nothing", async () => {
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		expect(
			(
				await problemOf(
					serviceWith(repository(), eventBus).update(ID, { height: 1 }),
				)
			).status,
		).toBe(404);
		expect(published).toEqual([]);
	});

	test("answers a taken name with 409 place-name-taken", async () => {
		const service: IPlaceService = serviceWith(
			repository({
				update: (): Promise<PlaceRecord | undefined> =>
					Promise.reject(new PlaceNameConflictError()),
			}),
		);
		expect((await problemOf(service.update(ID, { name: "Orsay" }))).type).toBe(
			"/api/v1/problems/place-name-taken",
		);
	});
});

describe("delete", () => {
	test("publishes place.deleted with the place as the repository deleted it, before the deletion commits", async () => {
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		const ids: string[] = [];
		const atCommit: Published[] = [];
		const service: IPlaceService = serviceWith(
			repository({
				delete: (
					id: string,
					written?: Written,
				): Promise<PlaceRecord | undefined> => {
					ids.push(id);
					const deleted: PlaceRecord = stored({ description: "Art" });
					written?.(deleted);
					atCommit.push(...published);
					return Promise.resolve(deleted);
				},
			}),
			eventBus,
		);
		await service.delete(ID);
		expect(ids).toEqual([ID]);
		expect(atCommit).toEqual(published);
		expect(published).toEqual([
			[
				"place.deleted",
				{
					id: ID,
					name: "Louvre",
					description: "Art",
					latitude: 48.8606,
					longitude: 2.3376,
					height: 35,
					tags: ["museum"],
					createdAt: "2026-03-14T09:26:53.589Z",
					updatedAt: "2026-03-14T09:26:53.589Z",
				},
			],
		]);
	});

	test("answers an unknown id with 404, publishing nothing", async () => {
		const { eventBus, published }: RecordingEventBus = recordingEventBus();
		expect(
			(await problemOf(serviceWith(repository(), eventBus).delete(ID))).status,
		).toBe(404);
		expect(published).toEqual([]);
	});
});

describe("list", () => {
	const RECORDS: PlaceRecord[] = [
		"0197f3a2-6c1e-7b52-9d4a-000000000001",
		"0197f3a2-6c1e-7b52-9d4a-000000000002",
		"0197f3a2-6c1e-7b52-9d4a-000000000003",
	].map((id: string): PlaceRecord => stored({ id, name: id }));

	interface ListCall {
		after: string | undefined;
		limit: number;
	}

	function listing(records: PlaceRecord[], calls: ListCall[]): IPlaceService {
		return serviceWith(
			repository({
				listAfter: (
					after: string | undefined,
					limit: number,
				): Promise<PlaceRecord[]> => {
					calls.push({ after, limit });
					return Promise.resolve(records.slice(0, limit));
				},
			}),
		);
	}

	test("asks for one more than the page and points the cursor at its last item", async () => {
		const calls: ListCall[] = [];
		const page: PlaceList = await listing(RECORDS, calls).list({ limit: 2 });
		expect(calls).toEqual([{ after: undefined, limit: 3 }]);
		expect(page.items.map((place: Place): string => place.id)).toEqual(
			RECORDS.slice(0, 2).map((record: PlaceRecord): string => record.id),
		);
		expect(page.nextCursor).toBe(cursorOf(RECORDS[1]?.id ?? ""));
	});

	test("has no cursor on the last page", async () => {
		const page: PlaceList = await listing(RECORDS, []).list({ limit: 3 });
		expect(page.items).toHaveLength(3);
		expect(page).not.toHaveProperty("nextCursor");
	});

	test("continues after the id the cursor names", async () => {
		const calls: ListCall[] = [];
		await listing([], calls).list({ limit: 2, cursor: cursorOf(ID) });
		expect(calls).toEqual([{ after: ID, limit: 3 }]);
	});

	test("answers a cursor that does not name a UUID with a validation problem on cursor", async () => {
		const calls: ListCall[] = [];
		for (const cursor of [
			"not a cursor",
			cursorOf("hello"),
			cursorOf(ID.slice(0, -1)),
			`${cursorOf(ID)}=`,
		]) {
			const problem: ValidationProblem = (await problemOf(
				listing(RECORDS, calls).list({ limit: 2, cursor }),
			)) as ValidationProblem;
			expect(problem).toMatchObject({
				type: "/api/v1/problems/validation-error",
				status: 400,
			});
			expect(problem.errors).toEqual([
				{ detail: expect.any(String) as string, parameter: "cursor" },
			]);
		}
		expect(calls).toEqual([]);
	});
});

describe("nearby", () => {
	const CENTER: Llh = { latitude: 48.85, longitude: 2.35, height: 0 };

	/** A stored place at the distance from the center, along the azimuth. */
	function at(id: string, distance: number, azimuth: number = 45): PlaceRecord {
		const { latitude, longitude }: Llh = geodesicDirect(
			CENTER,
			azimuth,
			distance,
		).point;
		return stored({ id, name: id, latitude, longitude });
	}

	function finding(
		records: PlaceRecord[],
		boxes: BoundingBox[] = [],
	): IPlaceService {
		return serviceWith(
			repository({
				findInBox: (box: BoundingBox): Promise<PlaceRecord[]> => {
					boxes.push(box);
					return Promise.resolve(records);
				},
			}),
		);
	}

	function idsOf(list: NearbyPlaceList): string[] {
		return list.items.map((item: NearbyPlace): string => item.place.id);
	}

	test("searches the bounding box of the circle", async () => {
		const boxes: BoundingBox[] = [];
		await finding([], boxes).nearby({
			latitude: 48.85,
			longitude: 2.35,
			radius: 5000,
			limit: 50,
		});
		expect(boxes).toEqual([boundingBox(CENTER, 5000)]);
	});

	test("keeps the places within the radius, nearest first, with their distances", async () => {
		const list: NearbyPlaceList = await finding([
			at("c", 3000, 200),
			at("a", 1000, 10),
			at("outside", 5010, 90),
			at("b", 2000, 300),
		]).nearby({ latitude: 48.85, longitude: 2.35, radius: 5000, limit: 50 });
		expect(idsOf(list)).toEqual(["a", "b", "c"]);
		list.items.forEach((item: NearbyPlace, index: number): void => {
			expect(Math.abs(item.distance - (index + 1) * 1000)).toBeLessThan(1e-3);
		});
		expect(list.items[0]?.place).toMatchObject({ id: "a", height: 35 });
	});

	test("orders places at the same distance by id", async () => {
		const list: NearbyPlaceList = await finding([
			at("b", 1000, 90),
			at("a", 1000, 90),
		]).nearby({ latitude: 48.85, longitude: 2.35, radius: 5000, limit: 50 });
		expect(idsOf(list)).toEqual(["a", "b"]);
	});

	test("answers at most the limit, the nearest ones", async () => {
		const list: NearbyPlaceList = await finding([
			at("c", 3000),
			at("a", 1000),
			at("b", 2000),
		]).nearby({ latitude: 48.85, longitude: 2.35, radius: 5000, limit: 2 });
		expect(idsOf(list)).toEqual(["a", "b"]);
	});
});
