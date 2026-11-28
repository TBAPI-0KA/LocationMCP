/** RFC 9457 problem details. Plain HTTP errors use the `about:blank` type. */
export interface ProblemDetails {
	type: string;
	title: string;
	status: number;
	detail?: string | undefined;
}

export const PROBLEM_CONTENT_TYPE: string = "application/problem+json";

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
