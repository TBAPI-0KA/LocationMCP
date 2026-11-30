import { describe, expect, test } from "bun:test";
import type {
	BatchConversionRequest,
	Job,
	JobFinishedProblem,
	JobNotCompletedProblem,
	JobResult,
	ProblemDetails,
	ValidationErrorItem,
} from "@location-mcp/contracts";
import type { App } from "../../../src/app.ts";
import { createApp } from "../../../src/app.ts";
import { ProblemError, toProblem } from "../../../src/problem.ts";
import type { IJobService } from "../../../src/services/job-service.ts";
import type { TestContainer } from "../../support.ts";
import { createTestContainer } from "../../support.ts";
import { expectValidationProblem, problemOf } from "./support.ts";

const JOBS: string = "/api/v1/jobs";
const ID: string = "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90";

const JOB: Job = {
	id: ID,
	status: "running",
	from: "llh",
	to: "ecef",
	total: 10,
	processed: 4,
	createdAt: "2026-03-14T09:26:53.589Z",
	updatedAt: "2026-03-14T09:26:54.589Z",
	startedAt: "2026-03-14T09:26:53.789Z",
};

const CANCELLED: Job = { ...JOB, status: "cancelled" };

const RESULT: JobResult = { points: [{ x: 1, y: 2, z: 3 }] };

const NOT_COMPLETED: JobNotCompletedProblem = {
	type: "/api/v1/problems/job-not-completed",
	title: "Job Not Completed",
	status: 409,
	jobStatus: "running",
};

const FINISHED: JobFinishedProblem = {
	type: "/api/v1/problems/job-finished",
	title: "Job Finished",
	status: 409,
	jobStatus: "completed",
};

/** One call of the mocked service: the method and its arguments. */
type Call = [string, ...unknown[]];

interface MockedApp {
	app: App;
	calls: Call[];
}

/** An app whose job service records its calls and answers JOB, or what the overrides say. */
function mockedApp(overrides: Partial<IJobService> = {}): MockedApp {
	const calls: Call[] = [];
	const jobService: IJobService = {
		submit: (request: BatchConversionRequest): Promise<Job> => {
			calls.push(["submit", request]);
			return Promise.resolve(JOB);
		},
		get: (id: string): Promise<Job> => {
			calls.push(["get", id]);
			return Promise.resolve(JOB);
		},
		result: (id: string): Promise<JobResult> => {
			calls.push(["result", id]);
			return Promise.resolve(RESULT);
		},
		cancel: (id: string): Promise<Job> => {
			calls.push(["cancel", id]);
			return Promise.resolve(CANCELLED);
		},
		...overrides,
	};
	const { container }: TestContainer = createTestContainer({ jobService });
	return { app: createApp(container.cradle), calls };
}

function rejecting(problem: ProblemDetails): () => Promise<never> {
	return (): Promise<never> => Promise.reject(new ProblemError(problem));
}

async function parametersOf(response: Response): Promise<string[]> {
	return (await expectValidationProblem(response)).errors.map(
		(error: ValidationErrorItem): string => error.parameter ?? "",
	);
}

async function cancel(app: App, id: string): Promise<Response> {
	return await app.request(`${JOBS}/${id}`, { method: "DELETE" });
}

describe("GET /api/v1/jobs/{id}", () => {
	test("answers the job of the service, given the id", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(`${JOBS}/${ID}`);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(JOB);
		expect(calls).toEqual([["get", ID]]);
	});

	test("rejects an id that is not a UUID without calling the service", async () => {
		const { app, calls }: MockedApp = mockedApp();
		expect(await parametersOf(await app.request(`${JOBS}/not-a-uuid`))).toEqual(
			["id"],
		);
		expect(calls).toEqual([]);
	});

	test("answers an unknown id with 404 problem details", async () => {
		const response: Response = await mockedApp({
			get: rejecting(toProblem(404, "No job has this id.")),
		}).app.request(`${JOBS}/${ID}`);
		expect(response.status).toBe(404);
		expect(await problemOf(response)).toMatchObject({
			type: "about:blank",
			status: 404,
			detail: "No job has this id.",
		});
	});
});

describe("GET /api/v1/jobs/{id}/result", () => {
	test("answers the points of the service, given the id", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await app.request(`${JOBS}/${ID}/result`);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(RESULT);
		expect(calls).toEqual([["result", ID]]);
	});

	test("rejects an id that is not a UUID without calling the service", async () => {
		const { app, calls }: MockedApp = mockedApp();
		expect(
			await parametersOf(await app.request(`${JOBS}/not-a-uuid/result`)),
		).toEqual(["id"]);
		expect(calls).toEqual([]);
	});

	test("answers a job that is not completed with 409 and its status", async () => {
		const response: Response = await mockedApp({
			result: rejecting(NOT_COMPLETED),
		}).app.request(`${JOBS}/${ID}/result`);
		expect(response.status).toBe(409);
		expect(await problemOf(response)).toMatchObject({
			type: "/api/v1/problems/job-not-completed",
			status: 409,
			jobStatus: "running",
		});
	});

	test("answers an unknown id with 404", async () => {
		const response: Response = await mockedApp({
			result: rejecting(toProblem(404, "No job has this id.")),
		}).app.request(`${JOBS}/${ID}/result`);
		expect(response.status).toBe(404);
	});
});

describe("DELETE /api/v1/jobs/{id}", () => {
	test("answers the cancelled job, given the id", async () => {
		const { app, calls }: MockedApp = mockedApp();
		const response: Response = await cancel(app, ID);
		expect(response.status).toBe(200);
		expect(await response.json()).toEqual(CANCELLED);
		expect(calls).toEqual([["cancel", ID]]);
	});

	test("rejects an id that is not a UUID without calling the service", async () => {
		const { app, calls }: MockedApp = mockedApp();
		expect(await parametersOf(await cancel(app, "not-a-uuid"))).toEqual(["id"]);
		expect(calls).toEqual([]);
	});

	test("answers a completed job with 409 and its status", async () => {
		const response: Response = await cancel(
			mockedApp({ cancel: rejecting(FINISHED) }).app,
			ID,
		);
		expect(response.status).toBe(409);
		expect(await problemOf(response)).toMatchObject({
			type: "/api/v1/problems/job-finished",
			status: 409,
			jobStatus: "completed",
		});
	});

	test("answers an unknown id with 404", async () => {
		const response: Response = await cancel(
			mockedApp({ cancel: rejecting(toProblem(404)) }).app,
			ID,
		);
		expect(response.status).toBe(404);
	});
});
