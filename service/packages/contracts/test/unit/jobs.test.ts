import { describe, expect, test } from "bun:test";
import {
	JOB_STATUSES,
	jobIdParamsSchema,
	jobResultSchema,
	jobSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

const QUEUED: object = {
	id: Bun.randomUUIDv7(),
	status: "queued",
	from: "llh",
	to: "ecef",
	total: 100,
	processed: 0,
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

describe("jobSchema", () => {
	test("parses a queued job without the members that do not apply yet", () => {
		expect(jobSchema.parse(QUEUED)).toEqual(QUEUED as never);
	});

	test("parses a failed job with origin, times and error", () => {
		const job: object = {
			...QUEUED,
			status: "failed",
			to: "enu",
			origin: { latitude: 1, longitude: 2, height: 0 },
			startedAt: "2026-03-14T09:26:54.000Z",
			finishedAt: "2026-03-14T09:26:55.000Z",
			error: "interrupted",
		};
		expect(jobSchema.parse(job)).toEqual(job as never);
	});

	test("accepts each status and rejects others", () => {
		for (const status of JOB_STATUSES) {
			expect(jobSchema.safeParse({ ...QUEUED, status }).success).toBe(true);
		}
		expect(issuePaths(jobSchema, { ...QUEUED, status: "paused" })).toEqual([
			"status",
		]);
	});

	test("counts are non-negative integers", () => {
		expect(issuePaths(jobSchema, { ...QUEUED, processed: -1 })).toEqual([
			"processed",
		]);
		expect(issuePaths(jobSchema, { ...QUEUED, total: 1.5 })).toEqual(["total"]);
	});
});

describe("jobResultSchema", () => {
	test("holds the converted points in order", () => {
		const result: object = {
			points: [
				{ x: 1, y: 2, z: 3 },
				{ x: 4, y: 5, z: 6 },
			],
		};
		expect(jobResultSchema.parse(result)).toEqual(result as never);
	});
});

describe("jobIdParamsSchema", () => {
	test("needs a UUID id", () => {
		expect(
			jobIdParamsSchema.safeParse({ id: Bun.randomUUIDv7() }).success,
		).toBe(true);
		expect(issuePaths(jobIdParamsSchema, { id: "1" })).toEqual(["id"]);
	});
});
