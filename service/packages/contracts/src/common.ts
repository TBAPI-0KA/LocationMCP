import { z } from "@hono/zod-openapi";

export const DEFAULT_PAGE_LIMIT: number = 50;
export const MAX_PAGE_LIMIT: number = 100;

/** A UUID, as UUIDv7 for places and jobs. */
export const idSchema: z.ZodType<string> = z
	.uuid()
	.openapi({ example: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90" });

/** An ISO 8601 UTC timestamp with milliseconds. */
export const timestampSchema: z.ZodType<string> = z.iso
	.datetime({ precision: 3 })
	.openapi({ example: "2026-03-14T09:26:53.589Z" });

/** A page size: query parameters arrive as strings. */
export const pageLimitSchema: z.ZodType<number> = z.coerce
	.number()
	.int()
	.min(1)
	.max(MAX_PAGE_LIMIT)
	.default(DEFAULT_PAGE_LIMIT)
	.openapi({ example: DEFAULT_PAGE_LIMIT });

/** An opaque continuation token. */
export const cursorSchema: z.ZodType<string> = z
	.string()
	.min(1)
	.max(200)
	.openapi({ example: "MDE5N2YzYTItNmMxZS03YjUyLTlkNGEtM2Y4ZTJiMWM3YTkw" });
