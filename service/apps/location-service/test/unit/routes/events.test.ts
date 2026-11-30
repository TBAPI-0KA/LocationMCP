import type { Mock } from "bun:test";
import { afterEach, describe, expect, spyOn, test } from "bun:test";
import type { Place } from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import type { RequestTimeouts } from "../../../src/routes/events.ts";
import { EVENTS_PATH } from "../../../src/routes/events.ts";
import type {
	Deliver,
	IEventBus,
	ISubscription,
} from "../../../src/services/event-bus.ts";
import type { TestContainer } from "../../support.ts";
import { BASE_CONFIG, createTestContainer, waitFor } from "../../support.ts";

const HEARTBEAT: string = ": heartbeat\n\n";
const IDLE_TIMEOUT_MS: number = 4000;

const PLACE: Place = {
	id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
	name: "Louvre",
	latitude: 48.8606,
	longitude: 2.3376,
	height: 35,
	tags: [],
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:53.589Z",
};

/** What the route subscribed with, and the means to end the subscription. */
interface Subscribed {
	lastEventId: string | undefined;
	deliver: Deliver;
	end: () => void;
	isCancelled: () => boolean;
}

interface MockedApp {
	app: App;
	subscriptions: Subscribed[];
	/** The calls of the fake server's `timeout`: the request and the seconds. */
	timeouts: [Request, number][];
	server: RequestTimeouts;
}

/** An app on a bus whose subscriptions the test ends, served by a fake Bun server. */
function mockedApp(): MockedApp {
	const subscriptions: Subscribed[] = [];
	const eventBus: IEventBus = {
		publish: (): void => undefined,
		subscribe: (
			lastEventId: string | undefined,
			deliver: Deliver,
		): ISubscription => {
			let end: () => void = (): void => undefined;
			const ended: Promise<void> = new Promise<void>(
				(resolve: () => void): void => {
					end = resolve;
				},
			);
			let cancelled: boolean = false;
			subscriptions.push({
				lastEventId,
				deliver,
				end: (): void => {
					end();
				},
				isCancelled: (): boolean => cancelled,
			});
			return {
				ended,
				cancel: (): void => {
					cancelled = true;
					end();
				},
			};
		},
		close: (): void => undefined,
	};
	const timeouts: [Request, number][] = [];
	const server: RequestTimeouts = {
		timeout: (request: Request, seconds: number): void => {
			timeouts.push([request, seconds]);
		},
	};
	const { container }: TestContainer = createTestContainer({
		config: {
			...BASE_CONFIG,
			http: { ...BASE_CONFIG.http, idle_timeout_ms: IDLE_TIMEOUT_MS },
		},
		eventBus,
	});
	return { app: createApp(container.cradle), subscriptions, timeouts, server };
}

/** The seconds of each call of the fake server's `timeout`. */
function secondsOf(mocked: MockedApp): number[] {
	return mocked.timeouts.map(
		([, seconds]: [Request, number]): number => seconds,
	);
}

interface Chunk {
	done: boolean;
	value?: Uint8Array | undefined;
}

/** What the tests need of a body reader. */
interface Reader {
	read(): Promise<Chunk>;
	cancel(): Promise<void>;
}

interface Opened {
	response: Response;
	reader: Reader;
	subscribed: Subscribed;
}

async function open(
	mocked: MockedApp,
	headers: Record<string, string> = {},
): Promise<Opened> {
	const response: Response = await mocked.app.request(
		EVENTS_PATH,
		{ headers },
		mocked.server,
	);
	const subscribed: Subscribed | undefined = mocked.subscriptions.at(-1);
	if (response.body === null || subscribed === undefined) {
		throw new Error("The stream did not open.");
	}
	return { response, reader: response.body.getReader(), subscribed };
}

/** Reads until the text read so far holds, or the body ends; answers that text. */
async function readUntil(
	reader: Reader,
	holds: (text: string) => boolean,
): Promise<string> {
	const decoder: TextDecoder = new TextDecoder();
	let text: string = "";
	while (!holds(text)) {
		const { done, value }: Chunk = await reader.read();
		if (done) {
			break;
		}
		text += decoder.decode(value, { stream: true });
	}
	return text;
}

async function readToEnd(reader: Reader): Promise<string> {
	return await readUntil(reader, (): boolean => false);
}

/** Lets the pending promise reactions run. */
function settle(): Promise<void> {
	return new Promise<void>((resolve: () => void): void => {
		setImmediate(resolve);
	});
}

interface Heartbeats {
	/** Runs the route's heartbeat as its timer would. */
	beat: () => void;
	intervalMs: number;
}

const intervals: Mock<typeof setInterval>[] = [];

/** Captures the interval the next stream sets up, which then only runs when the test says. */
function captureHeartbeats(): () => Heartbeats {
	const realSetInterval: typeof setInterval = setInterval;
	const handlers: [() => void, number][] = [];
	const spy: Mock<typeof setInterval> = spyOn(
		globalThis,
		"setInterval",
	).mockImplementation(((handler: () => void, timeout: number): Timer => {
		handlers.push([handler, timeout]);
		return realSetInterval((): void => undefined, 2 ** 30);
	}) as typeof setInterval);
	intervals.push(spy);
	return (): Heartbeats => {
		const [handler, timeout]: [() => void, number] = handlers[0] ?? [
			(): void => undefined,
			Number.NaN,
		];
		return { beat: handler, intervalMs: timeout };
	};
}

afterEach((): void => {
	for (const spy of intervals.splice(0)) {
		spy.mockRestore();
	}
});

