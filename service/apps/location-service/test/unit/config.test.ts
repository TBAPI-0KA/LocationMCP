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

	test("accepts whole seconds from 1 to 255 as the idle timeout", () => {
		for (const value of [1000, 30000, 255000]) {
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
