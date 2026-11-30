import { afterEach, describe, expect, setSystemTime, test } from "bun:test";
import type { Job, Place } from "@location-mcp/contracts";
import type {
	Deliver,
	IEventBus,
	ISubscription,
	ServiceEvent,
} from "../../../src/services/event-bus.ts";
import {
	EVENT_BUFFER_SIZE,
	EventBus,
} from "../../../src/services/event-bus.ts";
import { waitFor } from "../../support.ts";

const NOW: Date = new Date("2026-03-14T09:26:53.589Z");
/** The id of the first event of a bus created at NOW. */
const FIRST: number = NOW.getTime() * 1000;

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

const JOB: Job = {
	id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91",
	status: "running",
	from: "llh",
	to: "ecef",
	total: 10,
	processed: 4,
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:54.589Z",
	startedAt: "2026-03-14T09:26:53.789Z",
};

interface Follower {
	subscription: ISubscription;
	/** The events delivered so far. */
	events: ServiceEvent[];
	isEnded: () => boolean;
}

/** Subscribes with a delivery that records each event and is written at once, or as `deliver` says. */
function follow(
	bus: IEventBus,
	lastEventId?: string,
	deliver: Deliver = (): Promise<void> => Promise.resolve(),
): Follower {
	const events: ServiceEvent[] = [];
	const subscription: ISubscription = bus.subscribe(
		lastEventId,
		(event: ServiceEvent): Promise<void> => {
			events.push(event);
			return deliver(event);
		},
	);
	let ended: boolean = false;
	void subscription.ended.then((): void => {
		ended = true;
	});
	return { subscription, events, isEnded: (): boolean => ended };
}

/** A bus created at NOW, so that its first id is FIRST. */
function busAtNow(): IEventBus {
	setSystemTime(NOW);
	const bus: IEventBus = new EventBus();
	setSystemTime();
	return bus;
}

function publishPlaces(bus: IEventBus, count: number): void {
	for (let index: number = 0; index < count; index++) {
		bus.publish("place.updated", PLACE);
	}
}

function idsOf(events: ServiceEvent[]): number[] {
	return events.map((event: ServiceEvent): number => event.id);
}

/** Ids from the first to the last, both included. */
function range(first: number, last: number): number[] {
	return Array.from(
		{ length: last - first + 1 },
		(_: unknown, index: number): number => first + index,
	);
}

/** Waits until the follower has received the number of events, and checks it has not received more. */
async function received(follower: Follower, count: number): Promise<void> {
	await waitFor((): boolean => follower.events.length >= count);
	expect(follower.events).toHaveLength(count);
}

afterEach((): void => {
	setSystemTime();
});

describe("ids", () => {
	test("start at the process start time in microseconds and grow by one with every event", async () => {
		const bus: IEventBus = busAtNow();
		const follower: Follower = follow(bus);
		bus.publish("place.created", PLACE);
		bus.publish("job.progress", JOB);
		bus.publish("place.deleted", PLACE);
		await received(follower, 3);
		expect(follower.events).toEqual([
			{ id: FIRST, type: "place.created", data: PLACE },
			{ id: FIRST + 1, type: "job.progress", data: JOB },
			{ id: FIRST + 2, type: "place.deleted", data: PLACE },
		]);
		expect(Number.isSafeInteger(FIRST + 2)).toBe(true);
	});

	test("of a restarted process start above every id of the previous one", async () => {
		const before: IEventBus = busAtNow();
		// Fewer events than microseconds until the restart.
		publishPlaces(before, 500);
		const lastBefore: number = FIRST + 499;
		setSystemTime(new Date(NOW.getTime() + 1));
		const after: IEventBus = new EventBus();
		const follower: Follower = follow(after, String(lastBefore));
		after.publish("place.created", PLACE);
		await received(follower, 2);
		const [reset, created]: ServiceEvent[] = follower.events;
		expect(reset?.type).toBe("reset");
		expect(created?.id).toBe(FIRST + 1000);
		expect(created?.id).toBeGreaterThan(lastBefore);
	});
});

describe("a subscription without an id", () => {
	test("gets the events published after it, in order, and none before", async () => {
		const bus: IEventBus = busAtNow();
		bus.publish("place.created", PLACE);
		const follower: Follower = follow(bus);
		bus.publish("job.progress", JOB);
		bus.publish("job.completed", { ...JOB, status: "completed" });
		await received(follower, 2);
		expect(follower.events).toEqual([
			{ id: FIRST + 1, type: "job.progress", data: JOB },
			{
				id: FIRST + 2,
				type: "job.completed",
				data: { ...JOB, status: "completed" },
			},
		]);
	});
});

