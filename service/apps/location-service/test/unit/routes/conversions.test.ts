import { describe, expect, test } from "bun:test";
import type {
	BatchConversionRequest,
	ConversionRequest,
	ConvertedPoint,
	Job,
	JobResult,
	LlhPoint,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import type { IJobService } from "../../../src/services/job-service.ts";
import type { TestContainer } from "../../support.ts";
import { BASE_CONFIG, createTestContainer } from "../../support.ts";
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

describe("POST /api/v1/conversions/batch", () => {
	const BATCH_PATH: string = `${PATH}/batch`;
	const JOB: Job = {
		id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
		status: "queued",
		from: "llh",
		to: "ecef",
		total: 2,
		processed: 0,
		createdAt: "2026-03-14T09:26:53.589Z",
		updatedAt: "2026-03-14T09:26:53.589Z",
	};

	interface MockedJobApp {
		app: App;
		requests: BatchConversionRequest[];
	}

	/** An app whose job service records the submitted requests and answers JOB. */
	function mockedJobApp(): MockedJobApp {
		const requests: BatchConversionRequest[] = [];
		const jobService: IJobService = {
			submit: (request: BatchConversionRequest): Promise<Job> => {
				requests.push(request);
				return Promise.resolve(JOB);
			},
			get: (): Promise<Job> => Promise.reject(new Error("unexpected call")),
			result: (): Promise<JobResult> =>
				Promise.reject(new Error("unexpected call")),
			cancel: (): Promise<Job> => Promise.reject(new Error("unexpected call")),
		};
		const { container }: TestContainer = createTestContainer({ jobService });
		return { app: createApp(container.cradle), requests };
	}

	test("answers 202 with the job and its Location, given the parsed request", async () => {
		const { app, requests }: MockedJobApp = mockedJobApp();
		const response: Response = await postJson(app, BATCH_PATH, {
			from: "llh",
			to: "ecef",
			points: [
				{ latitude: 10, longitude: 20 },
				{ latitude: 11, longitude: 21, height: 5 },
			],
		});
		expect(response.status).toBe(202);
		expect(response.headers.get("location")).toBe(`/api/v1/jobs/${JOB.id}`);
		expect(await response.json()).toEqual(JOB);
		expect(requests).toEqual([
			{
				from: "llh",
				to: "ecef",
				points: [
					{ latitude: 10, longitude: 20, height: 0 },
					{ latitude: 11, longitude: 21, height: 5 },
				],
			},
		]);
	});

	test("rejects more points than the configured maximum without submitting", async () => {
		const { app, requests }: MockedJobApp = mockedJobApp();
		const response: Response = await postJson(app, BATCH_PATH, {
			from: "llh",
			to: "ecef",
			points: Array.from(
				{ length: BASE_CONFIG.jobs.max_points + 1 },
				(): LlhPoint => ({ latitude: 1, longitude: 2, height: 0 }),
			),
		});
		expect(await pointersOf(response)).toEqual(["#/points"]);
		expect(requests).toEqual([]);
	});

	test("rejects an empty batch", async () => {
		const response: Response = await postJson(mockedJobApp().app, BATCH_PATH, {
			from: "llh",
			to: "ecef",
			points: [],
		});
		expect(await pointersOf(response)).toEqual(["#/points"]);
	});

	test("rejects an invalid point at the pointer of its index", async () => {
		const response: Response = await postJson(mockedJobApp().app, BATCH_PATH, {
			from: "llh",
			to: "ecef",
			points: [
				{ latitude: 1, longitude: 2 },
				{ latitude: 1, longitude: 2 },
				{ latitude: 1, longitude: 2 },
				{ latitude: 91, longitude: 2 },
			],
		});
		expect(await pointersOf(response)).toEqual(["#/points/3/latitude"]);
	});

	test("requires an origin whenever a frame is ENU", async () => {
		const response: Response = await postJson(mockedJobApp().app, BATCH_PATH, {
			from: "llh",
			to: "enu",
			points: [{ latitude: 1, longitude: 2 }],
		});
		expect(await pointersOf(response)).toEqual(["#/origin"]);
	});
});
