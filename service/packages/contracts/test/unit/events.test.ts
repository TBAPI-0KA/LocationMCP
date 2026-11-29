import { describe, expect, test } from "bun:test";
import {
	EVENT_TYPES,
	eventPayloadSchemas,
	jobSchema,
	placeSchema,
	resetPayloadSchema,
} from "../../src/index.ts";
import { issuePaths } from "./support.ts";

const PLACE: object = {
	id: Bun.randomUUIDv7(),
	name: "Louvre",
	latitude: 48.86,
	longitude: 2.34,
	height: 0,
	tags: [],
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

const JOB: object = {
	id: Bun.randomUUIDv7(),
	status: "running",
	from: "llh",
	to: "ecef",
	total: 10,
	processed: 3,
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:54.000Z",
	startedAt: "2026-03-14T09:26:53.600Z",
};

describe("eventPayloadSchemas", () => {
	test("maps every event type to a schema", () => {
		expect(Object.keys(eventPayloadSchemas).sort()).toEqual(
			[...EVENT_TYPES].sort(),
		);
	});

	test("place events carry the place and job events the job", () => {
		for (const type of EVENT_TYPES) {
			const schema: unknown = eventPayloadSchemas[type];
			if (type.startsWith("place.")) {
				expect(schema).toBe(placeSchema);
			} else if (type.startsWith("job.")) {
				expect(schema).toBe(jobSchema);
			}
		}
		expect(eventPayloadSchemas["place.deleted"].parse(PLACE)).toEqual(
			PLACE as never,
		);
		expect(eventPayloadSchemas["job.progress"].parse(JOB)).toEqual(
			JOB as never,
		);
	});

	test("reset carries an empty object", () => {
		expect(resetPayloadSchema.parse({})).toEqual({});
		expect(issuePaths(resetPayloadSchema, { id: 1 })).toEqual([""]);
	});
});
