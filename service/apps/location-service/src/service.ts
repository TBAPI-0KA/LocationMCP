import type { AwilixContainer } from "awilix";
import type { App } from "./app.ts";
import { createApp } from "./app.ts";
import type { Cradle } from "./container.ts";

export interface IRunningService {
	readonly port: number;
	/**
	 * Stops accepting connections, lets in-flight requests finish within the grace period, stops
	 * the running jobs, then releases resources.
	 */
	shutdown(): Promise<void>;
}

class RunningService implements IRunningService {
	private readonly server: Bun.Server<undefined>;
	private readonly container: AwilixContainer<Cradle>;
	private readonly graceMs: number;
	private stopping: Promise<void> | undefined;

	public constructor(container: AwilixContainer<Cradle>, app: App) {
		const { http }: Cradle["config"] = container.cradle.config;
		this.container = container;
		this.graceMs = http.shutdown_grace_ms;
		this.server = Bun.serve({
			hostname: http.host,
			port: http.port,
			fetch: app.fetch,
			// Hono's body limit answers with problem details; Bun's own would answer an empty 413.
			maxRequestBodySize: Number.MAX_SAFE_INTEGER,
			idleTimeout: http.idle_timeout_ms / 1000,
		});
	}

	public get port(): number {
		return this.server.port ?? 0;
	}

	public shutdown(): Promise<void> {
		this.stopping ??= this.stop();
		return this.stopping;
	}

	private async stop(): Promise<void> {
		let timer: Timer | undefined;
		const grace: Promise<void> = new Promise<void>(
			(resolve: () => void): void => {
				timer = setTimeout(resolve, this.graceMs);
			},
		);
		const drained: Promise<void> = this.server.stop().then((): void => {
			clearTimeout(timer);
		});
		await Promise.race([drained, grace]);
		await this.server.stop(true);
		// Aborting ends the delays at once; the jobs settle before the data source closes.
		await this.container.cradle.jobRunner.stop();
		await this.container.dispose();
	}
}

export function startService(
	container: AwilixContainer<Cradle>,
	app: App = createApp(container.cradle),
): IRunningService {
	return new RunningService(container, app);
}
