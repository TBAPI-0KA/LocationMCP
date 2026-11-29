import { describe, expect, test } from "bun:test";
import type {
	ValidationErrorItem,
	ValidationProblem,
} from "@location-mcp/contracts";
import { z } from "zod";
import {
	PROBLEM_CONTENT_TYPE,
	problemResponse,
	toProblem,
	toValidationProblem,
} from "../../src/problem.ts";

describe("problem details", () => {
	test("plain HTTP errors use about:blank", () => {
		expect(toProblem(404)).toEqual({
			type: "about:blank",
			title: "Not Found",
			status: 404,
		});
	});

	test("carries a detail when given", () => {
		expect(toProblem(503, "Try later").detail).toBe("Try later");
	});

	test("serialises with the problem media type", async () => {
		const response: Response = problemResponse(toProblem(500));
		expect(response.status).toBe(500);
		expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
		expect(await response.json()).toEqual({
			type: "about:blank",
			title: "Internal Server Error",
			status: 500,
		});
	});
});

describe("validation problem", () => {
	const schema: z.ZodType = z.strictObject({
		latitude: z.number().max(90),
		longitude: z.number(),
		points: z.array(z.strictObject({ x: z.number() })).optional(),
	});

	function problemFor(input: unknown, target: string): ValidationProblem {
		const result: z.ZodSafeParseResult<unknown> = schema.safeParse(input);
		if (result.success) {
			throw new Error("Expected the parse to fail.");
		}
		return toValidationProblem(result.error, target);
	}

	function pointers(problem: ValidationProblem): (string | undefined)[] {
		return problem.errors
			.map((error: ValidationErrorItem): string | undefined => error.pointer)
			.sort();
	}

	test("has the type, title and status of the validation error", () => {
		expect(problemFor({}, "json")).toMatchObject({
			type: "/api/v1/problems/validation-error",
			title: "Validation Error",
			status: 400,
		});
	});

	test("lists a JSON Pointer for every invalid member of a body", () => {
		expect(
			pointers(
				problemFor({ latitude: 95, points: [{ x: 1 }, { x: "no" }] }, "json"),
			),
		).toEqual(["#/latitude", "#/longitude", "#/points/1/x"]);
	});

	test("gives an unknown member one entry per key, escaped in the pointer", () => {
		expect(
			pointers(
				problemFor({ latitude: 1, longitude: 2, "x/y": 1, "m~n": 2 }, "json"),
			),
		).toEqual(["#/m~0n", "#/x~1y"]);
	});

	test("points at the root when the body itself is invalid", () => {
		expect(problemFor("text", "json").errors).toEqual([
			{ detail: expect.any(String) as string, pointer: "#" },
		]);
	});

	test("names the first path segment as the parameter of a query", () => {
		expect(problemFor({ latitude: 95 }, "query").errors).toEqual([
			{ detail: expect.any(String) as string, parameter: "latitude" },
			{ detail: expect.any(String) as string, parameter: "longitude" },
		]);
	});

	test("titles a body that is too large", () => {
		expect(toProblem(413).title).toBe("Content Too Large");
	});
});
