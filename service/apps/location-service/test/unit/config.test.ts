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
