import type { BoundingBox, DegreeRange, Llh } from "@location-mcp/geodesy";
import { WGS84 } from "@location-mcp/geodesy";
import type {
	DataSource,
	DeleteResult,
	EntityManager,
	Repository,
	SelectQueryBuilder,
	WhereExpressionBuilder,
} from "typeorm";
import { Brackets, QueryFailedError } from "typeorm";
import type { Cradle } from "../container.ts";
import type { PlaceRecord } from "../entities/place.ts";
import { placeEntity } from "../entities/place.ts";

/** Another place holds the name, regardless of case. */
export class PlaceNameConflictError extends Error {
	public constructor() {
		super("Another place has this name.");
	}
}

/** The `limit` places nearest to `center` within `radius` meters by geodesic distance. */
export interface NearestQuery {
	center: Llh;
	radius: number;
	limit: number;
}

export interface IPlaceRepository {
	/** Stores a new place; rejects with PlaceNameConflictError when its name is taken. */
	insert(place: PlaceRecord): Promise<void>;
	findById(id: string): Promise<PlaceRecord | undefined>;
	/**
	 * Stores what `change` makes of the place, holding its row locked from the read to the write,
	 * so concurrent changes apply one after the other. Resolves undefined when no place has the
	 * id; rejects with PlaceNameConflictError when the new name is taken.
	 */
	update(
		id: string,
		change: (place: PlaceRecord) => PlaceRecord,
	): Promise<PlaceRecord | undefined>;
	/** Resolves false when no place has the id. */
	delete(id: string): Promise<boolean>;
	/** Up to `limit` places with ids after `after`, or from the first, in id order. */
	listAfter(after: string | undefined, limit: number): Promise<PlaceRecord[]>;
	/**
	 * The places inside the box, in no particular order. Given `nearest`, only those that can be
	 * among its places: a superset of them, which the caller narrows by the exact distance.
	 */
	findInBox(box: BoundingBox, nearest?: NearestQuery): Promise<PlaceRecord[]>;
}

const UNIQUE_VIOLATION: string = "23505";

/** The unique index on `lower(name)`, created by the places migration. */
const NAME_INDEX: string = "places_name_key";

/** The members of a node-postgres error that identify a constraint violation. */
interface PostgresError {
	code?: string;
	constraint?: string;
}

/**
 * The relative error ε of the haversine distance d on the sphere of mean radius R1 against the
 * WGS 84 geodesic g between the same latitudes and longitudes: d·(1 − ε) ≤ g ≤ d·(1 + ε). The
 * radii of curvature M and N lie in [b²/a, a²/b], so the ellipsoid's line element
 * M² dφ² + N² cos²φ dλ² lies between (b²/a)² and (a²/b)² times dφ² + cos²φ dλ², and the sphere's
 * is R1² times that: every path, the shortest included, is 0.99442 to 1.00449 times as long on the
 * ellipsoid as on the sphere. One percent leaves room for the rounding of both distances.
 */
const EPSILON: number = 0.01;

/**
 * Degrees that smaller differences of latitude or longitude are raised to, so that no product
 * in the haversine underflows, which PostgreSQL reports as an error. It adds under 1e-94 m.
 */
const MIN_DIFFERENCE: number = 1e-100;

/**
 * Meters added to both bounds near zero, where a relative bound cannot hold: the raised
 * differences, and GeographicLib's error of up to 15 nm.
 */
const SLACK: number = 1e-6;

/**
 * The haversine distance in meters from (`:latitude`, `:longitude`) to the place of `alias`, on
 * the sphere of diameter `:diameter`. `sind` and `cosd` are exact at multiples of 90°, and
 * `least` keeps rounding from carrying asin past 1 between antipodes.
 */
function haversine(alias: string): string {
	return `asin(sqrt(least(1,
		power(sind(greatest(abs(${alias}.latitude - :latitude), :minDifference) / 2), 2)
		+ cosd(${alias}.latitude) * cosd(:latitude)
		* power(sind(greatest(abs(${alias}.longitude - :longitude), :minDifference) / 2), 2)
	))) * :diameter`;
}

export class PlaceRepository implements IPlaceRepository {
	private readonly dataSource: DataSource;
	private readonly places: Repository<PlaceRecord>;

	public constructor({ dataSource }: Pick<Cradle, "dataSource">) {
		this.dataSource = dataSource;
		this.places = dataSource.getRepository(placeEntity);
	}

