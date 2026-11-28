import { describe, expect, test } from "bun:test";
import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DEV_VERSION, readVersion } from "../../src/version.ts";

describe("VERSION file", () => {
	test("is read from the given directory", async () => {
		const directory: string = await mkdtemp(
			join(tmpdir(), "location-service-"),
		);
		await writeFile(
			join(directory, "VERSION"),
			"abc123 2026-01-01T00:00:00Z\n",
		);
		expect(await readVersion(directory)).toEqual({
			commit: "abc123",
			builtAt: "2026-01-01T00:00:00Z",
		});
	});

	test("is dev when the file is absent", async () => {
		const directory: string = await mkdtemp(
			join(tmpdir(), "location-service-"),
		);
		expect(await readVersion(directory)).toEqual(DEV_VERSION);
		expect(DEV_VERSION.commit).toBe("dev");
	});
});
