import { afterEach, describe, expect, test } from "bun:test";
import type { AwilixContainer } from "awilix";
import type { App } from "../../src/app.ts";
import { createApp } from "../../src/app.ts";
import type { ServiceConfig } from "../../src/config.ts";
import type { Cradle } from "../../src/container.ts";
import { PROBLEM_CONTENT_TYPE } from "../../src/problem.ts";
import type { TestContainer } from "../support.ts";
import { createTestContainer, loadTestConfig } from "../support.ts";
import { migratedContainer } from "./support.ts";

const containers: AwilixContainer<Cradle>[] = [];

function appFor(config: ServiceConfig): App {
	const { container }: TestContainer = createTestContainer({ config });
	containers.push(container);
	return createApp(container.cradle);
}

afterEach(async (): Promise<void> => {
	await Promise.all(
		containers
			.splice(0)
			.map((container: AwilixContainer<Cradle>) => container.dispose()),
	);
});

describe("health against the test database", () => {
	test("liveness answers without touching the database", async () => {
		const config: ServiceConfig = await loadTestConfig();
		const response: Response = await appFor(config).request("/health");
		expect(response.status).toBe(200);
		expect(await response.json()).toMatchObject({
			status: "ok",
			version: "dev",
		});
	});

	test("readiness is 200 against location_test", async () => {
		const config: ServiceConfig = await loadTestConfig();
		expect(config.database.name).toBe("location_test");
		// Startup connects the data source; the probe only queries through it.
		const container: AwilixContainer<Cradle> = await migratedContainer();
		containers.push(container);
		const app: App = createApp(container.cradle);
		for (let attempt: number = 0; attempt < 2; attempt++) {
			const response: Response = await app.request("/health/ready");
			expect(response.status).toBe(200);
			expect(await response.json()).toEqual({ status: "ready" });
		}
	});

	test("readiness is 503 problem details when the database is unreachable", async () => {
		const config: ServiceConfig = await loadTestConfig();
		// 43269 is reserved for the project and nothing listens on it.
		const app: App = appFor({
			...config,
			database: { ...config.database, port: 43269 },
		});
		const response: Response = await app.request("/health/ready");
		expect(response.status).toBe(503);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		const text: string = await response.text();
		expect(JSON.parse(text)).toMatchObject({
			type: "about:blank",
			status: 503,
		});
		expect(text).not.toContain("43269");
	});
});
