import { describe, expect, test } from "bun:test";
import type {
	AreaRequest,
	AreaResult,
	DestinationRequest,
	DestinationResult,
	DistanceRequest,
	DistanceResult,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { IMeasurementService } from "../../../src/services/measurement-service.ts";
import type { TestContainer } from "../../support.ts";
import { createTestContainer } from "../../support.ts";
import { pointersOf, postJson } from "./support.ts";

const DISTANCE: string = "/api/v1/geodesy/distance";
const DESTINATION: string = "/api/v1/geodesy/destination";
const AREA: string = "/api/v1/geodesy/area";

interface Recorded {
	distance: DistanceRequest[];
	destination: DestinationRequest[];
	area: AreaRequest[];
}

interface MockedApp {
	app: App;
	requests: Recorded;
}

/** An app whose measurement service records its requests and answers fixed results. */
function mockedApp(): MockedApp {
	const requests: Recorded = { distance: [], destination: [], area: [] };
	const measurementService: IMeasurementService = {
		distance: (request: DistanceRequest): DistanceResult => {
			requests.distance.push(request);
			return { distance: 12.5, method: request.method, initialAzimuth: 1 };
		},
		destination: (request: DestinationRequest): DestinationResult => {
			requests.destination.push(request);
			return { point: request.origin, finalAzimuth: request.azimuth };
		},
		area: (request: AreaRequest): AreaResult => {
			requests.area.push(request);
			return { area: 100, perimeter: 40 };
		},
	};
	const { container }: TestContainer = createTestContainer({
		measurementService,
	});
	return { app: createApp(container.cradle), requests };
}

const FROM: { latitude: number; longitude: number } = {
	latitude: 0,
	longitude: 0,
};
const TO: { latitude: number; longitude: number } = {
	latitude: 0,
	longitude: 90,
};

describe("POST /api/v1/geodesy/distance", () => {
	test("answers the service's result and defaults the method to geodesic", async () => {
		const { app, requests }: MockedApp = mockedApp();
		const response: Response = await postJson(app, DISTANCE, {
			from: FROM,
			to: TO,
		});
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			distance: 12.5,
			method: "geodesic",
			initialAzimuth: 1,
		});
		expect(requests.distance).toEqual([
			{
				from: { ...FROM, height: 0 },
				to: { ...TO, height: 0 },
				method: "geodesic",
			},
		]);
	});

	test("passes on each method", async () => {
		const { app, requests }: MockedApp = mockedApp();
		for (const method of ["geodesic", "haversine", "chord"]) {
			const response: Response = await postJson(app, DISTANCE, {
				from: FROM,
				to: TO,
				method,
			});
			expect(response.status).toBe(200);
		}
		expect(
			requests.distance.map(
				(request: DistanceRequest): string => request.method,
			),
		).toEqual(["geodesic", "haversine", "chord"]);
	});

	test("rejects an unknown method", async () => {
		const response: Response = await postJson(mockedApp().app, DISTANCE, {
			from: FROM,
			to: TO,
			method: "vincenty",
		});
		expect(await pointersOf(response)).toEqual(["#/method"]);
	});

	test("rejects invalid points at their pointers", async () => {
		const response: Response = await postJson(mockedApp().app, DISTANCE, {
			from: { latitude: 100, longitude: 0 },
			to: { latitude: 0, longitude: 181 },
		});
		expect((await pointersOf(response)).sort()).toEqual([
			"#/from/latitude",
			"#/to/longitude",
		]);
	});
});

describe("POST /api/v1/geodesy/destination", () => {
	test("answers the service's result", async () => {
		const { app, requests }: MockedApp = mockedApp();
		const response: Response = await postJson(app, DESTINATION, {
			origin: { latitude: 10, longitude: 20, height: 120 },
			azimuth: 45,
			distance: 1000,
		});
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			point: { latitude: 10, longitude: 20, height: 120 },
			finalAzimuth: 45,
		});
		expect(requests.destination).toHaveLength(1);
	});

	test("accepts distance 0", async () => {
		const response: Response = await postJson(mockedApp().app, DESTINATION, {
			origin: FROM,
			azimuth: 0,
			distance: 0,
		});
		expect(response.status).toBe(200);
	});

	test("rejects azimuth 360 and negative distances", async () => {
		const response: Response = await postJson(mockedApp().app, DESTINATION, {
			origin: FROM,
			azimuth: 360,
			distance: -1,
		});
		expect((await pointersOf(response)).sort()).toEqual([
			"#/azimuth",
			"#/distance",
		]);
	});
});

describe("POST /api/v1/geodesy/area", () => {
	test("answers the service's result", async () => {
		const { app, requests }: MockedApp = mockedApp();
		const response: Response = await postJson(app, AREA, {
			vertices: [FROM, TO, { latitude: 90, longitude: 0 }],
		});
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({ area: 100, perimeter: 40 });
		expect(requests.area[0]?.vertices).toHaveLength(3);
	});

	test("rejects fewer than three vertices", async () => {
		const response: Response = await postJson(mockedApp().app, AREA, {
			vertices: [FROM, TO],
		});
		expect(await pointersOf(response)).toEqual(["#/vertices"]);
	});

	test("points at the index of an invalid vertex", async () => {
		const response: Response = await postJson(mockedApp().app, AREA, {
			vertices: [FROM, TO, { latitude: 95, longitude: 0 }],
		});
		expect(await pointersOf(response)).toEqual(["#/vertices/2/latitude"]);
	});
});

describe("measurement routes with the real service", () => {
	function realApp(): App {
		return createApp(createTestContainer().container.cradle);
	}

	test("a distance without a method names geodesic", async () => {
		const response: Response = await postJson(realApp(), DISTANCE, {
			from: { latitude: 35.602540598169, longitude: 0 },
			to: {
				latitude: -19.406200172031696834,
				longitude: 78.995799629955596127,
			},
		});
		const result: DistanceResult = (await response.json()) as DistanceResult;
		expect(result.method).toBe("geodesic");
		expect(Math.abs(result.distance - 10299779.6328425)).toBeLessThan(1e-3);
	});

	test("coincident points have no azimuth in the response", async () => {
		const response: Response = await postJson(realApp(), DISTANCE, {
			from: FROM,
			to: FROM,
		});
		expect(await response.json()).toEqual({ distance: 0, method: "geodesic" });
	});

	test("a destination at distance 0 is the origin, within 1e-9 degrees", async () => {
		const response: Response = await postJson(realApp(), DESTINATION, {
			origin: { latitude: 35.5, longitude: 139.7 },
			azimuth: 72.5,
			distance: 0,
		});
		const result: DestinationResult =
			(await response.json()) as DestinationResult;
		expect(Math.abs(result.point.latitude - 35.5)).toBeLessThan(1e-9);
		expect(Math.abs(result.point.longitude - 139.7)).toBeLessThan(1e-9);
		expect(Math.abs(result.finalAzimuth - 72.5)).toBeLessThan(1e-9);
	});
});