describe("resumption", () => {
	test("an id in the buffer resumes with the events after it, then live ones", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 5);
		const follower: Follower = follow(bus, String(FIRST + 1));
		bus.publish("place.created", PLACE);
		await received(follower, 4);
		expect(idsOf(follower.events)).toEqual(range(FIRST + 2, FIRST + 5));
	});

	test("the latest id resumes with live events only", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 5);
		const follower: Follower = follow(bus, String(FIRST + 4));
		bus.publish("place.created", PLACE);
		await received(follower, 1);
		expect(idsOf(follower.events)).toEqual([FIRST + 5]);
	});

	test("the id before the oldest buffered event resumes with the whole buffer", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, EVENT_BUFFER_SIZE + 5);
		const follower: Follower = follow(bus, String(FIRST + 4));
		await received(follower, EVENT_BUFFER_SIZE);
		expect(idsOf(follower.events)).toEqual(
			range(FIRST + 5, FIRST + EVENT_BUFFER_SIZE + 4),
		);
	});

	test("subscribing in the same step as a publish loses no event and repeats none", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 3);
		const follower: Follower = follow(bus, String(FIRST));
		bus.publish("place.created", PLACE);
		await received(follower, 3);
		expect(idsOf(follower.events)).toEqual(range(FIRST + 1, FIRST + 3));
	});
});

describe("reset", () => {
	async function expectReset(
		bus: IEventBus,
		lastEventId: string,
		latest: number,
	): Promise<void> {
		const follower: Follower = follow(bus, lastEventId);
		bus.publish("place.created", PLACE);
		await received(follower, 2);
		expect(follower.events).toEqual([
			{ id: latest, type: "reset", data: {} },
			{ id: latest + 1, type: "place.created", data: PLACE },
		]);
		follower.subscription.cancel();
	}

	test("an evicted id starts with a reset at the latest id, then live events", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, EVENT_BUFFER_SIZE + 2);
		// The oldest buffered event is FIRST + 2, so FIRST + 1 still resumes.
		await expectReset(bus, String(FIRST), FIRST + EVENT_BUFFER_SIZE + 1);
	});

	test("an id this process did not issue starts with a reset", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 2);
		await expectReset(bus, String(FIRST - 2), FIRST + 1);
		await expectReset(bus, String(FIRST + 1000), FIRST + 2);
	});

	test("a malformed id starts with a reset", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 2);
		let latest: number = FIRST + 1;
		for (const lastEventId of [
			"",
			"abc",
			"-1",
			"1.5",
			` ${String(FIRST)}`,
			"1e3",
			"0x10",
		]) {
			await expectReset(bus, lastEventId, latest);
			latest += 1;
		}
	});

	test("before any event, a reset is at the id before the first, from which a client resumes", async () => {
		const bus: IEventBus = busAtNow();
		const first: Follower = follow(bus, "abc");
		await received(first, 1);
		expect(first.events).toEqual([{ id: FIRST - 1, type: "reset", data: {} }]);
		const resumed: Follower = follow(bus, String(FIRST - 1));
		bus.publish("place.created", PLACE);
		await received(resumed, 1);
		expect(idsOf(resumed.events)).toEqual([FIRST]);
	});

	test("the id of a reset resumes without another reset, unless events were evicted since", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 3);
		const reset: Follower = follow(bus, "abc");
		await received(reset, 1);
		const resetId: number = reset.events[0]?.id ?? 0;
		expect(resetId).toBe(FIRST + 2);
		reset.subscription.cancel();

		publishPlaces(bus, 2);
		const resumed: Follower = follow(bus, String(resetId));
		await received(resumed, 2);
		expect(idsOf(resumed.events)).toEqual([FIRST + 3, FIRST + 4]);
		resumed.subscription.cancel();

		publishPlaces(bus, EVENT_BUFFER_SIZE);
		await expectReset(bus, String(resetId), FIRST + EVENT_BUFFER_SIZE + 4);
	});
});

describe("close", () => {
	test("ends every subscription, and nothing more is delivered", async () => {
		const bus: IEventBus = busAtNow();
		const live: Follower = follow(bus);
		const reset: Follower = follow(bus, "abc");
		await received(reset, 1);
		bus.close();
		bus.publish("place.created", PLACE);
		await waitFor(live.isEnded);
		await waitFor(reset.isEnded);
		expect(live.events).toEqual([]);
		expect(idsOf(reset.events)).toEqual([FIRST - 1]);
	});

	test("a later subscription ends at once without a backlog", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, 3);
		bus.close();
		const follower: Follower = follow(bus, String(FIRST));
		await waitFor(follower.isEnded);
		bus.publish("place.created", PLACE);
		await follower.subscription.ended;
		expect(follower.events).toEqual([]);
	});
});

