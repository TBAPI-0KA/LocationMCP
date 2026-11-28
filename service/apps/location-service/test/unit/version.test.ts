import { describe, expect, test } from "bun:test";
import { parseVersion } from "../../src/version.ts";

describe("VERSION", () => {
	test("parses commit and build time", () => {
		expect(parseVersion("e5fcdb1-dirty 2026-11-30T18:05:00Z\n")).toEqual({
			commit: "e5fcdb1-dirty",
			builtAt: "2026-11-30T18:05:00Z",
		});
	});

	test("parses a commit alone", () => {
		expect(parseVersion("e5fcdb1")).toEqual({ commit: "e5fcdb1" });
	});

	test("rejects an empty file", () => {
		expect(() => parseVersion("  \n")).toThrow(/empty/);
	});
});
