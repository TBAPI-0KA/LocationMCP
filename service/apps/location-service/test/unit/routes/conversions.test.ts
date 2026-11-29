import { describe, expect, test } from "bun:test";
import type {
	ConversionRequest,
	ConvertedPoint,
	LlhPoint,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import type { TestContainer } from "../../support.ts";
import { createTestContainer } from "../../support.ts";
import { pointersOf, postJson, problemOf } from "./support.ts";

const PATH: string = "/api/v1/conversions";
const ORIGIN: LlhPoint = { latitude: 48.8584, longitude: 2.2945, height: 35 };

interface MockedApp {
	app: App;
	requests: ConversionRequest[];
}

/** An app whose conversion service records its requests and answers a fixed point. */
function mockedApp(answer: ConvertedPoint = { x: 1, y: 2, z: 3 }): MockedApp {
	const requests: ConversionRequest[] = [];
	const conversionService: IConversionService = {
		convert: (request: ConversionRequest): ConvertedPoint => {
			requests.push(request);
			return answer;
		},
	};
	const { container }: TestContainer = createTestContainer({
		conversionService,
	});
	return { app: createApp(container.cradle), requests };
}

describe("POST /api/v1/conversions", () => {
	test("answers the converted point of the service, given the parsed request", async () => {
		const { app, requests }: MockedApp = mockedApp();
		const response: Response = await postJson(app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: 10, longitude: 20 },
		});
		expect(response.status).toBe(200);
		expect(response.headers.get("content-type")).toContain("application/json");
		expect(await response.json()).toEqual({ point: { x: 1, y: 2, z: 3 } });
		expect(requests).toEqual([
			{
				from: "llh",
				to: "ecef",
				point: { latitude: 10, longitude: 20, height: 0 },
			},
		]);
	});

	test("accepts the range boundaries", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: -90, longitude: 180 },
		});
		expect(response.status).toBe(200);
	});

	test("requires an origin whenever a frame is ENU", async () => {
		for (const [from, to, point] of [
			["llh", "enu", { latitude: 1, longitude: 2 }],
			["enu", "llh", { east: 1, north: 2, up: 3 }],
			["enu", "enu", { east: 1, north: 2, up: 3 }],
		] as const) {
			const response: Response = await postJson(mockedApp().app, PATH, {
				from,
				to,
				point,
			});
			expect(await pointersOf(response)).toEqual(["#/origin"]);
		}
	});

	test("does not require an origin for LLH and ECEF, and passes it on when given", async () => {
		const { app, requests }: MockedApp = mockedApp();
		const response: Response = await postJson(app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: 1, longitude: 2 },
			origin: ORIGIN,
		});
		expect(response.status).toBe(200);
		expect(requests[0]?.origin).toEqual(ORIGIN);
	});

	test("rejects a latitude out of range at its pointer", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: 90.5, longitude: 0 },
		});
		expect(await pointersOf(response)).toEqual(["#/point/latitude"]);
	});

	test("rejects an infinite number", async () => {
		const response: Response = await postJson(
			mockedApp().app,
			PATH,
			'{"from":"ecef","to":"llh","point":{"x":1e999,"y":0,"z":0}}',
		);
		expect(await pointersOf(response)).toEqual(["#/point/x"]);
	});

	test("rejects heights and components beyond 1e9 meters", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "ecef",
			to: "llh",
			point: { x: 1.5e9, y: 0, z: -1.5e9 },
		});
		expect(await pointersOf(response)).toEqual(["#/point/x", "#/point/z"]);
	});

	test("rejects an unknown member of the point", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: 1, longitude: 2, heigth: 3 },
		});
		expect(await pointersOf(response)).toEqual(["#/point/heigth"]);
	});

	test("lists every invalid field", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "llh",
			to: "ecef",
			point: { latitude: 91 },
		});
		expect((await pointersOf(response)).sort()).toEqual([
			"#/point/latitude",
			"#/point/longitude",
		]);
	});

	test("rejects an unknown frame", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, {
			from: "utm",
			to: "ecef",
			point: {},
		});
		expect(await pointersOf(response)).toEqual(["#/from"]);
	});

	test("rejects a body that is not JSON with plain problem details", async () => {
		const response: Response = await postJson(mockedApp().app, PATH, "{nope");
		expect(response.status).toBe(400);
		expect(await response.json()).toMatchObject({
			type: "about:blank",
			title: "Bad Request",
			status: 400,
		});
	});

	test("answers 415 problem details to a body that does not declare JSON", async () => {
		for (const headers of [{ "Content-Type": "text/plain" }, {}]) {
			const response: Response = await mockedApp().app.request(PATH, {
				method: "POST",
				headers,
				body: "from=llh",
			});
			expect(response.status).toBe(415);
			expect(await problemOf(response)).toMatchObject({
				type: "about:blank",
				title: "Unsupported Media Type",
			});
		}
	});
});

describe("POST /api/v1/conversions with the real service", () => {
	function realApp(): App {
		return createApp(createTestContainer().container.cradle);
	}

	test("keeps the point of the same frame and gives it height 0", async () => {
		const response: Response = await postJson(realApp(), PATH, {
			from: "llh",
			to: "llh",
			point: { latitude: 12.5, longitude: -45.25 },
		});
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			point: { latitude: 12.5, longitude: -45.25, height: 0 },
		});
	});

	test("converts the origin itself to the center of its plane", async () => {
		const response: Response = await postJson(realApp(), PATH, {
			from: "llh",
			to: "enu",
			point: ORIGIN,
			origin: ORIGIN,
		});
		const { point }: { point: Record<string, number> } =
			(await response.json()) as { point: Record<string, number> };
		for (const member of ["east", "north", "up"]) {
			expect(Math.abs(point[member] ?? Number.NaN)).toBeLessThan(1e-6);
		}
	});
});
