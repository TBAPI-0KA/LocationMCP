import { describe, expect, test } from "bun:test";
import { z } from "zod";
import "../../src/zod-config.ts";

describe("zod-config", (): void => {
	test("makes zod's parsers jitless, so building a schema never tries eval", (): void => {
		expect(z.config().jitless).toBe(true);
	});
});
