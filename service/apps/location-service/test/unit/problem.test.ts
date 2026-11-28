import { describe, expect, test } from "bun:test";
import {
	PROBLEM_CONTENT_TYPE,
	problemResponse,
	toProblem,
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
