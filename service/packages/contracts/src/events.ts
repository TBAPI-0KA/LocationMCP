import { z } from "@hono/zod-openapi";
import { type Job, jobSchema } from "./jobs.ts";
import { type Place, placeSchema } from "./places.ts";

export const EVENT_TYPES: readonly [
	"place.created",
	"place.updated",
	"place.deleted",
	"job.progress",
	"job.completed",
	"job.failed",
	"job.cancelled",
	"reset",
] = [
	"place.created",
	"place.updated",
	"place.deleted",
	"job.progress",
	"job.completed",
	"job.failed",
	"job.cancelled",
	"reset",
];
export type EventType = (typeof EVENT_TYPES)[number];

/** `reset` tells a client to resynchronize over REST. */
export type ResetPayload = Record<string, never>;

export interface EventPayloads {
	"place.created": Place;
	"place.updated": Place;
	"place.deleted": Place;
	"job.progress": Job;
	"job.completed": Job;
	"job.failed": Job;
	"job.cancelled": Job;
	reset: ResetPayload;
}

export const resetPayloadSchema: z.ZodType<ResetPayload> = z
	.strictObject({})
	.openapi("ResetPayload");

export const eventPayloadSchemas: {
	readonly [K in EventType]: z.ZodType<EventPayloads[K]>;
} = {
	"place.created": placeSchema,
	"place.updated": placeSchema,
	"place.deleted": placeSchema,
	"job.progress": jobSchema,
	"job.completed": jobSchema,
	"job.failed": jobSchema,
	"job.cancelled": jobSchema,
	reset: resetPayloadSchema,
};
