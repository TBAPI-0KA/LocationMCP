import {
	afterAll,
	beforeAll,
	beforeEach,
	describe,
	expect,
	test,
} from "bun:test";
import type { NearbyPlaceList, NearbyQuery } from "@location-mcp/contracts";
import type { BoundingBox, Llh } from "@location-mcp/geodesy";
import { geodesicDirect } from "@location-mcp/geodesy";
import type { AwilixContainer } from "awilix";
import type { DataSource } from "typeorm";
import type { Cradle } from "../../../src/container.ts";
import type { PlaceRecord } from "../../../src/entities/place.ts";
import { placeEntity } from "../../../src/entities/place.ts";
import type { NearestQuery } from "../../../src/repositories/place-repository.ts";
import { PlaceRepository } from "../../../src/repositories/place-repository.ts";
import type { IPlaceService } from "../../../src/services/place-service.ts";
import { PlaceService } from "../../../src/services/place-service.ts";
import { recordingEventBus } from "../../support.ts";
import { emptyTables, migratedContainer } from "../support.ts";

/**
 * The repository, recording how many places each box search loads. Unbounded, it drops the
 * nearest query and loads the whole box, as the search did before it was bounded.
 */
class CountingRepository extends PlaceRepository {
	public readonly loaded: number[] = [];
	private readonly bounded: boolean;

	public constructor(dataSource: DataSource, bounded: boolean) {
		super({ dataSource });
		this.bounded = bounded;
	}

	public override async findInBox(
		box: BoundingBox,
		nearest?: NearestQuery,
	): Promise<PlaceRecord[]> {
		const records: PlaceRecord[] = await super.findInBox(
			box,
			this.bounded ? nearest : undefined,
		);
		this.loaded.push(records.length);
		return records;
	}
}

let container: AwilixContainer<Cradle>;
let dataSource: DataSource;
let bounded: CountingRepository;
let unbounded: CountingRepository;

beforeAll(async (): Promise<void> => {
	container = await migratedContainer();
	dataSource = container.cradle.dataSource;
});

beforeEach(async (): Promise<void> => {
	await emptyTables(dataSource);
	bounded = new CountingRepository(dataSource, true);
	unbounded = new CountingRepository(dataSource, false);
});

afterAll(async (): Promise<void> => {
	await container.dispose();
});

function serviceOver(repository: CountingRepository): IPlaceService {
	return new PlaceService({
		placeRepository: repository,
		eventBus: recordingEventBus().eventBus,
	});
}

/** Stores one place at each position, in a single statement. */
async function store(positions: Llh[]): Promise<void> {
	if (positions.length === 0) {
		return;
	}
	const now: Date = new Date();
	await dataSource.getRepository(placeEntity).insert(
		positions.map(
			({ latitude, longitude }: Llh, index: number): PlaceRecord => ({
				id: Bun.randomUUIDv7(),
				name: `place ${String(index)}`,
				description: null,
				latitude,
				longitude,
				height: 0,
				tags: [],
				createdAt: now,
				updatedAt: now,
			}),
		),
	);
}

/** A seeded Park–Miller generator of numbers in [0, 1), so that every run checks the same cases. */
function generator(seed: number): () => number {
	let state: number = seed;
	return (): number => {
		state = (state * 16807) % 2147483647;
		return (state - 1) / 2147483646;
	};
}

function between(random: () => number, min: number, max: number): number {
	return min + random() * (max - min);
}

function sign(random: () => number): number {
	return random() < 0.5 ? -1 : 1;
}

/** From 1e-100 down past the smallest subnormal number, where it rounds to 0; either sign. */
function tiny(random: () => number): number {
	return sign(random) * 10 ** -between(random, 100, 330);
}

/**
 * A center anywhere, at the origin, near a pole, near the antimeridian, or on a pole or the
 * antimeridian. Only near 0 can coordinates differ by tiny amounts.
 */