describe("delivery", () => {
	test("hands over one event at a time, the next once the previous is written", async () => {
		const bus: IEventBus = busAtNow();
		const writes: (() => void)[] = [];
		const follower: Follower = follow(
			bus,
			undefined,
			(): Promise<void> =>
				new Promise<void>((resolve: () => void): void => {
					writes.push(resolve);
				}),
		);
		publishPlaces(bus, 3);
		await received(follower, 1);
		writes[0]?.();
		await received(follower, 2);
		writes[1]?.();
		await received(follower, 3);
		expect(idsOf(follower.events)).toEqual(range(FIRST, FIRST + 2));
	});

	test("a cancelled subscription gets nothing more, and the others keep receiving", async () => {
		const bus: IEventBus = busAtNow();
		const cancelled: Follower = follow(bus);
		const other: Follower = follow(bus);
		bus.publish("place.created", PLACE);
		await received(cancelled, 1);
		cancelled.subscription.cancel();
		bus.publish("place.updated", PLACE);
		await received(other, 2);
		await waitFor(cancelled.isEnded);
		expect(cancelled.events).toHaveLength(1);
	});

	test("a failed write ends the subscription", async () => {
		const bus: IEventBus = busAtNow();
		const follower: Follower = follow(
			bus,
			undefined,
			(): Promise<void> => Promise.reject(new Error("connection reset")),
		);
		bus.publish("place.created", PLACE);
		await waitFor(follower.isEnded);
		bus.publish("place.updated", PLACE);
		await received(follower, 1);
	});

	test("a subscriber that leaves more than the buffer size undelivered is ended, and the others keep receiving", async () => {
		const bus: IEventBus = busAtNow();
		// Its first write never completes, as with a client that stopped reading.
		const stalled: Follower = follow(
			bus,
			undefined,
			(): Promise<void> => new Promise<void>((): void => undefined),
		);
		const healthy: Follower = follow(bus);
		const batch: number = 100;
		for (let sent: number = 0; sent < EVENT_BUFFER_SIZE; sent += batch) {
			publishPlaces(bus, batch);
			await received(healthy, sent + batch);
		}
		expect(stalled.events).toHaveLength(1);
		expect(stalled.isEnded()).toBe(false);

		bus.publish("place.created", PLACE);
		await waitFor(stalled.isEnded);
		bus.publish("place.created", PLACE);
		await received(healthy, EVENT_BUFFER_SIZE + 2);
		expect(healthy.isEnded()).toBe(false);
		expect(stalled.events).toHaveLength(1);
	});

	test("a resumption that replays the whole buffer is not ended by a live event published before the replay is written", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, EVENT_BUFFER_SIZE);
		let release: () => void = (): void => undefined;
		const readable: Promise<void> = new Promise<void>(
			(resolve: () => void): void => {
				release = resolve;
			},
		);
		// The writes complete once the client reads, which it does only after the live event.
		const resumed: Follower = follow(
			bus,
			String(FIRST - 1),
			(): Promise<void> => readable,
		);
		bus.publish("place.created", PLACE);
		release();
		await received(resumed, EVENT_BUFFER_SIZE + 1);
		expect(idsOf(resumed.events)).toEqual(
			range(FIRST, FIRST + EVENT_BUFFER_SIZE),
		);
		expect(resumed.isEnded()).toBe(false);
	});

	test("after a replay, a subscriber is ended only once its live events exceed the buffer size", async () => {
		const bus: IEventBus = busAtNow();
		publishPlaces(bus, EVENT_BUFFER_SIZE);
		// Its first write never completes, as with a client that stopped reading.
		const stalled: Follower = follow(
			bus,
			String(FIRST - 1),
			(): Promise<void> => new Promise<void>((): void => undefined),
		);
		const healthy: Follower = follow(bus);
		publishPlaces(bus, EVENT_BUFFER_SIZE);
		await received(healthy, EVENT_BUFFER_SIZE);
		expect(stalled.isEnded()).toBe(false);

		bus.publish("place.created", PLACE);
		await waitFor(stalled.isEnded);
		expect(stalled.events).toHaveLength(1);
	});
});
