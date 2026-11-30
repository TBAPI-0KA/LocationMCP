import type { RouteConfig, RouteHandler } from "@hono/zod-openapi";
import { createRoute, z } from "@hono/zod-openapi";
import type { SSEStreamingApi } from "hono/streaming";
import { streamSSE } from "hono/streaming";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { ISubscription, ServiceEvent } from "../services/event-bus.ts";
import { EVENT_BUFFER_SIZE } from "../services/event-bus.ts";
import type { ApiRoute } from "./openapi.ts";
import { UNEXPECTED_ERROR_RESPONSE } from "./openapi.ts";

/** What the stream needs of the Bun server, which Bun passes to `fetch` and Hono exposes as `c.env`. */
export interface RequestTimeouts {
	timeout(request: Request, seconds: number): void;
}

const headersSchema: z.ZodObject<{
	"Last-Event-ID": z.ZodOptional<z.ZodString>;
}> = z.object({
	"Last-Event-ID": z.string().optional().openapi({
		description: "The id of the last event received, to resume after it.",
	}),
});

type EventsRoute = ApiRoute<"get", { headers: typeof headersSchema }>;

type Context<R extends RouteConfig> = Parameters<RouteHandler<R>>[0];

export const EVENTS_PATH: string = "/api/v1/events";
const HEARTBEAT: string = ": heartbeat\n\n";
/** The heartbeat intervals that make up the idle timeout. */
const INTERVALS_PER_IDLE_TIMEOUT: number = 2;

const eventsRoute: EventsRoute = createRoute({
	method: "get",
	path: EVENTS_PATH,
	tags: ["Events"],
	summary: "Follow the changes to places and jobs",
	description: [
		"Server-sent events, one per change, with a JSON payload as `data`:",
		"`place.created`, `place.updated` and `place.deleted` carry a `Place`, a deletion the place as it was;",
		"`job.progress`, `job.completed`, `job.failed` and `job.cancelled` carry a `Job`.",
		"Event ids are integers that increase with every event, across restarts of the service too.",
		`A client that reconnects with \`Last-Event-ID\` gets what it missed from the latest ${String(EVENT_BUFFER_SIZE)} events;`,
		"when they cannot continue from that id, the stream starts with `reset`, an empty object,",
		"and the client resynchronizes over REST. A `: heartbeat` comment comes at once and then at half the idle timeout.",
	].join(" "),
	request: { headers: headersSchema },
	responses: {
		200: {
			description: `The events, until the client leaves, the service stops, or the client falls more than ${String(EVENT_BUFFER_SIZE)} live events behind or takes no heartbeat for the idle timeout.`,
			content: { "text/event-stream": { schema: z.string() } },
		},
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

export function registerEventRoutes(
	app: App,
	{ eventBus, config: { http } }: Pick<Cradle, "eventBus" | "config">,
): void {
	const heartbeatMs: number = http.idle_timeout_ms / INTERVALS_PER_IDLE_TIMEOUT;
	const idleTimeoutSeconds: number = http.idle_timeout_ms / 1000;
	app.openapi(eventsRoute, (c: Context<EventsRoute>): Response => {
		const server: RequestTimeouts = c.env as RequestTimeouts;
		const request: Request = c.req.raw;
		// Bun does not count the stream's own writes as activity: the idle timeout would end it.
		server.timeout(request, 0);
		const lastEventId: string | undefined =
			c.req.valid("header")["Last-Event-ID"];
		return streamSSE(c, async (stream: SSEStreamingApi): Promise<void> => {
			let pendingHeartbeat: Promise<void> | undefined;
			/** The intervals the pending heartbeat has waited for the client to read. */
			let waitedIntervals: number = 0;
			const heartbeat: () => void = (): void => {
				// One heartbeat waiting for a client that stopped reading is enough.
				pendingHeartbeat ??= stream.write(HEARTBEAT).then((): void => {
					pendingHeartbeat = undefined;
					waitedIntervals = 0;
				});
			};
			// Bun sends the headers with the first chunk of the body.
			heartbeat();
			const subscription: ISubscription = eventBus.subscribe(
				lastEventId,
				(event: ServiceEvent): Promise<void> =>
					stream.writeSSE({
						id: String(event.id),
						event: event.type,
						data: JSON.stringify(event.data),
					}),
			);
			const heartbeats: Timer = setInterval((): void => {
				if (pendingHeartbeat === undefined) {
					heartbeat();
					return;
				}
				// A client that took no heartbeat for the idle timeout has stopped reading. Without
				// events, the bound on undelivered ones would never end its subscription.
				waitedIntervals += 1;
				if (waitedIntervals >= INTERVALS_PER_IDLE_TIMEOUT) {
					subscription.cancel();
				}
			}, heartbeatMs);
			stream.onAbort((): void => {
				subscription.cancel();
			});
			await subscription.ended;
			clearInterval(heartbeats);
			if (!stream.aborted) {
				// The connection gets its idle timeout back, which also closes it when the client
				// stopped reading and the stream cannot finish.
				server.timeout(request, idleTimeoutSeconds);
			}
		});
	});
}
