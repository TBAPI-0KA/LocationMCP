import type { MigrationInterface, QueryRunner } from "typeorm";

export class CreatePlaces1795996800000 implements MigrationInterface {
	// Explicit, because TypeORM falls back to the class name, which a bundler may change.
	public readonly name: string = "CreatePlaces1795996800000";

	public async up(queryRunner: QueryRunner): Promise<void> {
		await queryRunner.query(`
			CREATE TABLE "places" (
				"id" uuid PRIMARY KEY,
				"name" text NOT NULL,
				"description" text,
				"latitude" double precision NOT NULL,
				"longitude" double precision NOT NULL,
				"height" double precision NOT NULL,
				"tags" text[] NOT NULL,
				"created_at" timestamptz NOT NULL,
				"updated_at" timestamptz NOT NULL
			)
		`);
		await queryRunner.query(
			`CREATE UNIQUE INDEX "places_name_key" ON "places" (lower("name"))`,
		);
		await queryRunner.query(
			`CREATE INDEX "places_position_idx" ON "places" ("latitude", "longitude")`,
		);
	}

	public async down(queryRunner: QueryRunner): Promise<void> {
		await queryRunner.query(`DROP TABLE "places"`);
	}
}
