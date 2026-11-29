import type { ProblemDetails } from "@location-mcp/contracts";
import { PROBLEM_CONTENT_TYPE } from "@location-mcp/contracts";

export type { ProblemDetails };
export { PROBLEM_CONTENT_TYPE };

const TITLES: Readonly<Record<number, string>> = {
	400: "Bad Request",
	404: "Not Found",
	500: "Internal Server Error",
	503: "Service Unavailable",
};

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

export function problemResponse(problem: ProblemDetails): Response {
	return new Response(JSON.stringify(problem), {
		status: problem.status,
		headers: { "Content-Type": PROBLEM_CONTENT_TYPE },
	});
}
