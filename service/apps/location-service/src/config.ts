import { parseArgs } from "node:util";
import { z } from "zod";

/** Mirrors the TOML file: keys are snake_case, durations are milliseconds with an `_ms` suffix. */
export interface HttpConfig {
	host: string;
	port: number;
	shutdown_grace_ms: number;
	max_body_bytes: number;
	idle_timeout_ms: number;
}

export interface DatabaseConfig {
	host: string;
	port: number;
	name: string;
	user: string;
	password: string;
	connect_timeout_ms: number;
	readiness_timeout_ms: number;
}

export interface LogConfig {
	level: "fatal" | "error" | "warn" | "info" | "debug" | "trace" | "silent";
}

export interface JobsConfig {
	max_points: number;
	concurrency: number;
	point_delay_ms: number;
	progress_interval_ms: number;
}

export interface ServiceConfig {
	http: HttpConfig;
	database: DatabaseConfig;
	log: LogConfig;
	jobs: JobsConfig;
}

export class ConfigError extends Error {}

export const USAGE: string = "Usage: location-service --config <path-to-toml>";

const port: z.ZodType<number> = z.number().int().min(0).max(65535);
const durationMs: z.ZodType<number> = z.number().int().positive();
/**
 * Bun takes whole seconds, at least 1. The event stream's heartbeat comes every half of it and has
 * to come within the 45-second stall timeout of the MCP server's event feed.
 */
const idleTimeoutMs: z.ZodType<number> = z
	.number()
	.int()
	.min(1000)
	.lt(90000, {
		error:
			"must be below 90000: the event stream's heartbeat, every half of it, has to come within the MCP server's 45-second stall timeout",
	})
	.refine((value: number): boolean => value % 1000 === 0, {
		error: "must be a whole number of seconds, in milliseconds",
	});

const configSchema: z.ZodType<ServiceConfig> = z.strictObject({
	http: z.strictObject({
		host: z.string().min(1),
		port,
		shutdown_grace_ms: durationMs,
		max_body_bytes: z.number().int().positive(),
		idle_timeout_ms: idleTimeoutMs,
	}),
	database: z.strictObject({
		host: z.string().min(1),
		port,
		name: z.string().min(1),
		user: z.string().min(1),
		password: z.string(),
		connect_timeout_ms: durationMs,
		readiness_timeout_ms: durationMs,
	}),
	log: z.strictObject({
		level: z.enum([
			"fatal",
			"error",
			"warn",
			"info",
			"debug",
			"trace",
			"silent",
		]),
	}),
	jobs: z.strictObject({
		max_points: z.number().int().positive(),
		concurrency: z.number().int().positive(),
		point_delay_ms: z.number().int().min(0),
		progress_interval_ms: durationMs,
	}),
});

export function parseConfigPath(argv: readonly string[]): string {
	let configPath: string | undefined;
	try {
		configPath = parseArgs({
			args: [...argv],
			options: { config: { type: "string" } },
			strict: true,
		}).values.config;
	} catch (error: unknown) {
		throw new ConfigError(`${(error as Error).message}\n${USAGE}`);
	}
	if (configPath === undefined || configPath === "") {
		throw new ConfigError(`Missing --config argument.\n${USAGE}`);
	}
	return configPath;
}

/** Validates a parsed TOML document, reporting every invalid or unknown key at once. */
export function validateConfig(document: unknown): ServiceConfig {
	const result: z.ZodSafeParseResult<ServiceConfig> =
		configSchema.safeParse(document);
	if (result.success) {
		return result.data;
	}
	const problems: string[] = result.error.issues.flatMap(
		(issue: z.core.$ZodIssue): string[] => {
			if (issue.code === "unrecognized_keys") {
				return issue.keys.map(
					(key: string): string =>
						`${[...issue.path, key].join(".")}: unknown key`,
				);
			}
			return [`${issue.path.join(".") || "(root)"}: ${issue.message}`];
		},
	);
	throw new ConfigError(
		`Invalid configuration:\n${problems.map((problem: string): string => `  ${problem}`).join("\n")}`,
	);
}

export async function loadConfig(path: string): Promise<ServiceConfig> {
	let text: string;
	try {
		text = await Bun.file(path).text();
	} catch {
		throw new ConfigError(`Cannot read configuration file ${path}.`);
	}
	let document: unknown;
	try {
		document = Bun.TOML.parse(text);
	} catch (error: unknown) {
		throw new ConfigError(
			`Configuration file ${path} is not valid TOML: ${(error as Error).message}`,
		);
	}
	return validateConfig(document);
}
