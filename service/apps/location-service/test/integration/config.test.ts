import { describe, expect, test } from "bun:test";
import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { ServiceConfig } from "../../src/config.ts";
import { loadConfig } from "../../src/config.ts";
import { REPO_ROOT } from "../support.ts";

async function rejectionOf(promise: Promise<unknown>): Promise<string> {
	try {
		await promise;
	} catch (error: unknown) {
		return (error as Error).message;
	}
	throw new Error("Expected the promise to reject.");
}

describe("configuration loading", () => {
	test("the shipped local and test files are valid", async () => {
		for (const environment of ["local", "test"]) {
			const config: ServiceConfig = await loadConfig(
				join(REPO_ROOT, "config", `location-service.${environment}.toml`),
			);
			expect(config.http.host).toBe("127.0.0.1");
			expect(config.http.port).toBe(43260);
			expect(config.database.port).toBe(43262);
		}
	});

	test("reports a file that cannot be read", async () => {
		expect(
			await rejectionOf(
				loadConfig(join(tmpdir(), "location-service-missing.toml")),
			),
		).toContain("Cannot read");
	});

	test("reports malformed TOML", async () => {
		const file: string = join(
			await mkdtemp(join(tmpdir(), "location-service-")),
			"bad.toml",
		);
		await writeFile(file, "[http\nport = ");
		expect(await rejectionOf(loadConfig(file))).toContain("not valid TOML");
	});
});
