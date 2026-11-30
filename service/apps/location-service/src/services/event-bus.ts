import type { EventPayloads, EventType } from "@location-mcp/contracts";

/**
 * How many events the bus keeps for resumption, and how many live ones a subscriber may leave
 * undelivered.
 */
export const EVENT_BUFFER_SIZE: number = 1000;

/** The types the services publish; a `reset` only ever starts a subscription. */
export type PublishedEventType = Exclude<EventType, "reset">;

export interface ServiceEvent<T extends EventType = EventType> {
	id: number;
	type: T;
	data: EventPayloads[T];
}

/**
 * Hands one event to a subscriber and settles once it is written. The bus hands over the next
 * event only then; a rejection ends the subscription.
 */
export type Deliver = (event: ServiceEvent) => Promise<void>;

export interface ISubscription {
	/** Resolves once the subscription has ended: cancelled, the bus closed, or its delivery stalled. */
	readonly ended: Promise<void>;
	/** Ends the subscription; nothing more is delivered. */
	cancel(): void;
}

/**
 * The changes to places and jobs, numbered and buffered for resumption. Ids start at the process
 * start time in microseconds, so they keep increasing across restarts.
 */
export interface IEventBus {
	/** Numbers the event, buffers it and hands it to every subscriber. */
	publish<T extends PublishedEventType>(type: T, data: EventPayloads[T]): void;
	/**
	 * Starts with the buffered events after `lastEventId`, or with a `reset` when the buffer cannot
	 * continue from it, then delivers what is published until the subscription ends. Without an id
	 * it starts with the next event published.
	 */
	subscribe(lastEventId: string | undefined, deliver: Deliver): ISubscription;
	/** Ends every subscription; a subscription made afterwards ends at once. */
	close(): void;
}

/** Delivers its events one after the other, and ends instead of falling further behind. */
class Subscription implements ISubscription {
	public readonly ended: Promise<void>;
	private readonly deliver: Deliver;
	private readonly onEnd: (subscription: Subscription) => void;
	private resolveEnded: () => void = (): void => undefined;
	private delivery: Promise<void> = Promise.resolve();
	/** The live events not yet written; a replay is bounded by the buffer and does not count. */
	private undelivered: number = 0;
	private active: boolean = true;

	public constructor(
		deliver: Deliver,
		onEnd: (subscription: Subscription) => void,
	) {
		this.deliver = deliver;
		this.onEnd = onEnd;
		this.ended = new Promise<void>((resolve: () => void): void => {
			this.resolveEnded = resolve;
		});
	}

	/** Queues the events a resumption replays from the buffer, without counting them as live. */
	public replay(events: ServiceEvent[]): void {
		for (const event of events) {
			this.queue(event, (): void => undefined);
		}
	}

	/**
	 * Queues a live event behind the undelivered ones; ends the subscription when the live ones
	 * already fill a buffer.
	 */
	public send(event: ServiceEvent): void {
		if (!this.active) {
			return;
		}
		if (this.undelivered === EVENT_BUFFER_SIZE) {
			this.cancel();
			return;
		}
		this.undelivered += 1;
		this.queue(event, (): void => {
			this.undelivered -= 1;
		});
	}

	public cancel(): void {
		if (this.active) {
			this.active = false;
			this.onEnd(this);
			this.resolveEnded();
		}
	}

	/** Delivers the event once the ones before it are written; a failed write ends the subscription. */
	private queue(event: ServiceEvent, written: () => void): void {
		this.delivery = this.delivery
			.then((): Promise<void> | undefined =>
				this.active ? this.deliver(event) : undefined,
			)
			.then(written, (): void => {
				this.cancel();
			});
	}
}

export class EventBus implements IEventBus {
	/** The id of the first event: the process start time in microseconds, below 2^53 for centuries. */
	private readonly firstId: number = Date.now() * 1000;
	/** The latest events, oldest first. */
	private readonly buffer: ServiceEvent[] = [];
	private readonly subscriptions: Set<Subscription> = new Set<Subscription>();
	private latestId: number = this.firstId - 1;
	private closed: boolean = false;

	public publish<T extends PublishedEventType>(
		type: T,
		data: EventPayloads[T],
	): void {
		this.latestId += 1;
		const event: ServiceEvent<T> = { id: this.latestId, type, data };
		this.buffer.push(event);
		if (this.buffer.length > EVENT_BUFFER_SIZE) {
			this.buffer.shift();
		}
		for (const subscription of this.subscriptions) {
			subscription.send(event);
		}
	}

	public subscribe(
		lastEventId: string | undefined,
		deliver: Deliver,
	): ISubscription {
		const subscription: Subscription = new Subscription(
			deliver,
			(ended: Subscription): void => {
				this.subscriptions.delete(ended);
			},
		);
		if (this.closed) {
			subscription.cancel();
			return subscription;
		}
		// In the same synchronous call as the backlog, so that no event falls in between.
		this.subscriptions.add(subscription);
		if (lastEventId !== undefined) {
			subscription.replay(this.backlog(lastEventId));
		}
		return subscription;
	}

	public close(): void {
		this.closed = true;
		for (const subscription of this.subscriptions) {
			subscription.cancel();
		}
	}

	/**
	 * The buffered events after the id when `oldest − 1 ≤ id ≤ latest`; otherwise a reset at the
	 * latest id, whether the id is evicted, not one of this process or not an id at all.
	 */
	private backlog(lastEventId: string): ServiceEvent[] {
		const oldestId: number = this.buffer[0]?.id ?? this.latestId + 1;
		const after: number = Number(lastEventId);
		if (
			/^\d+$/.test(lastEventId) &&
			after >= oldestId - 1 &&
			after <= this.latestId
		) {
			return this.buffer.slice(after - oldestId + 1);
		}
		return [{ id: this.latestId, type: "reset", data: {} }];
	}
}
