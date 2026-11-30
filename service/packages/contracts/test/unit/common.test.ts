import { describe, expect, test } from "bun:test";
import {
	cursorSchema,
	DEFAULT_PAGE_LIMIT,
	idSchema,
	MAX_PAGE_LIMIT,
	pageLimitSchema,
	timestampSchema,
} from "../../src/index.ts";

describe("idSchema", () => {
	test("accepts a UUIDv7 and rejects other strings", () => {
		expect(idSchema.safeParse(Bun.randomUUIDv7()).success).toBe(true);
		expect(idSchema.safeParse("not-a-uuid").success).toBe(false);
	});
});

describe("timestampSchema", () => {
	test("accepts ISO 8601 UTC with milliseconds only", () => {
		expect(timestampSchema.safeParse(new Date().toISOString()).success).toBe(
			true,
		);
		expect(timestampSchema.safeParse("2026-03-14T09:26:53Z").success).toBe(
			false,
		);
		expect(
			timestampSchema.safeParse("2026-03-14T09:26:53.589+02:00").success,
		).toBe(false);
	});
});

describe("pageLimitSchema", () => {
	test("defaults, coerces query strings and bounds", () => {
		expect(pageLimitSchema.parse(undefined)).toBe(DEFAULT_PAGE_LIMIT);
		expect(pageLimitSchema.parse("2")).toBe(2);
		expect(pageLimitSchema.parse(String(MAX_PAGE_LIMIT))).toBe(100);
		for (const bad of ["0", "101", "1.5", "abc"]) {
			expect(pageLimitSchema.safeParse(bad).success).toBe(false);
		}
	});
});

describe("cursorSchema", () => {
	test("is a non-empty string", () => {
		expect(cursorSchema.safeParse("abc").success).toBe(true);
		expect(cursorSchema.safeParse("").success).toBe(false);
	});
});
