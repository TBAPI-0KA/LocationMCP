import { EntitySchema } from "typeorm";

/** A row of `places` as the repository reads and writes it. */
export interface PlaceRecord {
	id: string;
	name: string;
	description: string | null;
	latitude: number;
	longitude: number;
	height: number;
	tags: string[];
	createdAt: Date;
	updatedAt: Date;
}

/** Maps PlaceRecord onto `places`; the migrations create the table and its indexes. */
export const placeEntity: EntitySchema<PlaceRecord> =
	// TypeORM declares the plain options object of an entity schema as a class.
	// eslint-disable-next-line @typescript-eslint/no-unsafe-class-instance-assignment
	new EntitySchema<PlaceRecord>({
		name: "Place",
		tableName: "places",
		columns: {
			id: { type: "uuid", primary: true },
			name: { type: "text" },
			description: { type: "text", nullable: true },
			latitude: { type: "double precision" },
			longitude: { type: "double precision" },
			height: { type: "double precision" },
			tags: { type: "text", array: true },
			createdAt: { name: "created_at", type: "timestamptz" },
			updatedAt: { name: "updated_at", type: "timestamptz" },
		},
	});
