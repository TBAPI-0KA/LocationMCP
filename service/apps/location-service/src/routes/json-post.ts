import { createRoute } from "@hono/zod-openapi";
import type { z } from "zod";
import type { ApiRoute, JsonBody } from "./openapi.ts";
import {
	INVALID_BODY_RESPONSE,
	jsonBody,
	jsonResponseConfig,
	TOO_LARGE_RESPONSE,
	UNEXPECTED_ERROR_RESPONSE,
} from "./openapi.ts";

/** A POST route with a required JSON body; the type is what makes `c.req.valid("json")` typed. */
export type JsonPostRoute<Body> = ApiRoute<"post", { body: JsonBody<Body> }>;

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
		request: { body: jsonBody(options.requestSchema) },
		responses: {
			200: jsonResponseConfig(options.resultDescription, options.resultSchema),
			400: INVALID_BODY_RESPONSE,
			413: TOO_LARGE_RESPONSE,
			500: UNEXPECTED_ERROR_RESPONSE,
		},
	});
}
