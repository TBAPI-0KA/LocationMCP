import type { z } from "@hono/zod-openapi";

/** The dotted issue paths of a failed parse, or an empty list when it passes. */
export function issuePaths(schema: z.ZodType, value: unknown): string[] {
	const result: z.ZodSafeParseResult<unknown> = schema.safeParse(value);
	return result.success
		? []
		: result.error.issues.map((issue: z.core.$ZodIssue): string =>
				issue.path.join("."),
			);
}