	public async insert(place: PlaceRecord): Promise<void> {
		await this.mapNameConflict(async (): Promise<void> => {
			await this.places.insert(place);
		});
	}

	public async findById(id: string): Promise<PlaceRecord | undefined> {
		return (await this.places.findOneBy({ id })) ?? undefined;
	}

	public async update(
		id: string,
		change: (place: PlaceRecord) => PlaceRecord,
	): Promise<PlaceRecord | undefined> {
		return await this.mapNameConflict(
			(): Promise<PlaceRecord | undefined> =>
				this.dataSource.transaction(
					async (manager: EntityManager): Promise<PlaceRecord | undefined> => {
						const places: Repository<PlaceRecord> =
							manager.getRepository(placeEntity);
						const current: PlaceRecord | null = await places
							.createQueryBuilder("place")
							.setLock("pessimistic_write")
							.where("place.id = :id", { id })
							.getOne();
						if (current === null) {
							return undefined;
						}
						const changed: PlaceRecord = change(current);
						await places.update({ id }, changed);
						return changed;
					},
				),
		);
	}

	public async delete(id: string): Promise<boolean> {
		const result: DeleteResult = await this.places.delete({ id });
		return (result.affected ?? 0) > 0;
	}

	public async listAfter(
		after: string | undefined,
		limit: number,
	): Promise<PlaceRecord[]> {
		const query: SelectQueryBuilder<PlaceRecord> = this.places
			.createQueryBuilder("place")
			.orderBy("place.id", "ASC")
			.limit(limit);
		if (after !== undefined) {
			query.where("place.id > :after", { after });
		}
		return await query.getMany();
	}

	/**
	 * With `nearest`, one statement ranks the box by bounds on the geodesic: D, the `limit`-th
	 * smallest upper bound, is at least the geodesic of the `limit`-th nearest place, so a place
	 * whose lower bound exceeds D, or the radius widened by ε, cannot rank. LEAST ignores the
	 * null of a box with fewer places.
	 */
	public async findInBox(
		box: BoundingBox,
		nearest?: NearestQuery,
	): Promise<PlaceRecord[]> {
		const query: SelectQueryBuilder<PlaceRecord> = this.inBox("place", box);
		if (nearest !== undefined) {
			const ranked: SelectQueryBuilder<PlaceRecord> = this.inBox("other", box)
				.select(`${haversine("other")} * :upper + :slack`, "bound")
				.orderBy("bound");
			query.andWhere(
				`${haversine("place")} * :lower - :slack <= least(:radius, (${ranked.getQuery()} LIMIT 1 OFFSET :rank))`,
				{
					...ranked.getParameters(),
					latitude: nearest.center.latitude,
					longitude: nearest.center.longitude,
					minDifference: MIN_DIFFERENCE,
					diameter: 2 * WGS84.meanRadius,
					lower: 1 - EPSILON,
					upper: 1 + EPSILON,
					slack: SLACK,
					radius: nearest.radius * (1 + EPSILON),
					rank: nearest.limit - 1,
				},
			);
		}
		return await query.getMany();
	}

	/** Turns a unique violation of the name index into PlaceNameConflictError. */
	private async mapNameConflict<T>(action: () => Promise<T>): Promise<T> {
		try {
			return await action();
		} catch (error: unknown) {
			if (error instanceof QueryFailedError) {
				const { code, constraint }: PostgresError =
					error.driverError as PostgresError;
				if (code === UNIQUE_VIOLATION && constraint === NAME_INDEX) {
					throw new PlaceNameConflictError();
				}
			}
			throw error;
		}
	}

	/** The places, under `alias`, inside the box. */
	private inBox(
		alias: string,
		{ latitudes, longitudes }: BoundingBox,
	): SelectQueryBuilder<PlaceRecord> {
		return this.places
			.createQueryBuilder(alias)
			.where(`${alias}.latitude BETWEEN :south AND :north`, {
				south: latitudes.min,
				north: latitudes.max,
			})
			.andWhere(
				new Brackets((query: WhereExpressionBuilder): void => {
					longitudes.forEach((range: DegreeRange, index: number): void => {
						const west: string = `west${String(index)}`;
						const east: string = `east${String(index)}`;
						query.orWhere(`${alias}.longitude BETWEEN :${west} AND :${east}`, {
							[west]: range.min,
							[east]: range.max,
						});
					});
				}),
			);
	}
}
