import { describe, expect, test } from "bun:test";
import { createRoute, z } from "@hono/zod-openapi";
import type { Context } from "hono";
import { HTTPException } from "hono/http-exception";
import type { App } from "../../src/app.ts";
import { createApp } from "../../src/app.ts";
import type { IDatabaseProbe } from "../../src/database.ts";
import { PROBLEM_CONTENT_TYPE } from "../../src/problem.ts";
import type { TestContainer } from "../support.ts";
import { createTestContainer } from "../support.ts";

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
