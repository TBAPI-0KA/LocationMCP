import type { RouteConfig } from "@hono/zod-openapi";
import { z } from "@hono/zod-openapi";
import {
	PROBLEM_CONTENT_TYPE,
	problemDetailsSchema,
	validationProblemSchema,
} from "@location-mcp/contracts";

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

export const INVALID_PARAMETERS_RESPONSE: ResponseConfig =
	problemResponseConfig(
		"A path or query parameter does not match the schema.",
		validationProblemSchema,
	);

export const UNEXPECTED_ERROR_RESPONSE: ResponseConfig = problemResponseConfig(
	"An unexpected error occurred.",
	problemDetailsSchema,
);

/** The error responses of every endpoint that takes a JSON body. */
export const JSON_BODY_ERROR_RESPONSES: Record<
	400 | 413 | 415 | 500,
	ResponseConfig
> = {
	400: problemResponseConfig(
		"The request does not match the schema, with validation problem details; or its body is not JSON, with plain problem details.",
		z.union([validationProblemSchema, problemDetailsSchema]),
	),
	413: problemResponseConfig(
		"The request body exceeds the configured limit.",
		problemDetailsSchema,
	),
	415: problemResponseConfig(
		"The Content-Type of the request body is missing or not JSON.",
		problemDetailsSchema,
	),
	500: UNEXPECTED_ERROR_RESPONSE,
};
