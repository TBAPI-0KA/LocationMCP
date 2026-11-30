import { describe, expect, test } from "bun:test";
import type {
	NearbyPlaceList,
	NearbyQuery,
	Place,
	PlaceCreate,
	PlaceList,
	PlaceListQuery,
	PlacePatch,
	ProblemDetails,
	ValidationErrorItem,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import {
	ProblemError,
	toProblem,
	validationProblem,
} from "../../../src/problem.ts";
import type { IPlaceService } from "../../../src/services/place-service.ts";
import type { TestContainer } from "../../support.ts";
import { createTestContainer } from "../../support.ts";
import {
	expectValidationProblem,
	pointersOf,
	postJson,
	problemOf,
} from "./support.ts";

const PLACES: string = "/api/v1/places";
const ID: string = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

const PLACE: Place = {
	id: ID,
	name: "Eiffel Tower",
	latitude: 48.8584,
	longitude: 2.2945,
	height: 0,
	tags: [],
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

const NAME_TAKEN: ProblemDetails = {
	type: "/api/v1/problems/place-name-taken",
	title: "Place Name Taken",
	status: 409,
};

/** One call of the mocked service: the method and its arguments. */
type Call = [string, ...unknown[]];

interface MockedApp {
	app: App;
	calls: Call[];
}

/** An app whose place service records its calls and answers PLACE, or what the overrides say. */
function mockedApp(overrides: Partial<IPlaceService> = {}): MockedApp {
	const calls: Call[] = [];
	const placeService: IPlaceService = {
		list: (query: PlaceListQuery): Promise<PlaceList> => {
			calls.push(["list", query]);
			return Promise.resolve({ items: [PLACE], nextCursor: "next" });
		},
		create: (request: PlaceCreate): Promise<Place> => {
			calls.push(["create", request]);
			return Promise.resolve(PLACE);
		},
		get: (id: string): Promise<Place> => {
			calls.push(["get", id]);
			return Promise.resolve(PLACE);
		},
		update: (id: string, patch: PlacePatch): Promise<Place> => {
			calls.push(["update", id, patch]);
			return Promise.resolve(PLACE);
		},
		delete: (id: string): Promise<void> => {
			calls.push(["delete", id]);
			return Promise.resolve();
		},
		nearby: (query: NearbyQuery): Promise<NearbyPlaceList> => {
			calls.push(["nearby", query]);
			return Promise.resolve({ items: [{ place: PLACE, distance: 12.5 }] });
		},
		...overrides,
	};
	const { container }: TestContainer = createTestContainer({ placeService });
	return { app: createApp(container.cradle), calls };
}

function rejecting(problem: ProblemDetails): () => Promise<never> {
	return (): Promise<never> => Promise.reject(new ProblemError(problem));
}

async function parametersOf(response: Response): Promise<string[]> {
	return (await expectValidationProblem(response)).errors.map(
		(error: ValidationErrorItem): string => error.parameter ?? "",
	);
}

async function patchJson(
	app: App,
	path: string,
	body: unknown,
): Promise<Response> {
	return await app.request(path, {
		method: "PATCH",
		headers: { "Content-Type": "application/json" },
		body: JSON.stringify(body),
	});
}

describe("POST /api/v1/places", () => {
	test("answers 201 with the place and its Location, given the parsed request", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await postJson(app, PLACES, {
			name: "  Eiffel Tower ",
			latitude: 48.8584,
			longitude: 2.2945,
		});
		expect(response.status).toBe(201);
		expect(response.headers.get("location")).toBe(`${PLACES}/${ID}`);
		expect(await response.json()).toEqual(PLACE);
		expect(calls).toEqual([
			[
				"create",
				{
					name: "Eiffel Tower",
					latitude: 48.8584,
					longitude: 2.2945,
					height: 0,
					tags: [],
				},
			],
		]);
	});

	test("rejects a blank name and too many tags at their pointers", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const base: object = { latitude: 0, longitude: 0 };
		expect(
			await pointersOf(await postJson(app, PLACES, { ...base, name: "   " })),
		).toEqual(["#/name"]);
		const tags: string[] = Array.from(
			{ length: 21 },
			(_: unknown, index: number): string => `t${String(index)}`,
		);
		expect(
			await pointersOf(
				await postJson(app, PLACES, { ...base, name: "x", tags }),
			),
		).toEqual(["#/tags"]);
		expect(calls).toEqual([]);
	});

	test("answers a taken name with 409 place-name-taken", async () => {
		const response: Response = await postJson(
			mockedApp({ create: rejecting(NAME_TAKEN) }).app,
			PLACES,
			{ name: "LOUVRE", latitude: 48.86, longitude: 2.34 },
		);
		expect(response.status).toBe(409);
		expect(await problemOf(response)).toEqual(NAME_TAKEN);
	});
});

