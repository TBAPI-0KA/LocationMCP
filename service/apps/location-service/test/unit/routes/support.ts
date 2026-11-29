import { expect } from "bun:test";
import type {
	ProblemDetails,
	ValidationErrorItem,
	ValidationProblem,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { PROBLEM_CONTENT_TYPE } from "../../../src/problem.ts";

/** Posts a body as JSON; a string is sent as it is, so tests can send text that is not JSON. */
export async function postJson(
	app: App,
	path: string,
	body: unknown,
): Promise<Response> {
	return await app.request(path, {
		method: "POST",
		headers: { "Content-Type": "application/json" },
		body: typeof body === "string" ? body : JSON.stringify(body),
	});
}

/** Checks the response is a 400 validation problem and returns it. */
export async function expectValidationProblem(
	response: Response,
): Promise<ValidationProblem> {
	expect(response.status).toBe(400);
	expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
	const problem: ValidationProblem =
		(await response.json()) as ValidationProblem;
	expect(problem.type).toBe("/api/v1/problems/validation-error");
	return problem;
}

/** Checks the response is a validation problem and returns its pointers. */
export async function pointersOf(response: Response): Promise<string[]> {
	return (await expectValidationProblem(response)).errors.map(
		(error: ValidationErrorItem): string => error.pointer ?? "",
	);
}

export async function problemOf(response: Response): Promise<ProblemDetails> {
	expect(response.headers.get("content-type")).toBe(PROBLEM_CONTENT_TYPE);
	return (await response.json()) as ProblemDetails;
}
