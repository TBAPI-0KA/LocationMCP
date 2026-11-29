import type { RouteConfig } from "@hono/zod-openapi";
import {
	PROBLEM_CONTENT_TYPE,
	problemDetailsSchema,
	validationProblemSchema,
} from "@location-mcp/contracts";
import type { z } from "zod";

/**
 * A route with typed request parts, which is what makes `c.req.valid()` typed for each target.
 * Not an intersection with RouteConfig's own request: its index-signature content type would hide
 * the media type from the handler typing.
 */
export type ApiRoute<Method extends RouteConfig["method"], Request> = Omit<
	RouteConfig,
	"method" | "request"
> & {
	method: Method;
	request: Request;
};

/** A required JSON request body. */
export interface JsonBody<Body> {
	required: true;
	content: { "application/json": { schema: z.ZodType<Body> } };
}

export function jsonBody<Body>(schema: z.ZodType<Body>): JsonBody<Body> {
	return { required: true, content: { "application/json": { schema } } };
}

export type ResponseConfig = RouteConfig["responses"][string];

export function jsonResponseConfig(
	description: string,
	schema: z.ZodType,
): ResponseConfig {
	return { description, content: { "application/json": { schema } } };
}

export function problemResponseConfig(
	description: string,
	schema: z.ZodType,
): ResponseConfig {
	return { description, content: { [PROBLEM_CONTENT_TYPE]: { schema } } };
}

export const INVALID_BODY_RESPONSE: ResponseConfig = problemResponseConfig(
	"The request does not match the schema, or is not JSON.",
	validationProblemSchema,
);

export const INVALID_PARAMETERS_RESPONSE: ResponseConfig =
	problemResponseConfig(
		"A path or query parameter does not match the schema.",
		validationProblemSchema,
	);

export const TOO_LARGE_RESPONSE: ResponseConfig = problemResponseConfig(
	"The request body exceeds the configured limit.",
	problemDetailsSchema,
);

export const UNEXPECTED_ERROR_RESPONSE: ResponseConfig = problemResponseConfig(
	"An unexpected error occurred.",
	problemDetailsSchema,
);
