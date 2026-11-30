import {
	afterAll,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type {
	NearbyPlace,
	NearbyPlaceList,
	Place,
	PlaceList,
	ValidationProblem,
} from "@location-mcp/contracts";
import type { Llh } from "@location-mcp/geodesy";
import { geodesicDirect } from "@location-mcp/geodesy";
import type { AwilixContainer } from "awilix";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { Cradle } from "../../../src/container.ts";
import { emptyTables, migratedContainer } from "../support.ts";

const PLACES: string = "/api/v1/places";
const ISO_UTC: RegExp = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/;

let container: AwilixContainer<Cradle>;
let app: App;

beforeAll(async (): Promise<void> => {
	container = await migratedContainer();
	app = createApp(container.cradle);
});

beforeEach(async (): Promise<void> => {
	await emptyTables(container.cradle.dataSource);
});

afterAll(async (): Promise<void> => {
	await container.dispose();
});

async function send(
	method: string,
	path: string,
	body?: unknown,
): Promise<Response> {
	return await app.request(
		path,
		body === undefined
			? { method }
			: {
					method,
					headers: { "Content-Type": "application/json" },
					body: JSON.stringify(body),
				},
	);
}

/** Creates a place and checks the 201. */
async function create(body: Record<string, unknown>): Promise<Place> {
	const response: Response = await send("POST", PLACES, {
		latitude: 0,
		longitude: 0,
		...body,
	});
	expect(response.status).toBe(201);
	return (await response.json()) as Place;
}

async function read(id: string): Promise<Response> {
	return await send("GET", `${PLACES}/${id}`);
}

function namesOf(places: Place[]): string[] {
	return places.map((place: Place): string => place.name);
}

async function parameterOf(response: Response): Promise<string | undefined> {
	expect(response.status).toBe(400);
	const problem: ValidationProblem =
		(await response.json()) as ValidationProblem;
	expect(problem.type).toBe("/api/v1/problems/validation-error");
	return problem.errors[0]?.parameter;
}

describe("creating and reading", () => {
	test("a created place is at its Location", async () => {
		const response: Response = await send("POST", PLACES, {
			name: "Eiffel Tower",
			description: "Wrought-iron tower",
			latitude: 48.8584,
			longitude: 2.2945,
			height: 35,
			tags: ["landmark"],
		});
		expect(response.status).toBe(201);
		const created: Place = (await response.json()) as Place;
		const location: string | null = response.headers.get("location");
		expect(location).toBe(`${PLACES}/${created.id}`);
		const fetched: Response = await send("GET", location ?? "");
		expect(fetched.status).toBe(200);
		expect(await fetched.json()).toEqual(created);
	});

	test("defaults: no description, height 0, no tags, equal timestamps in ISO 8601 UTC", async () => {
		const place: Place = await create({ name: "Louvre" });
		expect(place).not.toHaveProperty("description");
		expect(place.height).toBe(0);
		expect(place.tags).toEqual([]);
		expect(place.createdAt).toMatch(ISO_UTC);
		expect(place.updatedAt).toBe(place.createdAt);
	});

	test("the name is stored trimmed", async () => {
		const place: Place = await create({ name: "  Eiffel Tower " });
		expect(place.name).toBe("Eiffel Tower");
		expect(await (await read(place.id)).json()).toMatchObject({
			name: "Eiffel Tower",
		});
	});

	test("ids sort in creation order", async () => {
		const ids: string[] = [];
		for (const name of ["a", "b", "c"]) {
			ids.push((await create({ name })).id);
		}
		expect(ids.toSorted()).toEqual(ids);
	});

	test("an unknown id is 404 and a malformed one names the parameter", async () => {
		const unknown: Response = await read(Bun.randomUUIDv7());
		expect(unknown.status).toBe(404);
		expect(unknown.headers.get("content-type")).toBe(
			"application/problem+json",
		);
		expect(await parameterOf(await read("not-a-uuid"))).toBe("id");
	});
});

describe("unique names", () => {
	test("the same name in another case is 409 place-name-taken", async () => {
		await create({ name: "Louvre" });
		const response: Response = await send("POST", PLACES, {
			name: "LOUVRE",
			latitude: 0,
			longitude: 0,
		});
		expect(response.status).toBe(409);
		expect(await response.json()).toMatchObject({
			type: "/api/v1/problems/place-name-taken",
			status: 409,
		});
	});

	test("of concurrent creations of one name, exactly one succeeds", async () => {
		const statuses: number[] = (
			await Promise.all(
				["Orsay", "orsay", "ORSAY", "Orsay"].map(
					(name: string): Promise<Response> =>
						send("POST", PLACES, { name, latitude: 0, longitude: 0 }),
				),
			)
		).map((response: Response): number => response.status);
		expect(statuses.toSorted()).toEqual([201, 409, 409, 409]);
	});

	test("a rename to a taken name is 409 and leaves the place unchanged", async () => {
		await create({ name: "Louvre" });
		const orsay: Place = await create({ name: "Orsay" });
		const response: Response = await send("PATCH", `${PLACES}/${orsay.id}`, {
			name: "louvre",
		});
		expect(response.status).toBe(409);
		expect(await (await read(orsay.id)).json()).toEqual(orsay);
	});

	test("a rename to the place's own name in another case passes", async () => {
		const louvre: Place = await create({ name: "louvre" });
		const response: Response = await send("PATCH", `${PLACES}/${louvre.id}`, {
			name: "Louvre",
		});
		expect(response.status).toBe(200);
		expect(((await response.json()) as Place).name).toBe("Louvre");
	});
});

describe("updating and deleting", () => {
	test("a partial update changes only that member and updatedAt", async () => {
		const place: Place = await create({
			name: "Louvre",
			description: "Art",
			tags: ["museum"],
		});
		const response: Response = await send("PATCH", `${PLACES}/${place.id}`, {
			height: 35,
		});
		expect(response.status).toBe(200);
		const updated: Place = (await response.json()) as Place;
		expect(updated).toEqual({
			...place,
			height: 35,
			updatedAt: updated.updatedAt,
		});
		expect(updated.updatedAt > place.updatedAt).toBe(true);
		expect(await (await read(place.id)).json()).toEqual(updated);
	});

	test("a null description removes it", async () => {
		const place: Place = await create({ name: "Louvre", description: "Art" });
		const response: Response = await send("PATCH", `${PLACES}/${place.id}`, {
			description: null,
		});
		expect(await response.json()).not.toHaveProperty("description");
		expect(await (await read(place.id)).json()).not.toHaveProperty(
			"description",
		);
	});

	test("an empty patch is 400 and a patch of an unknown id 404", async () => {
		const place: Place = await create({ name: "Louvre" });
		expect((await send("PATCH", `${PLACES}/${place.id}`, {})).status).toBe(400);
		expect(
			(await send("PATCH", `${PLACES}/${Bun.randomUUIDv7()}`, { height: 1 }))
				.status,
		).toBe(404);
	});

	test("a deleted place is gone", async () => {
		const place: Place = await create({ name: "Louvre" });
		const response: Response = await send("DELETE", `${PLACES}/${place.id}`);
		expect(response.status).toBe(204);
		expect((await read(place.id)).status).toBe(404);
		expect((await send("DELETE", `${PLACES}/${place.id}`)).status).toBe(404);
	});
});

describe("listing", () => {
	async function page(query: string): Promise<PlaceList> {
		const response: Response = await send("GET", `${PLACES}?${query}`);
		expect(response.status).toBe(200);
		return (await response.json()) as PlaceList;
	}

	async function createAll(names: string[]): Promise<Place[]> {
		const created: Place[] = [];
		for (const name of names) {
			created.push(await create({ name }));
		}
		return created;
	}

	test("pages of 2, 2 and 1 in creation order, the last without a cursor", async () => {
		await createAll(["a", "b", "c", "d", "e"]);
		const first: PlaceList = await page("limit=2");
		const second: PlaceList = await page(
			`limit=2&cursor=${first.nextCursor ?? ""}`,
		);
		const third: PlaceList = await page(
			`limit=2&cursor=${second.nextCursor ?? ""}`,
		);
		expect(namesOf(first.items)).toEqual(["a", "b"]);
		expect(namesOf(second.items)).toEqual(["c", "d"]);
		expect(namesOf(third.items)).toEqual(["e"]);
		expect(third).not.toHaveProperty("nextCursor");
	});

	test("after the last place of a page is deleted, the next page starts with the place created after it", async () => {
		const [, second]: Place[] = await createAll(["a", "b", "c", "d"]);
		const first: PlaceList = await page("limit=2");
		expect(namesOf(first.items)).toEqual(["a", "b"]);
		await send("DELETE", `${PLACES}/${second?.id ?? ""}`);
		const next: PlaceList = await page(
			`limit=2&cursor=${first.nextCursor ?? ""}`,
		);
		expect(namesOf(next.items)).toEqual(["c", "d"]);
	});

	test("a cursor that does not decode names the parameter", async () => {
		expect(
			await parameterOf(await send("GET", `${PLACES}?cursor=not-a-cursor`)),
		).toBe("cursor");
	});
});

describe("nearby", () => {
	/** Creates a place at the distance from the center, along the azimuth. */
	async function createAt(
		name: string,
		center: Llh,
		distance: number,
		azimuth: number,
	): Promise<Place> {
		const { latitude, longitude }: Llh = geodesicDirect(
			center,
			azimuth,
			distance,
		).point;
		return await create({ name, latitude, longitude });
	}

	async function nearby(center: Llh, radius: number): Promise<NearbyPlaceList> {
		const response: Response = await send(
			"GET",
			`${PLACES}/nearby?latitude=${String(center.latitude)}&longitude=${String(center.longitude)}&radius=${String(radius)}`,
		);
		expect(response.status).toBe(200);
		return (await response.json()) as NearbyPlaceList;
	}

	function nearbyNames(list: NearbyPlaceList): string[] {
		return list.items.map((item: NearbyPlace): string => item.place.name);
	}

	test("nearest first, each with its distance within 1 mm", async () => {
		const center: Llh = { latitude: 48.8584, longitude: 2.2945, height: 0 };
		await createAt("1 km", center, 1000, 30);
		await createAt("3 km", center, 3000, 150);
		await createAt("2 km", center, 2000, 270);
		const list: NearbyPlaceList = await nearby(center, 5000);
		expect(nearbyNames(list)).toEqual(["1 km", "2 km", "3 km"]);
		list.items.forEach((item: NearbyPlace, index: number): void => {
			expect(Math.abs(item.distance - (index + 1) * 1000)).toBeLessThan(1e-3);
		});
	});

	test("a place 10 m inside the radius is found, one 10 m outside is not", async () => {
		const center: Llh = { latitude: -33.8568, longitude: 151.2153, height: 0 };
		await createAt("inside", center, 4990, 80);
		await createAt("outside", center, 5010, 260);
		expect(nearbyNames(await nearby(center, 5000))).toEqual(["inside"]);
	});

	test("across the antimeridian", async () => {
		await create({ name: "east of it", latitude: 10, longitude: -179.99 });
		await create({ name: "far away", latitude: 10, longitude: -179 });
		expect(
			nearbyNames(
				await nearby({ latitude: 10, longitude: 179.99, height: 0 }, 5000),
			),
		).toEqual(["east of it"]);
	});

	test("across a pole", async () => {
		await create({ name: "beyond the pole", latitude: 89.99, longitude: 180 });
		await create({ name: "far away", latitude: 89, longitude: 180 });
		expect(
			nearbyNames(
				await nearby({ latitude: 89.99, longitude: 0, height: 0 }, 3000),
			),
		).toEqual(["beyond the pole"]);
	});

	test("radius 0 names the parameter", async () => {
		expect(
			await parameterOf(
				await send("GET", `${PLACES}/nearby?latitude=0&longitude=0&radius=0`),
			),
		).toBe("radius");
	});
});
