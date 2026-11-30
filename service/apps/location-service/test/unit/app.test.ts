import { describe, expect, test } from "bun:test";
import { createRoute, z } from "@hono/zod-openapi";
import type {
	ConversionRequest,
	ConvertedPoint,
	ValidationErrorItem,
	ValidationProblem,
} from "@location-mcp/contracts";
import type { Context } from "hono";
import { HTTPException } from "hono/http-exception";
import type { App } from "../../src/app.ts";
import { createApp } from "../../src/app.ts";
import type { ServiceConfig } from "../../src/config.ts";
import type { IDatabaseProbe } from "../../src/database.ts";
import { PROBLEM_CONTENT_TYPE, ProblemError } from "../../src/problem.ts";
import type { IConversionService } from "../../src/services/conversion-service.ts";
import type { TestContainer } from "../support.ts";
import { BASE_CONFIG, createTestContainer } from "../support.ts";

const healthyProbe: IDatabaseProbe = {
	check: (): Promise<void> => Promise.resolve(),
};
const failingProbe: IDatabaseProbe = {
	check: (): Promise<void> =>
		Promise.reject(new Error("connect ECONNREFUSED 10.1.2.3:5432 secret-host")),
};

describe("health endpoints", () => {
	test("liveness reports status and version", async () => {
		const { container }: TestContainer = createTestContainer({
			version: { commit: "abc123", builtAt: "2026-01-01T00:00:00Z" },
		});
		const response: Response = await createApp(container.cradle).request(
			"/health",
		);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({
			status: "ok",
			version: "abc123",
			builtAt: "2026-01-01T00:00:00Z",
		});
	});

	test("the commit is reported as the version", async () => {
		const { container }: TestContainer = createTestContainer({
			version: { commit: "abc123" },
		});
		const response: Response = await createApp(container.cradle).request(
			"/health",
		);
		expect(await response.json()).toEqual({ status: "ok", version: "abc123" });
	});

	test("a development run reports dev", async () => {
		const { container }: TestContainer = createTestContainer();
		const response: Response = await createApp(container.cradle).request(
			"/health",
		);
		expect(await response.json()).toEqual({ status: "ok", version: "dev" });
	});

	test("readiness is 200 when the database answers", async () => {
		const { container }: TestContainer = createTestContainer({
			databaseProbe: healthyProbe,
		});
		const response: Response = await createApp(container.cradle).request(
			"/health/ready",
		);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual({ status: "ready" });
	});

	test("readiness is 503 problem details without internals when it does not", async () => {
		const { container }: TestContainer = createTestContainer({
			databaseProbe: failingProbe,
		});
		const response: Response = await createApp(container.cradle).request(
			"/health/ready",
		);
		expect(response.status).toBe(503);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		const text: string = await response.text();
		expect(JSON.parse(text)).toMatchObject({
			type: "about:blank",
			title: "Service Unavailable",
			status: 503,
		});
		expect(text).not.toContain("secret-host");
	});
});

describe("error handling", () => {
	test("an unknown route is 404 problem details", async () => {
		const { container }: TestContainer = createTestContainer();
		const response: Response = await createApp(container.cradle).request(
			"/nowhere",
		);
		expect(response.status).toBe(404);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		expect(await response.json()).toEqual({
			type: "about:blank",
			title: "Not Found",
			status: 404,
		});
	});

	test("an unexpected error is 500 without message or stack, and is logged", async () => {
		const { container, logs }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		app.get("/boom", (): Response => {
			throw new Error("database password is hunter2");
		});
		const response: Response = await app.request("/boom");
		expect(response.status).toBe(500);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		const text: string = await response.text();
		expect(JSON.parse(text)).toEqual({
			type: "about:blank",
			title: "Internal Server Error",
			status: 500,
		});
		expect(text).not.toContain("hunter2");
		const logged: Record<string, unknown> | undefined = logs.find(
			(line: Record<string, unknown>): boolean =>
				line["msg"] === "Unhandled error",
		);
		expect(JSON.stringify(logged)).toContain("hunter2");
	});

	test("an HTTP exception keeps its status", async () => {
		const { container }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		app.get("/teapot", (): Response => {
			throw new HTTPException(400, { message: "Nope" });
		});
		const response: Response = await app.request("/teapot");
		expect(response.status).toBe(400);
		expect(await response.json()).toEqual({
			type: "about:blank",
			title: "Bad Request",
			status: 400,
			detail: "Nope",
		});
	});

	test("a problem error is answered with its problem details", async () => {
		const { container }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		app.get("/taken", (): Response => {
			throw new ProblemError({
				type: "/api/v1/problems/place-name-taken",
				title: "Place Name Taken",
				status: 409,
				detail: "Another place has this name.",
			});
		});
		const response: Response = await app.request("/taken");
		expect(response.status).toBe(409);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		expect(await response.json()).toEqual({
			type: "/api/v1/problems/place-name-taken",
			title: "Place Name Taken",
			status: 409,
			detail: "Another place has this name.",
		});
	});

	test("request validation failures are 400 problem details", async () => {
		const { container }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		app.openapi(
			createRoute({
				method: "get",
				path: "/echo",
				request: { query: z.object({ n: z.coerce.number() }) },
				responses: { 200: { description: "ok" } },
			}),
			(c: Context) => c.body(null, 200),
		);
		const response: Response = await app.request("/echo?n=abc");
		expect(response.status).toBe(400);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
	});
});

