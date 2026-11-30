import type {
	ProblemDetails,
	ValidationErrorItem,
	ValidationProblem,
} from "@location-mcp/contracts";
import {
	PROBLEM_CONTENT_TYPE,
	PROBLEM_TITLES,
	PROBLEM_TYPES,
} from "@location-mcp/contracts";
import type { z } from "zod";

export type { ProblemDetails };
export { PROBLEM_CONTENT_TYPE };

const TITLES: Readonly<Record<number, string>> = {
	400: "Bad Request",
	404: "Not Found",
	413: "Content Too Large",
	415: "Unsupported Media Type",
	500: "Internal Server Error",
	503: "Service Unavailable",
};

/** An outcome a service reports to the client: the app answers with its problem details. */
export class ProblemError extends Error {
	public readonly problem: ProblemDetails;

	public constructor(problem: ProblemDetails) {
		super(problem.detail ?? problem.title);
		this.problem = problem;
	}
}

export function toProblem(status: number, detail?: string): ProblemDetails {
	const problem: ProblemDetails = {
		type: "about:blank",
		title: TITLES[status] ?? "Error",
		status,
	};
	return detail === undefined || detail === ""
		? problem
		: { ...problem, detail };
}

/** A JSON Pointer in URI fragment form, with `~` and `/` in member names escaped. */
function toPointer(path: readonly PropertyKey[]): string {
	return `#${path
		.map(
			(segment: PropertyKey): string =>
				`/${String(segment).replaceAll("~", "~0").replaceAll("/", "~1")}`,
		)
		.join("")}`;
}

/**
 * Turns the issues of a failed parse into validation problem details, one entry per invalid
 * field. A body failure points into the body; any other target names its parameter, the first
 * segment of the issue's path. An unknown-key issue yields one entry per key.
 */
export function toValidationProblem(
	error: z.ZodError,
	target: string,
): ValidationProblem {
	const errors: ValidationErrorItem[] = error.issues.flatMap(
		(issue: z.core.$ZodIssue): ValidationErrorItem[] => {
			const paths: PropertyKey[][] =
				issue.code === "unrecognized_keys"
					? issue.keys.map((key: string): PropertyKey[] => [...issue.path, key])
					: [issue.path];
			return paths.map((path: PropertyKey[]): ValidationErrorItem => {
				const detail: string =
					issue.code === "unrecognized_keys"
						? "Unknown member."
						: issue.message;
				return target === "json"
					? { detail, pointer: toPointer(path) }
					: { detail, parameter: String(path[0] ?? target) };
			});
		},
	);
	return validationProblem(errors);
}

/** Validation problem details listing the invalid fields. */
export function validationProblem(
	errors: ValidationErrorItem[],
): ValidationProblem {
	return {
		type: PROBLEM_TYPES.validationError,
		title: PROBLEM_TITLES.validationError,
		status: 400,
		detail: "The request does not match the expected schema.",
		errors,
	};
}

export function problemResponse(problem: ProblemDetails): Response {
	return new Response(JSON.stringify(problem), {
		status: problem.status,
		headers: { "Content-Type": PROBLEM_CONTENT_TYPE },
	});
}