function randomCenter(random: () => number): Llh {
	const region: number = random();
	if (region < 0.3) {
		return {
			latitude: between(random, -90, 90),
			longitude: between(random, -180, 180),
			height: 0,
		};
	}
	if (region < 0.4) {
		return { latitude: 0, longitude: 0, height: 0 };
	}
	if (region < 0.6) {
		return {
			latitude: sign(random) * between(random, 89, 90),
			longitude: between(random, -180, 180),
			height: 0,
		};
	}
	if (region < 0.8) {
		return {
			latitude: between(random, -60, 60),
			longitude: sign(random) * between(random, 179, 180),
			height: 0,
		};
	}
	return {
		latitude: random() < 0.5 ? sign(random) * 90 : between(random, -60, 60),
		longitude: sign(random) * 180,
		height: 0,
	};
}

/**
 * Places around the center: some within 1% of one distance in every direction, or of the
 * radius, where the haversine and the geodesic can order them differently; some on the position
 * of another, so that distances tie; some within a micrometer of the center or a tiny difference
 * of its coordinates; and some anywhere.
 */
function randomPositions(
	random: () => number,
	center: Llh,
	radius: number,
): Llh[] {
	const positions: Llh[] = [];
	const shell: number = radius * random();
	const count: number = Math.floor(random() * 40);
	for (let index: number = 0; index < count; index++) {
		const kind: number = random();
		const azimuth: number = between(random, 0, 360);
		const earlier: Llh | undefined =
			positions[Math.floor(random() * positions.length)];
		if (kind < 0.15 && earlier !== undefined) {
			positions.push(earlier);
		} else if (kind < 0.25) {
			positions.push({
				latitude: between(random, -90, 90),
				longitude: between(random, -180, 180),
				height: 0,
			});
		} else if (kind < 0.3) {
			positions.push(geodesicDirect(center, azimuth, random() * 1e-6).point);
		} else if (kind < 0.4) {
			positions.push({
				latitude: center.latitude + tiny(random),
				longitude: center.longitude + tiny(random),
				height: 0,
			});
		} else if (kind < 0.65) {
			positions.push(
				geodesicDirect(center, azimuth, shell * between(random, 0.99, 1.01))
					.point,
			);
		} else if (kind < 0.8) {
			positions.push(
				geodesicDirect(center, azimuth, radius * between(random, 0.99, 1.01))
					.point,
			);
		} else {
			positions.push(
				geodesicDirect(center, azimuth, radius * between(random, 0, 1.3)).point,
			);
		}
	}
	return positions;
}

function sum(values: number[]): number {
	return values.reduce(
		(total: number, value: number): number => total + value,
		0,
	);
}

describe("nearby search", () => {
	test("answers as the whole box does, for random places and queries", async () => {
		const random: () => number = generator(20261201);
		for (let round: number = 0; round < 200; round++) {
			await emptyTables(dataSource);
			const center: Llh = randomCenter(random);
			const radius: number = Math.min(2.1e7, 10 ** between(random, 0, 7.4));
			const query: NearbyQuery = {
				latitude: center.latitude,
				longitude: center.longitude,
				radius,
				limit:
					random() < 0.8
						? 1 + Math.floor(random() * 5)
						: 1 + Math.floor(random() * 100),
			};
			await store(randomPositions(random, center, radius));
			const expected: NearbyPlaceList =
				await serviceOver(unbounded).nearby(query);
			// The query in both makes a failure name its case.
			expect({ query, ...(await serviceOver(bounded).nearby(query)) }).toEqual({
				query,
				...expected,
			});
		}
		expect(sum(bounded.loaded)).toBeLessThan(sum(unbounded.loaded));
	}, 60000);

	test("loads few of the places of a crowded area for a small limit", async () => {
		const center: Llh = { latitude: 48.8584, longitude: 2.2945, height: 0 };
		const random: () => number = generator(7);
		await store(
			Array.from(
				{ length: 2000 },
				(): Llh =>
					geodesicDirect(
						center,
						between(random, 0, 360),
						1000 * Math.sqrt(random()),
					).point,
			),
		);
		const query: NearbyQuery = {
			latitude: center.latitude,
			longitude: center.longitude,
			radius: 5000,
			limit: 5,
		};
		const found: NearbyPlaceList = await serviceOver(bounded).nearby(query);
		expect(found).toEqual(await serviceOver(unbounded).nearby(query));
		expect(found.items).toHaveLength(5);
		expect(unbounded.loaded).toEqual([2000]);
		expect(bounded.loaded[0]).toBeLessThan(20);
	}, 30000);
});
