import {
	afterAll,
	afterEach,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type {
	ConvertedPoint,
	EventPayloads,
	Job,
	LlhPoint,
	Place,
} from "@location-mcp/contracts";
import type { AwilixContainer } from "awilix";
import type { ServiceConfig } from "../../../src/config.ts";
import type { Cradle } from "../../../src/container.ts";
import { migrateDatabase } from "../../../src/database.ts";
import { EVENTS_PATH } from "../../../src/routes/events.ts";
import type { IRunningService } from "../../../src/service.ts";
import { startService } from "../../../src/service.ts";
import type { IConversionService } from "../../../src/services/conversion-service.ts";
import type {
	Deliver,
	IEventBus,
	ISubscription,
	PublishedEventType,
} from "../../../src/services/event-bus.ts";
import {
	EVENT_BUFFER_SIZE,
	EventBus,
} from "../../../src/services/event-bus.ts";
import type { TestContainer } from "../../support.ts";
import { createTestContainer, loadTestConfig, waitFor } from "../../support.ts";
import { emptyTables, migratedContainer, recoverJobs } from "../support.ts";

const PLACES: string = "/api/v1/places";
const JOBS: string = "/api/v1/jobs";
/** For tests that follow a stream for a while. */
const FOLLOW_TIMEOUT_MS: number = 20_000;

/** A started service with a listener, as main.ts starts it. */
interface Stack {
	container: AwilixContainer<Cradle>;
	service: IRunningService;
	base: string;
}

interface StackOptions {
	http?: Partial<ServiceConfig["http"]>;
	jobs?: Partial<ServiceConfig["jobs"]>;
	conversionService?: IConversionService;
	eventBus?: IEventBus;
}

let database: AwilixContainer<Cradle>;
const stacks: Stack[] = [];

beforeAll(async (): Promise<void> => {
	database = await migratedContainer();
});

beforeEach(async (): Promise<void> => {
	await emptyTables(database.cradle.dataSource);
});

afterEach(async (): Promise<void> => {
	for (const stack of stacks.splice(0)) {
		await stack.service.shutdown();
	}
});

afterAll(async (): Promise<void> => {
	await database.dispose();
});

async function start(options: StackOptions = {}): Promise<Stack> {
	const config: ServiceConfig = await loadTestConfig();
	const { container }: TestContainer = createTestContainer({
		config: {
			...config,
			http: { ...config.http, port: 0, ...options.http },
			jobs: { ...config.jobs, ...options.jobs },
		},
		...(options.conversionService === undefined
			? {}
			: { conversionService: options.conversionService }),
		...(options.eventBus === undefined ? {} : { eventBus: options.eventBus }),
	});
	await migrateDatabase(container.cradle.dataSource);
	await recoverJobs(container);
	const service: IRunningService = startService(container);
	const stack: Stack = {
		container,
		service,
		base: `http://127.0.0.1:${String(service.port)}`,
	};
	stacks.push(stack);
	return stack;
}

async function stop(stack: Stack): Promise<void> {
	stacks.splice(stacks.indexOf(stack) >>> 0, 1);
	await stack.service.shutdown();
}

interface StreamEvent {
	id: number;
	type: string;
	data: unknown;
}

/** A client following the stream over HTTP. */
interface Follower {
	events: StreamEvent[];
	/** When each comment arrived, in milliseconds of `performance.now()`. */
	comments: number[];
	isEnded: () => boolean;
	close: () => void;
}

/** Appends what one SSE block holds: an event, or a comment. */
function parseBlock(block: string, follower: Follower): void {
	const fields: Map<string, string> = new Map<string, string>();
	for (const line of block.split("\n")) {
		if (line.startsWith(":")) {
			follower.comments.push(performance.now());
			continue;
		}
		const colon: number = line.indexOf(": ");
		fields.set(line.slice(0, colon), line.slice(colon + 2));
	}
	const id: string | undefined = fields.get("id");
	if (id !== undefined) {
		follower.events.push({
			id: Number(id),
			type: fields.get("event") ?? "",
			data: JSON.parse(fields.get("data") ?? "null") as unknown,
		});
	}
}

/** Opens the stream, with the Last-Event-ID when given, and parses it as it arrives. */
async function follow(base: string, lastEventId?: string): Promise<Follower> {
	const controller: AbortController = new AbortController();
	const response: Response = await fetch(`${base}${EVENTS_PATH}`, {
		headers: lastEventId === undefined ? {} : { "Last-Event-ID": lastEventId },
		signal: controller.signal,
	});
	expect(response.status).toBe(200);
	expect(response.headers.get("content-type")).toBe("text/event-stream");
	let ended: boolean = false;
	const follower: Follower = {
		events: [],
		comments: [],
		isEnded: (): boolean => ended,
		close: (): void => {
			controller.abort();
		},
	};
	const consume: () => Promise<void> = async (): Promise<void> => {
		const decoder: TextDecoder = new TextDecoder();
		let buffer: string = "";
		try {
			for await (const chunk of response.body ?? new ReadableStream()) {
				buffer += decoder.decode(chunk as Uint8Array, { stream: true });
				for (
					let end: number = buffer.indexOf("\n\n");
					end >= 0;
					end = buffer.indexOf("\n\n")
				) {
					parseBlock(buffer.slice(0, end), follower);
					buffer = buffer.slice(end + 2);
				}
			}
		} catch {
			// Closed by the client.
		}
		ended = true;
	};
	void consume();
	return follower;
}

/** Waits until the follower has received the number of events, and answers them. */
async function eventsOf(
	follower: Follower,
	count: number,
	timeoutMs?: number,
): Promise<StreamEvent[]> {
	await waitFor((): boolean => follower.events.length >= count, timeoutMs);
	return follower.events.slice(0, count);
}

function typesOf(events: StreamEvent[]): string[] {
	return events.map((event: StreamEvent): string => event.type);
}

function expectIncreasingIds(events: StreamEvent[]): void {
	for (const [index, event] of events.entries()) {
		expect(Number.isSafeInteger(event.id)).toBe(true);
		expect(event.id).toBeGreaterThan(events[index - 1]?.id ?? 0);
	}
}

async function send(
	base: string,
	method: string,
	path: string,
	body?: unknown,
): Promise<Response> {
	return await fetch(
		`${base}${path}`,
		body === undefined
			? { method }
			: {
					method,
					headers: { "Content-Type": "application/json" },
					body: JSON.stringify(body),
				},
	);
}

async function createPlace(base: string, name: string): Promise<Place> {
	const response: Response = await send(base, "POST", PLACES, {
		name,
		latitude: 48.8606,
		longitude: 2.3376,
	});
	expect(response.status).toBe(201);
	return (await response.json()) as Place;
}

async function submit(base: string, count: number): Promise<Job> {
	const points: LlhPoint[] = Array.from(
		{ length: count },
		(_: unknown, index: number): LlhPoint => ({
			latitude: index % 90,
			longitude: 0,
			height: 0,
		}),
	);
	const response: Response = await send(
		base,
		"POST",
		"/api/v1/conversions/batch",
		{
			from: "llh",
			to: "ecef",
			points,
		},
	);
	expect(response.status).toBe(202);
	return (await response.json()) as Job;
}

async function read(base: string, id: string): Promise<Job> {
	return (await (await send(base, "GET", `${JOBS}/${id}`)).json()) as Job;
}

/** The events about the job, as the stream delivered them. */
function jobEventsOf(follower: Follower, id: string): StreamEvent[] {
	return follower.events.filter(
		(event: StreamEvent): boolean => (event.data as Job).id === id,
	);
}

describe("place events", () => {
	test("a created, patched and deleted place arrive in order with increasing ids, each carrying the place", async () => {
		const { base }: Stack = await start();
		const follower: Follower = await follow(base);
		const created: Place = await createPlace(base, "Louvre");
		const patched: Response = await send(
			base,
			"PATCH",
			`${PLACES}/${created.id}`,
			{ height: 35, description: "Art museum" },
		);
		expect(patched.status).toBe(200);
		const updated: Place = (await patched.json()) as Place;
		expect((await send(base, "DELETE", `${PLACES}/${created.id}`)).status).toBe(
			204,
		);

		const events: StreamEvent[] = await eventsOf(follower, 3);
		expect(typesOf(events)).toEqual([
			"place.created",
			"place.updated",
			"place.deleted",
		]);
		expect(events.map((event: StreamEvent): unknown => event.data)).toEqual([
			created,
			updated,
			updated,
		]);
		expect(updated).toMatchObject({ height: 35, description: "Art museum" });
		expect(updated.updatedAt > created.updatedAt).toBe(true);
		expectIncreasingIds(events);
	});

	test("a place.updated event carries the place as a GET answers it after the update", async () => {
		const { base }: Stack = await start();
		const created: Place = await createPlace(base, "Louvre");
		const follower: Follower = await follow(base);
		const patched: Response = await send(
			base,
			"PATCH",
			`${PLACES}/${created.id}`,
			{ description: "Art museum", tags: ["museum", "art"] },
		);
		expect(patched.status).toBe(200);
		const read: Place = (await (
			await send(base, "GET", `${PLACES}/${created.id}`)
		).json()) as Place;

		const [event]: StreamEvent[] = await eventsOf(follower, 1);
		expect(event?.type).toBe("place.updated");
		expect(event?.data).toEqual(read);
	});

	test("a place.deleted event carries the place as a GET answered it just before the deletion", async () => {
		const { base }: Stack = await start();
		const created: Place = await createPlace(base, "Louvre");
		expect(
			(
				await send(base, "PATCH", `${PLACES}/${created.id}`, {
					description: "Art museum",
					height: 35,
				})
			).status,
		).toBe(200);
		const read: Place = (await (
			await send(base, "GET", `${PLACES}/${created.id}`)
		).json()) as Place;
		const follower: Follower = await follow(base);
		expect((await send(base, "DELETE", `${PLACES}/${created.id}`)).status).toBe(
			204,
		);

		const [event]: StreamEvent[] = await eventsOf(follower, 1);
		expect(event?.type).toBe("place.deleted");
		expect(event?.data).toEqual(read);
	});

	test("concurrent patches of a place arrive in the order of their commits, the last carrying the place as stored", async () => {
		const { base }: Stack = await start();
		const created: Place = await createPlace(base, "Louvre");
		const follower: Follower = await follow(base);
		const heights: number[] = Array.from(
			{ length: 10 },
			(_: unknown, index: number): number => index + 1,
		);
		const responses: Response[] = await Promise.all(
			heights.map(
				(height: number): Promise<Response> =>
					send(base, "PATCH", `${PLACES}/${created.id}`, { height }),
			),
		);
		const answered: Place[] = [];
		for (const response of responses) {
			expect(response.status).toBe(200);
			answered.push((await response.json()) as Place);
		}
		const stored: Place = (await (
			await send(base, "GET", `${PLACES}/${created.id}`)
		).json()) as Place;

		const events: StreamEvent[] = await eventsOf(follower, heights.length);
		expect(new Set(typesOf(events))).toEqual(new Set(["place.updated"]));
		// The row lock applies the patches one after the other, each with a later updatedAt than
		// the one before: their order by updatedAt is the order of their commits.
		const inCommitOrder: Place[] = answered.toSorted(
			(a: Place, b: Place): number => a.updatedAt.localeCompare(b.updatedAt),
		);
		expect(events.map((event: StreamEvent): unknown => event.data)).toEqual(
			inCommitOrder,
		);
		expect(events.at(-1)?.data).toEqual(stored);
		expectIncreasingIds(events);
	});
});

describe("job events", () => {
	test(
		"a job followed to completion sends progress that never decreases, then one completion with every point",
		async () => {
			const { base }: Stack = await start({
				jobs: { point_delay_ms: 10, progress_interval_ms: 30 },
			});
			const follower: Follower = await follow(base);
			const job: Job = await submit(base, 30);
			await waitFor(
				(): boolean =>
					jobEventsOf(follower, job.id).some(
						(event: StreamEvent): boolean => event.type === "job.completed",
					),
				FOLLOW_TIMEOUT_MS,
			);
			const events: StreamEvent[] = jobEventsOf(follower, job.id);
			const progress: StreamEvent[] = events.slice(0, -1);
			expect(progress.length).toBeGreaterThan(0);
			for (const [index, event] of progress.entries()) {
				expect(event.type).toBe("job.progress");
				expect(event.data).toMatchObject({ status: "running", total: 30 });
				expect((event.data as Job).processed).toBeGreaterThanOrEqual(
					(progress[index - 1]?.data as Job | undefined)?.processed ?? 0,
				);
			}
			const completed: StreamEvent | undefined = events.at(-1);
			expect(completed?.type).toBe("job.completed");
			expect(completed?.data).toEqual(await read(base, job.id));
			expect(completed?.data).toMatchObject({
				status: "completed",
				processed: 30,
				total: 30,
			});
			expectIncreasingIds(events);
		},
		FOLLOW_TIMEOUT_MS,
	);

	test("a cancelled job arrives as job.cancelled, carrying the job as cancelled", async () => {
		const { base }: Stack = await start({ jobs: { point_delay_ms: 60_000 } });
		const follower: Follower = await follow(base);
		const job: Job = await submit(base, 2);
		await waitFor(
			async (): Promise<boolean> =>
				(await read(base, job.id)).status === "running",
		);
		const response: Response = await send(base, "DELETE", `${JOBS}/${job.id}`);
		expect(response.status).toBe(200);
		const cancelled: Job = (await response.json()) as Job;
		const [event]: StreamEvent[] = await eventsOf(follower, 1);
		expect(event?.type).toBe("job.cancelled");
		expect(event?.data).toEqual(cancelled);
		expect(cancelled.status).toBe("cancelled");
	});

	test("a failed job arrives as job.failed, carrying the job with its error", async () => {
		const failing: IConversionService = {
			convert: (): ConvertedPoint => {
				throw new Error("projection table missing");
			},
		};
		const { base }: Stack = await start({ conversionService: failing });
		const follower: Follower = await follow(base);
		const job: Job = await submit(base, 2);
		const [event]: StreamEvent[] = await eventsOf(follower, 1);
		expect(event?.type).toBe("job.failed");
		expect(event?.data).toEqual(await read(base, job.id));
		expect(event?.data).toMatchObject({
			status: "failed",
			error: "The job failed.",
		});
	});
});

describe("resumption", () => {
	test("a client that reconnects with Last-Event-ID n gets the three events after n in order, then live events", async () => {
		const { base }: Stack = await start();
		const first: Follower = await follow(base);
		await createPlace(base, "Louvre");
		const [last]: StreamEvent[] = await eventsOf(first, 1);
		first.close();
		const missed: Place[] = [
			await createPlace(base, "Orsay"),
			await createPlace(base, "Pompidou"),
			await createPlace(base, "Rodin"),
		];

		const resumed: Follower = await follow(base, String(last?.id));
		const replayed: StreamEvent[] = await eventsOf(resumed, 3);
		expect(replayed).toEqual(
			missed.map(
				(place: Place, index: number): StreamEvent => ({
					id: (last?.id ?? 0) + index + 1,
					type: "place.created",
					data: place,
				}),
			),
		);
		const live: Place = await createPlace(base, "Carnavalet");
		const events: StreamEvent[] = await eventsOf(resumed, 4);
		expect(events[3]).toEqual({
			id: (last?.id ?? 0) + 4,
			type: "place.created",
			data: live,
		});
	});
});

describe("reset", () => {
	test("an id older than the buffer starts the stream with a reset at the latest id, then live events", async () => {
		const { base, container }: Stack = await start();
		const first: Follower = await follow(base);
		const louvre: Place = await createPlace(base, "Louvre");
		const [last]: StreamEvent[] = await eventsOf(first, 1);
		first.close();
		// More events after it than the buffer holds.
		for (let index: number = 0; index <= EVENT_BUFFER_SIZE; index++) {
			container.cradle.eventBus.publish("place.updated", louvre);
		}
		const latest: number = (last?.id ?? 0) + EVENT_BUFFER_SIZE + 1;

		const resumed: Follower = await follow(base, String(last?.id));
		const orsay: Place = await createPlace(base, "Orsay");
		expect(await eventsOf(resumed, 2)).toEqual([
			{ id: latest, type: "reset", data: {} },
			{ id: latest + 1, type: "place.created", data: orsay },
		]);
	});

	test(
		"an id from before a restart starts the stream with a reset, and the restarted service's ids are greater",
		async () => {
			const before: Stack = await start();
			const follower: Follower = await follow(before.base);
			await createPlace(before.base, "Louvre");
			const [last]: StreamEvent[] = await eventsOf(follower, 1);
			await stop(before);
			await waitFor(follower.isEnded);

			const after: Stack = await start();
			const resumed: Follower = await follow(after.base, String(last?.id));
			const orsay: Place = await createPlace(after.base, "Orsay");
			const [reset, created]: StreamEvent[] = await eventsOf(resumed, 2);
			expect(reset).toMatchObject({ type: "reset", data: {} });
			expect(created).toMatchObject({ type: "place.created", data: orsay });
			expect(reset?.id).toBeGreaterThan(last?.id ?? 0);
			expect(created?.id).toBeGreaterThan(last?.id ?? 0);
		},
		FOLLOW_TIMEOUT_MS,
	);

	test("a malformed id starts the stream with a reset, whose id then resumes without another", async () => {
		const { base }: Stack = await start();
		const first: Follower = await follow(base, "not-an-id");
		const [reset]: StreamEvent[] = await eventsOf(first, 1);
		expect(reset).toMatchObject({ type: "reset", data: {} });
		first.close();
		const louvre: Place = await createPlace(base, "Louvre");

		const resumed: Follower = await follow(base, String(reset?.id));
		expect(await eventsOf(resumed, 1)).toEqual([
			{ id: (reset?.id ?? 0) + 1, type: "place.created", data: louvre },
		]);
	});
});

describe("heartbeats", () => {
	test(
		"with an idle timeout of 2 s, a quiet stream gets a comment about every second and stays open past 5 s",
		async () => {
			const { base }: Stack = await start({ http: { idle_timeout_ms: 2000 } });
			const follower: Follower = await follow(base);
			// One comment at once, then one per second: the sixth arrives after 5 s.
			await waitFor(
				(): boolean => follower.comments.length >= 6,
				FOLLOW_TIMEOUT_MS,
			);
			const [first, ...rest]: number[] = follower.comments;
			expect((rest.at(-1) ?? 0) - (first ?? 0)).toBeGreaterThanOrEqual(4500);
			// About a second apart: the upper bound leaves a loaded machine a second of slack, and
			// still tells heartbeats that keep coming from a stream that went silent.
			for (const [index, at] of rest.entries()) {
				const gap: number = at - (follower.comments[index] ?? 0);
				expect(gap).toBeGreaterThan(500);
				expect(gap).toBeLessThan(3000);
			}
			expect(follower.events).toEqual([]);
			expect(follower.isEnded()).toBe(false);

			const louvre: Place = await createPlace(base, "Louvre");
			const [event]: StreamEvent[] = await eventsOf(follower, 1);
			expect(event?.data).toEqual(louvre);
		},
		FOLLOW_TIMEOUT_MS,
	);
});

/** A raw HTTP client of the stream, which can stop reading from its socket. */
interface RawFollower {
	socket: Bun.Socket;
	/** Everything received, framing included. */
	text: () => string;
}

async function followRaw(port: number): Promise<RawFollower> {
	const decoder: TextDecoder = new TextDecoder();
	let text: string = "";
	const socket: Bun.Socket = await Bun.connect({
		hostname: "127.0.0.1",
		port,
		socket: {
			data(_socket: Bun.Socket, data: Buffer): void {
				text += decoder.decode(data, { stream: true });
			},
		},
	});
	socket.write(`GET ${EVENTS_PATH} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n`);
	await waitFor((): boolean => text.includes(": heartbeat"));
	return { socket, text: (): string => text };
}

/** A real bus that shows the test each subscription made on it, to see when one ends. */
interface ObservedBus {
	eventBus: IEventBus;
	subscriptions: ISubscription[];
}

function observedBus(): ObservedBus {
	const bus: IEventBus = new EventBus();
	const subscriptions: ISubscription[] = [];
	return {
		eventBus: {
			publish: <T extends PublishedEventType>(
				type: T,
				data: EventPayloads[T],
			): void => {
				bus.publish(type, data);
			},
			subscribe: (
				lastEventId: string | undefined,
				deliver: Deliver,
			): ISubscription => {
				const subscription: ISubscription = bus.subscribe(lastEventId, deliver);
				subscriptions.push(subscription);
				return subscription;
			},
			close: (): void => {
				bus.close();
			},
		},
		subscriptions,
	};
}

describe("stalled clients", () => {
	test(
		"a client that stops reading is dropped once more events wait for it than the buffer holds, and the others keep receiving",
		async () => {
			const observed: ObservedBus = observedBus();
			// The idle timeout of the test configuration outlasts the test: only the bound on waiting
			// events can drop the client.
			const { base, container, service }: Stack = await start({
				eventBus: observed.eventBus,
			});
			const healthy: Follower = await follow(base);
			const stalled: RawFollower = await followRaw(service.port);
			stalled.socket.pause();
			let dropped: boolean = false;
			void observed.subscriptions[1]?.ended.then((): void => {
				dropped = true;
			});

			// The largest place the API accepts, so that the socket buffers fill early.
			const large: Place = {
				...(await createPlace(base, "x".repeat(100))),
				description: "d".repeat(1000),
				tags: Array.from({ length: 20 }, (): string => "t".repeat(50)),
			};
			await eventsOf(healthy, 1);
			// In batches the healthy client reads in between, as events come in practice, until the
			// stalled client is dropped, however much its socket buffers hold.
			const batch: number = 250;
			let published: number = 1;
			await waitFor(async (): Promise<boolean> => {
				for (let index: number = 0; index < batch; index++) {
					container.cradle.eventBus.publish("place.updated", large);
				}
				published += batch;
				await eventsOf(healthy, published, FOLLOW_TIMEOUT_MS);
				return dropped;
			}, FOLLOW_TIMEOUT_MS);

			stalled.socket.resume();
			// What was written before the drop reaches the client, then the response ends.
			await waitFor(
				(): boolean => stalled.text().endsWith("\r\n0\r\n\r\n"),
				FOLLOW_TIMEOUT_MS,
			);
			const received: number = stalled.text().split("\nid: ").length - 1;
			expect(received).toBeGreaterThan(0);
			expect(received).toBeLessThan(published);

			const live: Place = await createPlace(base, "Orsay");
			const events: StreamEvent[] = await eventsOf(healthy, published + 1);
			expect(events.at(-1)?.data).toEqual(live);
			expect(healthy.isEnded()).toBe(false);
		},
		2 * FOLLOW_TIMEOUT_MS,
	);
});
