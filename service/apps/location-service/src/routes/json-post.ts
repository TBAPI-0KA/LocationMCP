import { createRoute } from "@hono/zod-openapi";
import type { z } from "zod";
import type { ApiRoute, JsonBody } from "./openapi.ts";
import {
	JSON_BODY_ERROR_RESPONSES,
	jsonBody,
	jsonResponseConfig,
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
			...JSON_BODY_ERROR_RESPONSES,
		},
	});
}
