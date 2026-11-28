import { describe, expect, test } from "bun:test";
import { join } from "node:path";
import type { Linter } from "eslint";
import { ESLint } from "eslint";
import { SERVICE_ROOT } from "../support.ts";

// Type-aware linting starts a TypeScript program, which takes a while on a cold start.
const LINT_TIMEOUT_MS: number = 60000;

// The project service only types files that exist and the tsconfig includes, so the snippet
// is linted in place of an existing source file: lintText never reads that file.
const SNIPPET_PATH: string = join(
	SERVICE_ROOT,
	"apps",
	"location-service",
	"src",
	"version.ts",
);

const eslint: ESLint = new ESLint({ cwd: SERVICE_ROOT });

async function lint(code: string): Promise<Linter.LintMessage[]> {
	const [result]: ESLint.LintResult[] = await eslint.lintText(code, {
		filePath: SNIPPET_PATH,
	});
	const messages: Linter.LintMessage[] = result?.messages ?? [];
	expect(
		messages.filter(
			(message: Linter.LintMessage): boolean => message.fatal === true,
		),
	).toEqual([]);
	return messages;
}

describe("workspace lint configuration", () => {
	test(
		"requires annotations on variables and parameters",
		async () => {
			const messages: Linter.LintMessage[] = await lint(
				[
					"export function double(value: number): number {",
					"\tconst factor = 2;",
					"\treturn value * factor;",
					"}",
					"export function identity(input): unknown {",
					"\treturn input;",
					"}",
					"",
				].join("\n"),
			);
			const typedefs: Linter.LintMessage[] = messages.filter(
				(message: Linter.LintMessage): boolean =>
					message.ruleId === "@typescript-eslint/typedef",
			);
			expect(
				typedefs.map((message: Linter.LintMessage): number => message.line),
			).toEqual([2, 5]);
			for (const message of typedefs) {
				expect(message.severity).toBe(2);
			}
		},
		LINT_TIMEOUT_MS,
	);

	test(
		"forbids reading the environment",
		async () => {
			const messages: Linter.LintMessage[] = await lint(
				[
					"export const a: unknown = process.env;",
					"export const b: unknown = Bun.env;",
					"export const c: unknown = import.meta.env;",
					"",
				].join("\n"),
			);
			expect(
				messages
					.filter(
						(message: Linter.LintMessage): boolean =>
							message.ruleId === "no-restricted-properties" ||
							message.ruleId === "no-restricted-syntax",
					)
					.map((message: Linter.LintMessage): number => message.line),
			).toEqual([1, 2, 3]);
		},
		LINT_TIMEOUT_MS,
	);
});
