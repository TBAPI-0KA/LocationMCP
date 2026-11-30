import { describe, expect, test } from "bun:test";
import type { z } from "@hono/zod-openapi";
import {
	jobFinishedProblemSchema,
	jobNotCompletedProblemSchema,
	PROBLEM_TITLES,
	PROBLEM_TYPES,
	placeNameTakenProblemSchema,
	problemDetailsSchema,
	validationErrorItemSchema,
	validationProblemSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

describe("problemDetailsSchema", () => {
	test("parses a plain HTTP error", () => {
		const problem: object = {
			type: "about:blank",
			title: "Not Found",
			status: 404,
		};
		expect(problemDetailsSchema.parse(problem)).toEqual(problem as never);
		expect(
			problemDetailsSchema.parse({ ...problem, detail: "gone" }),
		).toHaveProperty("detail", "gone");
	});

	test("needs type, title and a status code", () => {
		expect(issuePaths(problemDetailsSchema, { type: "about:blank" })).toEqual([
			"title",
			"status",
		]);
		expect(
			issuePaths(problemDetailsSchema, {
				type: "about:blank",
				title: "x",
				status: 99,
			}),
		).toEqual(["status"]);
	});
});

describe("validationErrorItemSchema", () => {
	test("has either a pointer or a parameter", () => {
		expect(
			validationErrorItemSchema.safeParse({ detail: "d", pointer: "#/a" })
				.success,
		).toBe(true);
		expect(
			validationErrorItemSchema.safeParse({ detail: "d", parameter: "limit" })
				.success,
		).toBe(true);
		expect(issuePaths(validationErrorItemSchema, { detail: "d" })).toEqual([
			"",
		]);
		expect(
			issuePaths(validationErrorItemSchema, {
				detail: "d",
				pointer: "#/a",
				parameter: "a",
			}),
		).toEqual([""]);
	});
});

describe("validationProblemSchema", () => {
	const problem: object = {
		type: PROBLEM_TYPES.validationError,
		title: PROBLEM_TITLES.validationError,
		status: 400,
		errors: [
			{ detail: "too big", pointer: "#/point/latitude" },
			{ detail: "bad", parameter: "limit" },
		],
	};

	test("parses the validation problem with its errors", () => {
		expect(validationProblemSchema.parse(problem)).toEqual(problem as never);
	});

	test("fixes type and status and requires errors", () => {
		expect(
			issuePaths(validationProblemSchema, { ...problem, type: "about:blank" }),
		).toEqual(["type"]);
		expect(
			issuePaths(validationProblemSchema, { ...problem, status: 409 }),
		).toEqual(["status"]);
		expect(
			issuePaths(validationProblemSchema, {
				type: PROBLEM_TYPES.validationError,
				title: "t",
				status: 400,
			}),
		).toEqual(["errors"]);
	});
});

describe("domain problems", () => {
	test("place name taken", () => {
		const problem: object = {
			type: PROBLEM_TYPES.placeNameTaken,
			title: PROBLEM_TITLES.placeNameTaken,
			status: 409,
		};
		expect(placeNameTakenProblemSchema.parse(problem)).toEqual(
			problem as never,
		);
		expect(
			issuePaths(placeNameTakenProblemSchema, { ...problem, status: 400 }),
		).toEqual(["status"]);
	});

	test.each([
		[
			"job not completed",
			jobNotCompletedProblemSchema,
			PROBLEM_TYPES.jobNotCompleted,
			PROBLEM_TITLES.jobNotCompleted,
		],
		[
			"job finished",
			jobFinishedProblemSchema,
			PROBLEM_TYPES.jobFinished,
			PROBLEM_TITLES.jobFinished,
		],
	])(
		"%s carries the job status",
		(_: string, schema: z.ZodType, type: string, title: string) => {
			const problem: object = {
				type,
				title,
				status: 409,
				jobStatus: "running",
			};
			expect(schema.parse(problem)).toEqual(problem as never);
			expect(issuePaths(schema, { type, title, status: 409 })).toEqual([
				"jobStatus",
			]);
			expect(issuePaths(schema, { ...problem, jobStatus: "paused" })).toEqual([
				"jobStatus",
			]);
			expect(issuePaths(schema, { ...problem, type: "about:blank" })).toEqual([
				"type",
			]);
		},
	);

	test("the type URIs sit under the API base", () => {
		for (const type of Object.values(PROBLEM_TYPES)) {
			expect(type.startsWith("/api/v1/problems/")).toBe(true);
		}
	});
});
