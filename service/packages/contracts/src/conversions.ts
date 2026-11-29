import { z } from "@hono/zod-openapi";
import {
	type EcefPoint,
	type EnuPoint,
	ecefPointSchema,
	enuPointSchema,
	type Frame,
	frameSchema,
	type LlhPoint,
	llhPointSchema,
} from "./coordinates.ts";

export type ConvertedPoint = LlhPoint | EcefPoint | EnuPoint;

interface OriginRuled {
	from: Frame;
	to: Frame;
	origin?: LlhPoint | undefined;
}

export interface LlhConversionRequest extends OriginRuled {
	from: "llh";
	point: LlhPoint;
}

export interface EcefConversionRequest extends OriginRuled {
	from: "ecef";
	point: EcefPoint;
}

export interface EnuConversionRequest extends OriginRuled {
	from: "enu";
	point: EnuPoint;
}

export type ConversionRequest =
	| LlhConversionRequest
	| EcefConversionRequest
	| EnuConversionRequest;

export interface LlhBatchConversionRequest extends OriginRuled {
	from: "llh";
	points: LlhPoint[];
}

export interface EcefBatchConversionRequest extends OriginRuled {
	from: "ecef";
	points: EcefPoint[];
}

export interface EnuBatchConversionRequest extends OriginRuled {
	from: "enu";
	points: EnuPoint[];
}

export type BatchConversionRequest =
	| LlhBatchConversionRequest
	| EcefBatchConversionRequest
	| EnuBatchConversionRequest;

export interface ConversionResult {
	point: ConvertedPoint;
}

const originSchema: z.ZodType<LlhPoint | undefined> = llhPointSchema
	.optional()
	.openapi({
		description:
			"Origin of the local tangent plane; required when `from` or `to` is `enu`, ignored otherwise.",
	});

function hasRequiredOrigin(request: OriginRuled): boolean {
	return (
		request.origin !== undefined ||
		(request.from !== "enu" && request.to !== "enu")
	);
}

const ORIGIN_ISSUE: { path: string[]; error: string } = {
	path: ["origin"],
	error: "origin is required when converting from or to enu",
};

/** The shape of `point` follows `from`; `origin` is required for ENU. */
export const conversionRequestSchema: z.ZodType<ConversionRequest> = z
	.discriminatedUnion("from", [
		z
			.strictObject({
				from: z.literal("llh"),
				to: frameSchema,
				point: llhPointSchema,
				origin: originSchema,
			})
			.refine(hasRequiredOrigin, ORIGIN_ISSUE)
			.openapi("LlhConversionRequest"),
		z
			.strictObject({
				from: z.literal("ecef"),
				to: frameSchema,
				point: ecefPointSchema,
				origin: originSchema,
			})
			.refine(hasRequiredOrigin, ORIGIN_ISSUE)
			.openapi("EcefConversionRequest"),
		z
			.strictObject({
				from: z.literal("enu"),
				to: frameSchema,
				point: enuPointSchema,
				origin: originSchema,
			})
			.refine(hasRequiredOrigin, ORIGIN_ISSUE)
			.openapi("EnuConversionRequest"),
	])
	.openapi("ConversionRequest");

/** The batch schema takes the configured maximum, so the document states the real limit. */
export function createBatchConversionRequestSchema(
	maxPoints: number,
): z.ZodType<BatchConversionRequest> {
	return z
		.discriminatedUnion("from", [
			z
				.strictObject({
					from: z.literal("llh"),
					to: frameSchema,
					points: z.array(llhPointSchema).min(1).max(maxPoints),
					origin: originSchema,
				})
				.refine(hasRequiredOrigin, ORIGIN_ISSUE)
				.openapi("LlhBatchConversionRequest"),
			z
				.strictObject({
					from: z.literal("ecef"),
					to: frameSchema,
					points: z.array(ecefPointSchema).min(1).max(maxPoints),
					origin: originSchema,
				})
				.refine(hasRequiredOrigin, ORIGIN_ISSUE)
				.openapi("EcefBatchConversionRequest"),
			z
				.strictObject({
					from: z.literal("enu"),
					to: frameSchema,
					points: z.array(enuPointSchema).min(1).max(maxPoints),
					origin: originSchema,
				})
				.refine(hasRequiredOrigin, ORIGIN_ISSUE)
				.openapi("EnuBatchConversionRequest"),
		])
		.openapi("BatchConversionRequest");
}

export const convertedPointSchema: z.ZodType<ConvertedPoint> = z
	.union([llhPointSchema, ecefPointSchema, enuPointSchema])
	.openapi("ConvertedPoint");

export const conversionResultSchema: z.ZodType<ConversionResult> = z
	.object({ point: convertedPointSchema })
	.openapi("ConversionResult");
