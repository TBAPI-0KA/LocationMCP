import type {
	NearbyPlace,
	NearbyPlaceList,
	NearbyQuery,
	Place,
	PlaceCreate,
	PlaceList,
	PlaceListQuery,
	PlaceNameTakenProblem,
	PlacePatch,
	ProblemDetails,
	ValidationProblem,
} from "@location-mcp/contracts";
import {
	idSchema,
	PROBLEM_TITLES,
	PROBLEM_TYPES,
} from "@location-mcp/contracts";
import type { Llh } from "@location-mcp/geodesy";
import { boundingBox, geodesicInverse } from "@location-mcp/geodesy";
import type { Cradle } from "../container.ts";
import type { PlaceRecord } from "../entities/place.ts";
import { ProblemError, toProblem, validationProblem } from "../problem.ts";
import type {
	IPlaceRepository,
	Written,
} from "../repositories/place-repository.ts";
import { PlaceNameConflictError } from "../repositories/place-repository.ts";
import type { IEventBus } from "./event-bus.ts";

type PlaceEventType = "place.created" | "place.updated" | "place.deleted";

/**
 * Saved places. Rejects with ProblemError for what the client must see: 404 for an id no place
 * has, 409 `place-name-taken` for a name another place holds regardless of case, 400 for a
 * cursor this service did not issue. Publishes every change as it is stored, before its commit,
 * so that the events of a place come in the order of its changes.
 */
export interface IPlaceService {
	/** A page of places in creation order, continuing after the cursor's place. */
	list(query: PlaceListQuery): Promise<PlaceList>;
	create(request: PlaceCreate): Promise<Place>;
	get(id: string): Promise<Place>;
	/** Changes the members the patch gives; a null description removes it. */
	update(id: string, patch: PlacePatch): Promise<Place>;
	delete(id: string): Promise<void>;
	/** The places within the radius by geodesic distance, nearest first. */
	nearby(query: NearbyQuery): Promise<NearbyPlaceList>;
}

const NOT_FOUND: ProblemDetails = toProblem(404, "No place has this id.");

const NAME_TAKEN: PlaceNameTakenProblem = {
	type: PROBLEM_TYPES.placeNameTaken,
	title: PROBLEM_TITLES.placeNameTaken,
	status: 409,
	detail: "Another place has this name, regardless of case.",
};

const INVALID_CURSOR: ValidationProblem = validationProblem([
	{ detail: "Not a cursor of this API.", parameter: "cursor" },
]);

interface Candidate {
	record: PlaceRecord;
	distance: number;
}

/** Nearest first; at equal distances in id order, as the database sorts uuids. */
function byDistance(a: Candidate, b: Candidate): number {
	if (a.distance !== b.distance) {
		return a.distance - b.distance;
	}
	return a.record.id < b.record.id ? -1 : a.record.id > b.record.id ? 1 : 0;
}

function toPlace(record: PlaceRecord): Place {
	return {
		id: record.id,
		name: record.name,
		...(record.description === null ? {} : { description: record.description }),
		latitude: record.latitude,
		longitude: record.longitude,
		height: record.height,
		tags: record.tags,
		createdAt: record.createdAt.toISOString(),
		updatedAt: record.updatedAt.toISOString(),
	};
}

/** Ids, timestamps and paging over the repository; the database's unique index decides name conflicts. */
export class PlaceService implements IPlaceService {
	private readonly placeRepository: IPlaceRepository;
	private readonly eventBus: IEventBus;

	public constructor({
		placeRepository,
		eventBus,
	}: Pick<Cradle, "placeRepository" | "eventBus">) {
		this.placeRepository = placeRepository;
		this.eventBus = eventBus;
	}

	public async list({ limit, cursor }: PlaceListQuery): Promise<PlaceList> {
		const after: string | undefined =
			cursor === undefined ? undefined : this.decodeCursor(cursor);
		// One more than the page: whether it exists decides the next cursor.
		const records: PlaceRecord[] = await this.placeRepository.listAfter(
			after,
			limit + 1,
		);
		const items: Place[] = records.slice(0, limit).map(toPlace);
		const last: Place | undefined = items.at(-1);
		return records.length > limit && last !== undefined
			? { items, nextCursor: this.encodeCursor(last.id) }
			: { items };
	}