describe("GET /api/v1/places", () => {
	test("answers the page, with the default limit", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(PLACES);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			items: [PLACE],
			nextCursor: "next",
		});
		expect(calls).toEqual([["list", { limit: 50 }]]);
	});

	test("passes on the limit and the cursor", async () => {
		const { app, calls }: MockedApp = mockedApp();
		await app.request(`${PLACES}?limit=2&cursor=abc`);
		expect(calls).toEqual([["list", { limit: 2, cursor: "abc" }]]);
	});

	test("rejects a limit out of range by its parameter", async () => {
		for (const limit of ["0", "101", "two"]) {
			expect(
				await parametersOf(
					await mockedApp().app.request(`${PLACES}?limit=${limit}`),
				),
			).toEqual(["limit"]);
		}
	});

	test("answers the validation problem of a cursor the service refuses", async () => {
		const response: Response = await mockedApp({
			list: rejecting(
				validationProblem([
					{ detail: "Not a cursor of this API.", parameter: "cursor" },
				]),
			),
		}).app.request(`${PLACES}?cursor=bad`);
		expect(await parametersOf(response)).toEqual(["cursor"]);
	});
});

describe("GET /api/v1/places/nearby", () => {
	test("answers the service's places, given the coerced query", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(
			`${PLACES}/nearby?latitude=48.85&longitude=2.29&radius=500`,
		);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			items: [{ place: PLACE, distance: 12.5 }],
		});
		expect(calls).toEqual([
			["nearby", { latitude: 48.85, longitude: 2.29, radius: 500, limit: 50 }],
		]);
	});

	test("rejects radius 0 by its parameter", async () => {
		expect(
			await parametersOf(
				await mockedApp().app.request(
					`${PLACES}/nearby?latitude=0&longitude=0&radius=0`,
				),
			),
		).toEqual(["radius"]);
	});

	test("names every invalid parameter", async () => {
		expect(
			(
				await parametersOf(
					await mockedApp().app.request(`${PLACES}/nearby?latitude=91`),
				)
			).sort(),
		).toEqual(["latitude", "longitude", "radius"]);
	});
});

describe("GET /api/v1/places/{id}", () => {
	test("answers the place", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(`${PLACES}/${ID}`);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(PLACE);
		expect(calls).toEqual([["get", ID]]);
	});

	test("rejects an id that is not a UUID by its parameter", async () => {
		const { app, calls }: MockedApp = mockedApp();
		expect(
			await parametersOf(await app.request(`${PLACES}/not-a-uuid`)),
		).toEqual(["id"]);
		expect(calls).toEqual([]);
	});

	test("answers an unknown id with 404 problem details", async () => {
		const response: Response = await mockedApp({
			get: rejecting(toProblem(404, "No place has this id.")),
		}).app.request(`${PLACES}/${ID}`);
		expect(response.status).toBe(404);
		expect(await problemOf(response)).toMatchObject({
			type: "about:blank",
			status: 404,
		});
	});
});

describe("PATCH /api/v1/places/{id}", () => {
	test("answers the changed place, given the id and the patch", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await patchJson(app, `${PLACES}/${ID}`, {
			description: null,
			height: 5,
		});
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(PLACE);
		expect(calls).toEqual([["update", ID, { description: null, height: 5 }]]);
	});

	test("rejects an empty patch", async () => {
		const { app, calls }: MockedApp = mockedApp();
		await expectValidationProblem(await patchJson(app, `${PLACES}/${ID}`, {}));
		expect(calls).toEqual([]);
	});

	test("answers an unknown id with 404 and a taken name with 409", async () => {
		const missing: Response = await patchJson(
			mockedApp({ update: rejecting(toProblem(404)) }).app,
			`${PLACES}/${ID}`,
			{ height: 1 },
		);
		expect(missing.status).toBe(404);
		const taken: Response = await patchJson(
			mockedApp({ update: rejecting(NAME_TAKEN) }).app,
			`${PLACES}/${ID}`,
			{ name: "Louvre" },
		);
		expect(taken.status).toBe(409);
		expect(await problemOf(taken)).toEqual(NAME_TAKEN);
	});
});

describe("DELETE /api/v1/places/{id}", () => {
	test("answers 204 without a body", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(`${PLACES}/${ID}`, {
			method: "DELETE",
		});
		expect(response.status).toBe(204);
		expect(await response.text()).toBe("");
		expect(calls).toEqual([["delete", ID]]);
	});

	test("answers an unknown id with 404", async () => {
		const response: Response = await mockedApp({
			delete: rejecting(toProblem(404)),
		}).app.request(`${PLACES}/${ID}`, { method: "DELETE" });
		expect(response.status).toBe(404);
	});
});
