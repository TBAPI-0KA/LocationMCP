import type { DestinationStream, Logger } from "pino";
import pino from "pino";
import type { LogConfig } from "./config.ts";

export function createLogger(
	config: LogConfig,
	destination?: DestinationStream,
): Logger {
	return pino({ level: config.level }, destination);
}