	public async create(request: PlaceCreate): Promise<Place> {
		const now: Date = new Date();
		const record: PlaceRecord = {
			id: Bun.randomUUIDv7(),
			name: request.name.trim(),
			description: request.description ?? null,
			latitude: request.latitude,
			longitude: request.longitude,
			height: request.height,
			tags: request.tags,
			createdAt: now,
			updatedAt: now,
		};
		await this.mapNameConflict(
			(): Promise<void> =>
				this.placeRepository.insert(record, this.publisher("place.created")),
		);
		return toPlace(record);
	}

	public async get(id: string): Promise<Place> {
		const record: PlaceRecord | undefined =
			await this.placeRepository.findById(id);
		if (record === undefined) {
			throw new ProblemError(NOT_FOUND);
		}
		return toPlace(record);
	}

	public async update(id: string, patch: PlacePatch): Promise<Place> {
		const record: PlaceRecord | undefined = await this.mapNameConflict(
			(): Promise<PlaceRecord | undefined> =>
				this.placeRepository.update(
					id,
					(current: PlaceRecord): PlaceRecord => this.patched(current, patch),
					this.publisher("place.updated"),
				),
		);
		if (record === undefined) {
			throw new ProblemError(NOT_FOUND);
		}
		return toPlace(record);
	}

	public async delete(id: string): Promise<void> {
		const deleted: PlaceRecord | undefined = await this.placeRepository.delete(
			id,
			this.publisher("place.deleted"),
		);
		if (deleted === undefined) {
			throw new ProblemError(NOT_FOUND);
		}
	}

	public async nearby({
		latitude,
		longitude,
		radius,
		limit,
	}: NearbyQuery): Promise<NearbyPlaceList> {
		const center: Llh = { latitude, longitude, height: 0 };
		const records: PlaceRecord[] = await this.placeRepository.findInBox(
			boundingBox(center, radius),
			{ center, radius, limit },
		);
		const items: NearbyPlace[] = records
			.map(
				(record: PlaceRecord): Candidate => ({
					record,
					distance: geodesicInverse(center, record).distance,
				}),
			)
			.filter((candidate: Candidate): boolean => candidate.distance <= radius)
			.sort(byDistance)
			.slice(0, limit)
			.map(
				({ record, distance }: Candidate): NearbyPlace => ({
					place: toPlace(record),
					distance,
				}),
			);
		return { items };
	}

	/**
	 * The patched state. `updatedAt` moves past the stored value even when the clock has not, as
	 * within one millisecond of the last write.
	 */
	private patched(current: PlaceRecord, patch: PlacePatch): PlaceRecord {
		return {
			...current,
			name: patch.name?.trim() ?? current.name,
			description:
				patch.description === undefined
					? current.description
					: patch.description,
			latitude: patch.latitude ?? current.latitude,
			longitude: patch.longitude ?? current.longitude,
			height: patch.height ?? current.height,
			tags: patch.tags ?? current.tags,
			updatedAt: new Date(
				Math.max(Date.now(), current.updatedAt.getTime() + 1),
			),
		};
	}

	/**
	 * Publishes the place a write stores. The repository runs it before the commit, while an update
	 * or a deletion still holds the row lock, so a later change of the place publishes later.
	 */
	private publisher(type: PlaceEventType): Written {
		return (record: PlaceRecord): void => {
			this.eventBus.publish(type, toPlace(record));
		};
	}

	/** The cursor is the base64url encoding of the last id of a page. */
	private encodeCursor(id: string): string {
		return Buffer.from(id).toString("base64url");
	}

	/** The id a cursor names; only the exact encoding of a UUID is a cursor. */
	private decodeCursor(cursor: string): string {
		const id: string = Buffer.from(cursor, "base64url").toString();
		if (!idSchema.safeParse(id).success || this.encodeCursor(id) !== cursor) {
			throw new ProblemError(INVALID_CURSOR);
		}
		return id;
	}

	private async mapNameConflict<T>(action: () => Promise<T>): Promise<T> {
		try {
			return await action();
		} catch (error: unknown) {
			if (error instanceof PlaceNameConflictError) {
				throw new ProblemError(NAME_TAKEN);
			}
			throw error;
		}
	}
}
