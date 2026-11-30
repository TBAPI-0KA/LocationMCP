import { describe, expect, test } from "bun:test";
import type { ServiceConfig } from "../../src/config.ts";
import {
	ConfigError,
	parseConfigPath,
	validateConfig,
} from "../../src/config.ts";
import { BASE_CONFIG } from "../support.ts";

function messageOf(action: () => unknown): string {
	try {
		action();
	} catch (error: unknown) {
		expect(error).toBeInstanceOf(ConfigError);
		return (error as Error).message;
	}
	throw new Error("Expected the action to throw.");
}

function withoutPassword(): unknown {
	const document: ServiceConfig = structuredClone(BASE_CONFIG);
	Reflect.deleteProperty(document.database, "password");
	return document;
}

describe("configuration validation", () => {
	test("accepts a complete document", () => {
		expect(validateConfig(structuredClone(BASE_CONFIG))).toEqual(BASE_CONFIG);
	});

	test("names a missing key", () => {
		expect(messageOf(() => validateConfig(withoutPassword()))).toContain(
			"database.password",
		);
	});

	test("names an unknown key", () => {
		const document: unknown = {
			...BASE_CONFIG,
			http: { ...BASE_CONFIG.http, colour: "red" },
		};
		expect(messageOf(() => validateConfig(document))).toContain(
			"http.colour: unknown key",
		);
	});

	test("names an unknown section", () => {
		expect(
			messageOf(() => validateConfig({ ...BASE_CONFIG, extra: {} })),
		).toContain("extra: unknown key");
	});

	test("reports every problem at once", () => {
		const document: unknown = {
			...BASE_CONFIG,
			http: {
				host: "127.0.0.1",
				port: "43260",
				shutdown_grace_ms: 1000,
				nope: true,
			},
			log: { level: "loud" },
		};
		const message: string = messageOf(() => validateConfig(document));
		expect(message).toContain("http.port");
		expect(message).toContain("http.nope");
		expect(message).toContain("log.level");
	});

	test("rejects a missing section", () => {
		expect(
			messageOf(() =>
				validateConfig({ http: BASE_CONFIG.http, log: BASE_CONFIG.log }),
			),
		).toContain("database");
	});
});

describe("http limits", () => {
	function withHttp(overrides: object): unknown {
		return { ...BASE_CONFIG, http: { ...BASE_CONFIG.http, ...overrides } };
	}

	test("accepts whole seconds from 1 to 89 as the idle timeout", () => {
		for (const value of [1000, 30000, 89000]) {
			expect(
				validateConfig(withHttp({ idle_timeout_ms: value })).http
					.idle_timeout_ms,
			).toBe(value);
		}
	});

	test("rejects an idle timeout that is not a multiple of 1000 or out of range", () => {
		for (const value of [1500, 300000, 256000, 0, 500, -1000, 30000.5]) {
			expect(
				messageOf(() => validateConfig(withHttp({ idle_timeout_ms: value }))),
			).toContain("http.idle_timeout_ms");
		}
	});

	test("names the heartbeat for an idle timeout of 90 seconds or more", () => {
		for (const value of [90000, 120000, 255000]) {
			const message: string = messageOf(() =>
				validateConfig(withHttp({ idle_timeout_ms: value })),
			);
			expect(message).toContain("http.idle_timeout_ms: must be below 90000");
			expect(message).toContain("heartbeat");
		}
	});

	test("rejects a body limit that is not a positive integer", () => {
		for (const value of [0, -1, 1.5, "1048576"]) {
			expect(
				messageOf(() => validateConfig(withHttp({ max_body_bytes: value }))),
			).toContain("http.max_body_bytes");
		}
	});

	test("requires both keys", () => {
		const http: Record<string, unknown> = { ...BASE_CONFIG.http };
		Reflect.deleteProperty(http, "max_body_bytes");
		Reflect.deleteProperty(http, "idle_timeout_ms");
		const message: string = messageOf(() =>
			validateConfig({ ...BASE_CONFIG, http }),
		);
		expect(message).toContain("http.max_body_bytes");
		expect(message).toContain("http.idle_timeout_ms");
	});
});

describe("jobs limits", () => {
	function withJobs(overrides: object): unknown {
		return { ...BASE_CONFIG, jobs: { ...BASE_CONFIG.jobs, ...overrides } };
	}

	test("accepts a zero point delay", () => {
		expect(
			validateConfig(withJobs({ point_delay_ms: 0 })).jobs.point_delay_ms,
		).toBe(0);
	});

	test("rejects counts and an interval that are not positive integers", () => {
		for (const key of ["max_points", "concurrency", "progress_interval_ms"]) {
			for (const value of [0, -1, 1.5, "2"]) {
				expect(
					messageOf(() => validateConfig(withJobs({ [key]: value }))),
				).toContain(`jobs.${key}`);
			}
		}
	});

	test("rejects a point delay that is negative or fractional", () => {
		for (const value of [-1, 0.5, "20"]) {
			expect(
				messageOf(() => validateConfig(withJobs({ point_delay_ms: value }))),
			).toContain("jobs.point_delay_ms");
		}
	});

	test("requires the section and every key", () => {
		expect(
			messageOf(() =>
				validateConfig({
					http: BASE_CONFIG.http,
					database: BASE_CONFIG.database,
					log: BASE_CONFIG.log,
				}),
			),
		).toContain("jobs");
		const message: string = messageOf(() =>
			validateConfig({ ...BASE_CONFIG, jobs: { max_points: 10 } }),
		);
		expect(message).toContain("jobs.concurrency");
		expect(message).toContain("jobs.point_delay_ms");
		expect(message).toContain("jobs.progress_interval_ms");
	});
});

describe("--config argument", () => {
	test("returns the path", () => {
		expect(parseConfigPath(["--config", "a.toml"])).toBe("a.toml");
	});

	test("is required", () => {
		const message: string = messageOf(() => parseConfigPath([]));
		expect(message).toContain("Missing --config");
		expect(message).toContain("Usage:");
	});

	test("rejects unknown arguments with the usage", () => {
		expect(
			messageOf(() => parseConfigPath(["--config", "a.toml", "--port", "1"])),
		).toContain("Usage:");
	});
});