describe("GET /api/v1/events", () => {
	test("answers 200 with text/event-stream, starting with a heartbeat", async () => {
		const mocked: MockedApp = mockedApp();
		const { response, reader, subscribed }: Opened = await open(mocked);
		expect(response.status).toBe(200);
		expect(response.headers.get("content-type")).toBe("text/event-stream");
		expect(response.headers.get("cache-control")).toBe("no-cache");
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		expect(subscribed.lastEventId).toBeUndefined();
		await reader.cancel();
	});

	test("turns the idle timeout off for its own request", async () => {
		const mocked: MockedApp = mockedApp();
		const { reader }: Opened = await open(mocked);
		expect(mocked.timeouts).toHaveLength(1);
		const [request, seconds]: [Request, number] = mocked.timeouts[0] ?? [
			new Request("http://unused"),
			Number.NaN,
		];
		expect(new URL(request.url).pathname).toBe(EVENTS_PATH);
		expect(seconds).toBe(0);
		await reader.cancel();
	});

	test("subscribes with the Last-Event-ID it is given", async () => {
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked, {
			"Last-Event-ID": "1773480413589000",
		});
		expect(subscribed.lastEventId).toBe("1773480413589000");
		await reader.cancel();
	});

	test("writes each event with its id, type and JSON data, once the previous is written", async () => {
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		const written: Promise<void> = subscribed.deliver({
			id: 1773480413589000,
			type: "place.created",
			data: PLACE,
		});
		const text: string = await readUntil(reader, (read: string): boolean =>
			read.endsWith("id: 1773480413589000\n\n"),
		);
		expect(text).toBe(
			`${HEARTBEAT}event: place.created\ndata: ${JSON.stringify(PLACE)}\nid: 1773480413589000\n\n`,
		);
		await written;
		const reset: Promise<void> = subscribed.deliver({
			id: 1773480413589000,
			type: "reset",
			data: {},
		});
		expect(
			await readUntil(reader, (read: string): boolean => read.endsWith("\n\n")),
		).toBe("event: reset\ndata: {}\nid: 1773480413589000\n\n");
		await reset;
		await reader.cancel();
	});

	test("sends a heartbeat at half the idle timeout", async () => {
		const heartbeats: () => Heartbeats = captureHeartbeats();
		const mocked: MockedApp = mockedApp();
		const { reader }: Opened = await open(mocked);
		const { beat, intervalMs }: Heartbeats = heartbeats();
		expect(intervalMs).toBe(IDLE_TIMEOUT_MS / 2);
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		beat();
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		await reader.cancel();
	});

	test("lets no more than one heartbeat wait for a client that stopped reading", async () => {
		const heartbeats: () => Heartbeats = captureHeartbeats();
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		const { beat }: Heartbeats = heartbeats();
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		// The client reads no more: the response holds one heartbeat, and one more waits for it.
		for (let interval: number = 0; interval < 5; interval++) {
			beat();
			await settle();
		}
		subscribed.end();
		expect(await readToEnd(reader)).toBe(HEARTBEAT.repeat(2));
	});

	test("ends the subscription of a client that has taken no heartbeat for the idle timeout", async () => {
		const heartbeats: () => Heartbeats = captureHeartbeats();
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		const { beat }: Heartbeats = heartbeats();
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		// The client reads no more: the response holds one heartbeat, and the next one waits.
		beat();
		await settle();
		beat();
		await settle();
		// It has waited half the idle timeout.
		beat();
		await settle();
		expect(subscribed.isCancelled()).toBe(false);
		// And now the whole idle timeout.
		beat();
		await settle();
		expect(subscribed.isCancelled()).toBe(true);
		// What was written reaches a client that reads again, and the response ends.
		expect(await readToEnd(reader)).toBe(HEARTBEAT.repeat(2));
		expect(secondsOf(mocked)).toEqual([0, IDLE_TIMEOUT_MS / 1000]);
	});

	test("keeps the subscription of a client that takes a waiting heartbeat within the idle timeout", async () => {
		const heartbeats: () => Heartbeats = captureHeartbeats();
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		const { beat }: Heartbeats = heartbeats();
		expect(
			await readUntil(reader, (text: string): boolean => text !== ""),
		).toBe(HEARTBEAT);
		for (let round: number = 0; round < 3; round++) {
			// A heartbeat in the response, the next waiting for half the idle timeout.
			beat();
			await settle();
			beat();
			await settle();
			beat();
			await settle();
			// Then the client reads both: the wait starts over.
			expect(
				await readUntil(
					reader,
					(text: string): boolean => text === HEARTBEAT.repeat(2),
				),
			).toBe(HEARTBEAT.repeat(2));
			await settle();
		}
		expect(subscribed.isCancelled()).toBe(false);
		await reader.cancel();
	});

	test("ends the response when the subscription ends, and gives the request its idle timeout back", async () => {
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		subscribed.end();
		expect(await readToEnd(reader)).toBe(HEARTBEAT);
		expect(secondsOf(mocked)).toEqual([0, IDLE_TIMEOUT_MS / 1000]);
		expect(mocked.timeouts[1]?.[0]).toBe(mocked.timeouts[0]?.[0]);
	});

	test("cancels the subscription when the client goes away, and leaves the timeout off", async () => {
		const mocked: MockedApp = mockedApp();
		const { reader, subscribed }: Opened = await open(mocked);
		await reader.cancel();
		await waitFor(subscribed.isCancelled);
		await settle();
		expect(secondsOf(mocked)).toEqual([0]);
	});
});