describe("request logging", () => {
	test("one line per request with method, path, status and duration", async () => {
		const { container, logs }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		await app.request("/health");
		await app.request("/nowhere");
		const lines: Record<string, unknown>[] = logs.filter(
			(line: Record<string, unknown>): boolean => line["msg"] === "request",
		);
		expect(lines).toHaveLength(2);
		expect(lines[0]).toMatchObject({
			method: "GET",
			path: "/health",
			status: 200,
		});
		expect(typeof lines[0]?.["durationMs"]).toBe("number");
		expect(lines[1]).toMatchObject({
			method: "GET",
			path: "/nowhere",
			status: 404,
		});
	});
});

describe("validation errors", () => {
	function echoApp(): App {
		const { container }: TestContainer = createTestContainer();
		const app: App = createApp(container.cradle);
		app.openapi(
			createRoute({
				method: "get",
				path: "/echo/{id}",
				request: {
					params: z.object({ id: z.uuid() }),
					query: z.object({
						limit: z.coerce.number().int().min(1),
						cursor: z.string().min(1).optional(),
					}),
				},
				responses: { 200: { description: "ok" } },
			}),
			(c: Context) => c.body(null, 200),
		);
		return app;
	}

	test("names the query parameters that fail", async () => {
		const response: Response = await echoApp().request(
			"/echo/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90?limit=abc&cursor=",
		);
		expect(response.status).toBe(400);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		const problem: ValidationProblem =
			(await response.json()) as ValidationProblem;
		expect(problem).toMatchObject({
			type: "/api/v1/problems/validation-error",
			title: "Validation Error",
			status: 400,
		});
		expect(
			problem.errors
				.map(
					(error: ValidationErrorItem): string | undefined => error.parameter,
				)
				.sort(),
		).toEqual(["cursor", "limit"]);
		for (const error of problem.errors) {
			expect(error.pointer).toBeUndefined();
			expect(error.detail).not.toBe("");
		}
	});

	test("names the path parameter that fails", async () => {
		const response: Response = await echoApp().request("/echo/nope?limit=1");
		const problem: ValidationProblem =
			(await response.json()) as ValidationProblem;
		expect(problem.errors).toEqual([
			{ detail: expect.any(String) as string, parameter: "id" },
		]);
	});
});

describe("request body limit", () => {
	const LIMIT: number = 200;
	const config: ServiceConfig = {
		...BASE_CONFIG,
		http: { ...BASE_CONFIG.http, max_body_bytes: LIMIT },
	};
	const PATH: string = "/api/v1/conversions";
	const VALID: string = JSON.stringify({
		from: "ecef",
		to: "llh",
		point: { x: 6378137, y: 0, z: 0 },
	});

	interface LimitedApp {
		app: App;
		converted: ConversionRequest[];
	}

	function limitedApp(): LimitedApp {
		const converted: ConversionRequest[] = [];
		const conversionService: IConversionService = {
			convert: (request: ConversionRequest): ConvertedPoint => {
				converted.push(request);
				return { latitude: 0, longitude: 0, height: 0 };
			},
		};
		const { container }: TestContainer = createTestContainer({
			config,
			conversionService,
		});
		return { app: createApp(container.cradle), converted };
	}

	function bodyOfSize(size: number): string {
		return VALID + " ".repeat(size - VALID.length);
	}

	async function expectTooLarge(response: Response): Promise<void> {
		expect(response.status).toBe(413);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		expect(await response.json()).toEqual({
			type: "about:blank",
			title: "Content Too Large",
			status: 413,
		});
	}

	/** A body without a declared length: Request sends a stream chunked. */
	function chunked(
		text: string,
		chunkSize: number,
	): ReadableStream<Uint8Array> {
		const bytes: Uint8Array = new TextEncoder().encode(text);
		let offset: number = 0;
		return new ReadableStream<Uint8Array>({
			pull(controller: ReadableStreamDefaultController<Uint8Array>): void {
				if (offset >= bytes.length) {
					controller.close();
					return;
				}
				controller.enqueue(bytes.slice(offset, offset + chunkSize));
				offset += chunkSize;
			},
		});
	}

	async function postChunked(app: App, text: string): Promise<Response> {
		return await app.request(PATH, {
			method: "POST",
			headers: { "Content-Type": "application/json" },
			body: chunked(text, 50),
			duplex: "half",
		});
	}

	test("refuses a declared length over the limit without reaching the handler", async () => {
		const { app, converted }: LimitedApp = limitedApp();
		const body: string = bodyOfSize(LIMIT + 1);
		await expectTooLarge(
			await app.request(PATH, {
				method: "POST",
				headers: {
					"Content-Type": "application/json",
					"Content-Length": String(body.length),
				},
				body,
			}),
		);
		expect(converted).toEqual([]);
	});

	test("refuses a chunked body that grows past the limit without reaching the handler", async () => {
		const { app, converted }: LimitedApp = limitedApp();
		await expectTooLarge(await postChunked(app, bodyOfSize(LIMIT + 1)));
		expect(converted).toEqual([]);
	});

	test("processes a body exactly at the limit, declared or chunked", async () => {
		const { app, converted }: LimitedApp = limitedApp();
		const body: string = bodyOfSize(LIMIT);
		const declared: Response = await app.request(PATH, {
			method: "POST",
			headers: {
				"Content-Type": "application/json",
				"Content-Length": String(LIMIT),
			},
			body,
		});
		expect(declared.status).toBe(200);
		expect((await postChunked(app, body)).status).toBe(200);
		expect(converted).toHaveLength(2);
	});
});
