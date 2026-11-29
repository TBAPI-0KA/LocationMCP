import type { RouteConfig } from "@hono/zod-openapi";
import { createRoute } from "@hono/zod-openapi";
import {
	PROBLEM_CONTENT_TYPE,
	problemDetailsSchema,
	validationProblemSchema,
} from "@location-mcp/contracts";
import type { z } from "zod";

/** A POST route with a required JSON body; the type is what makes `c.req.valid("json")` typed. */
/*
 * Not an intersection with RouteConfig: its index-signature content type would hide the media
 * type from the handler typing.
 */
export type JsonPostRoute<Body> = Omit<RouteConfig, "method" | "request"> & {
	method: "post";
	request: {
		body: {
			required: true;
			content: { "application/json": { schema: z.ZodType<Body> } };
		};
	};
};

export interface JsonPostRouteOptions<Body> {
	path: string;
	tag: string;
	summary: string;
	requestSchema: z.ZodType<Body>;
	resultSchema: z.ZodType;
	resultDescription: string;
}

/** The route with the error responses every endpoint that takes a body can give. */
export function jsonPostRoute<Body>(
	options: JsonPostRouteOptions<Body>,
): JsonPostRoute<Body> {
	return createRoute({
		method: "post",
		path: options.path,
		tags: [options.tag],
		summary: options.summary,
		request: {
			body: {
				required: true,
				content: { "application/json": { schema: options.requestSchema } },
			},
		},
		responses: {
			200: {
				description: options.resultDescription,
				content: { "application/json": { schema: options.resultSchema } },
			},
			400: {
				description: "The request does not match the schema, or is not JSON.",
				content: {
					[PROBLEM_CONTENT_TYPE]: { schema: validationProblemSchema },
				},
			},
			413: {
				description: "The request body exceeds the configured limit.",
				content: { [PROBLEM_CONTENT_TYPE]: { schema: problemDetailsSchema } },
			},
			500: {
				description: "An unexpected error occurred.",
				content: { [PROBLEM_CONTENT_TYPE]: { schema: problemDetailsSchema } },
			},
		},
	});
}
