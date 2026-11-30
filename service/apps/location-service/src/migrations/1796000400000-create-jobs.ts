import type { MigrationInterface, QueryRunner } from "typeorm";

export class CreateJobs1796000400000 implements MigrationInterface {
	// Explicit, because TypeORM falls back to the class name, which a bundler may change.
	public readonly name: string = "CreateJobs1796000400000";

	public async up(queryRunner: QueryRunner): Promise<void> {
		await queryRunner.query(`
			CREATE TABLE "jobs" (
				"id" uuid PRIMARY KEY,
				"status" text NOT NULL CONSTRAINT "jobs_status_check"
					CHECK ("status" IN ('queued', 'running', 'completed', 'failed', 'cancelled')),
				"from_frame" text NOT NULL,
				"to_frame" text NOT NULL,
				"origin" jsonb,
				"points" jsonb NOT NULL,
				"result" jsonb,
				"total" integer NOT NULL,
				"processed" integer NOT NULL,
				"error" text,
				"created_at" timestamptz NOT NULL,
				"updated_at" timestamptz NOT NULL,
				"started_at" timestamptz,
				"finished_at" timestamptz
			)
		`);
		await queryRunner.query(
			`CREATE INDEX "jobs_status_id_idx" ON "jobs" ("status", "id")`,
		);
	}

	public async down(queryRunner: QueryRunner): Promise<void> {
		await queryRunner.query(`DROP TABLE "jobs"`);
	}
}
