import type { AwilixContainer } from "awilix";
import type { App } from "./app.ts";
import { createApp } from "./app.ts";
import type { Cradle } from "./container.ts";

export interface IRunningService {
	readonly port: number;
	/**
	 * Ends the event streams, stops accepting connections, lets in-flight requests finish within
	 * the grace period, stops the running jobs, then releases resources. Every step runs even when
	 * one before it fails; the failures then reject it, as an AggregateError.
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
		const steps: (() => void | Promise<void>)[] = [
			// An open stream is a request that never finishes on its own: it would hold the drain.
			(): void => {
				this.container.cradle.eventBus.close();
			},
			(): Promise<void> => this.drain(),
			(): Promise<void> => this.server.stop(true),
			// Aborting ends the delays at once; the jobs settle before the data source closes.
			(): Promise<void> => this.container.cradle.jobRunner.stop(),
			(): Promise<void> => this.container.dispose(),
		];
		// A failed step does not skip the later ones: the data source closes in any case.
		const failures: unknown[] = [];
		for (const step of steps) {
			try {
				await step();
			} catch (error: unknown) {
				failures.push(error);
			}
		}
		if (failures.length > 0) {
			throw new AggregateError(failures, "Shutdown failed.");
		}
	}

	/** Lets in-flight requests finish, for the grace period at most. */
	private async drain(): Promise<void> {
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
	}
}

export function startService(
	container: AwilixContainer<Cradle>,
	app: App = createApp(container.cradle),
): IRunningService {
	return new RunningService(container, app);
}
