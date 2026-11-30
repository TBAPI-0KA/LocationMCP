import { describe, expect, test } from "bun:test";
import { validate } from "@scalar/openapi-parser";
import type { App } from "../../src/app.ts";
import { createApp } from "../../src/app.ts";
import { DOCS_PATH, OPENAPI_PATH } from "../../src/routes/docs.ts";
import type { TestContainer } from "../support.ts";
import { BASE_CONFIG, createTestContainer } from "../support.ts";

interface Operation {
	responses?: Record<
		string,
		{
			content?: Record<string, { schema?: unknown }>;
			headers?: Record<string, unknown>;
		}
	>;
}

interface OpenApiDocument {
	openapi: string;
	info: { title: string; version: string };
	paths: Record<string, Record<string, Operation>>;
	components: { schemas: Record<string, Record<string, unknown>> };
}

function appWith(version: string = "abc123"): App {
	const { container }: TestContainer = createTestContainer({
		version: { commit: version },
	});
	return createApp(container.cradle);
}

async function documentOf(app: App): Promise<OpenApiDocument> {
	const response: Response = await app.request(OPENAPI_PATH);
	expect(response.status).toBe(200);
	return (await response.json()) as OpenApiDocument;
}

/** Resolves a `#/components/schemas/<name>` reference to the schema it names. */
function resolve(
	document: OpenApiDocument,
	schema: unknown,
): Record<string, unknown> {
	const ref: unknown = (schema as Record<string, unknown>)["$ref"];
	if (typeof ref !== "string") {
		return schema as Record<string, unknown>;
	}
	const name: string = ref.replace("#/components/schemas/", "");
	const resolved: Record<string, unknown> | undefined =
		document.components.schemas[name];
	if (resolved === undefined) {
		throw new Error(`Unresolved reference ${ref}`);
	}
	return resolved;
}

describe("OpenAPI document", () => {
	test("is OpenAPI 3.1 with the service version", async () => {
		const document: OpenApiDocument = await documentOf(appWith("abc123"));
		expect(document.openapi).toBe("3.1.0");
		expect(document.info).toEqual({
			title: "Location Service",
			version: "abc123",
		});
	});

	test("is valid per the OpenAPI 3.1 specification", async () => {
		const text: string = await (await appWith().request(OPENAPI_PATH)).text();
		const result: Awaited<ReturnType<typeof validate>> = await validate(text);
		expect(result.errors ?? []).toEqual([]);
		expect(result.valid).toBe(true);
	});

	test("lists every route the service serves, but the document and the reference", async () => {
		const app: App = appWith();
		const document: OpenApiDocument = await documentOf(app);
		const documented: string[] = Object.entries(document.paths)
			.flatMap(([path, operations]: [string, Record<string, Operation>]) =>
				Object.keys(operations).map(
					(method: string): string => `${method.toUpperCase()} ${path}`,
				),
			)
			.sort();
		// A route with a validator appears once per handler in the router.
		const served: string[] = [
			...new Set(
				app.routes
					.filter(
						(route: { method: string; path: string }): boolean =>
							route.method !== "ALL" &&
							route.path !== OPENAPI_PATH &&
							route.path !== DOCS_PATH,
					)
					.map(
						(route: { method: string; path: string }): string =>
							`${route.method} ${route.path.replace(/:([^/]+)/g, "{$1}")}`,
					),
			),
		].sort();
		expect(served.length).toBeGreaterThanOrEqual(6);
		expect(documented).toEqual(served);
		expect(documented).toContain("POST /api/v1/conversions");
		expect(documented).toContain("POST /api/v1/geodesy/distance");
		expect(documented).toContain("POST /api/v1/geodesy/destination");
		expect(documented).toContain("POST /api/v1/geodesy/area");
		for (const route of [
			"GET /api/v1/places",
			"POST /api/v1/places",
			"GET /api/v1/places/nearby",
			"GET /api/v1/places/{id}",
			"PATCH /api/v1/places/{id}",
			"DELETE /api/v1/places/{id}",
			"POST /api/v1/conversions/batch",
			"GET /api/v1/jobs/{id}",
			"GET /api/v1/jobs/{id}/result",
			"DELETE /api/v1/jobs/{id}",
		]) {
			expect(documented).toContain(route);
		}
	});

	test("describes the name conflicts of places with the place-name-taken problem", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		for (const [path, method] of [
			["/api/v1/places", "post"],
			["/api/v1/places/{id}", "patch"],
		] as const) {
			const content: { schema?: unknown } | undefined =
				document.paths[path]?.[method]?.responses?.["409"]?.content?.[
					"application/problem+json"
				];
			expect(content).toBeDefined();
			const properties: Record<string, unknown> = resolve(
				document,
				content?.schema,
			)["properties"] as Record<string, unknown>;
			expect(properties["type"]).toMatchObject({
				enum: ["/api/v1/problems/place-name-taken"],
			});
		}
	});

	test("documents the Location of a created place", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		expect(
			document.paths["/api/v1/places"]?.["post"]?.responses?.["201"]?.headers,
		).toHaveProperty("Location");
	});

	test("describes the conflicts of the job routes with their problems and the job status", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		for (const [path, method, type] of [
			["/api/v1/jobs/{id}/result", "get", "job-not-completed"],
			["/api/v1/jobs/{id}", "delete", "job-finished"],
		] as const) {
			const content: { schema?: unknown } | undefined =
				document.paths[path]?.[method]?.responses?.["409"]?.content?.[
					"application/problem+json"
				];
			expect(content).toBeDefined();
			const properties: Record<string, unknown> = resolve(
				document,
				content?.schema,
			)["properties"] as Record<string, unknown>;
			expect(properties["type"]).toMatchObject({
				enum: [`/api/v1/problems/${type}`],
			});
			expect(properties).toHaveProperty("jobStatus");
		}
	});

	test("documents the Location of a queued job", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		expect(
			document.paths["/api/v1/conversions/batch"]?.["post"]?.responses?.["202"]
				?.headers,
		).toHaveProperty("Location");
	});

	test("states the configured maximum of points in the batch request", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		for (const name of [
			"LlhBatchConversionRequest",
			"EcefBatchConversionRequest",
			"EnuBatchConversionRequest",
		]) {
			const properties: Record<string, Record<string, unknown>> = document
				.components.schemas[name]?.["properties"] as Record<
				string,
				Record<string, unknown>
			>;
			expect(properties["points"]).toMatchObject({
				minItems: 1,
				maxItems: BASE_CONFIG.jobs.max_points,
			});
		}
	});

	test("describes the 400 of the conversion endpoint with the validation problem", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		const content: { schema?: unknown } | undefined =
			document.paths["/api/v1/conversions"]?.["post"]?.responses?.["400"]
				?.content?.["application/problem+json"];
		expect(content).toBeDefined();
		const schema: Record<string, unknown> = resolve(document, content?.schema);
		const properties: Record<string, Record<string, unknown>> = schema[
			"properties"
		] as Record<string, Record<string, unknown>>;
		// A single-valued enum is how the generator writes a constant.
		expect(properties["type"]).toMatchObject({
			enum: ["/api/v1/problems/validation-error"],
		});
		expect(properties).toHaveProperty("errors");
	});

	test("describes every error response of the body endpoints as problem details", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		for (const path of [
			"/api/v1/conversions",
			"/api/v1/geodesy/distance",
			"/api/v1/geodesy/destination",
			"/api/v1/geodesy/area",
		]) {
			const responses: NonNullable<Operation["responses"]> =
				document.paths[path]?.["post"]?.responses ?? {};
			expect(Object.keys(responses).sort()).toEqual([
				"200",
				"400",
				"413",
				"500",
			]);
			for (const status of ["400", "413", "500"]) {
				expect(Object.keys(responses[status]?.content ?? {})).toEqual([
					"application/problem+json",
				]);
			}
		}
	});

	test("describes the request body of every endpoint that takes one as required", async () => {
		const document: OpenApiDocument = await documentOf(appWith());
		for (const path of [
			"/api/v1/conversions",
			"/api/v1/geodesy/distance",
			"/api/v1/geodesy/destination",
			"/api/v1/geodesy/area",
		]) {
			const operation: Record<string, unknown> | undefined = document.paths[
				path
			]?.["post"] as Record<string, unknown> | undefined;
			expect(operation?.["requestBody"]).toMatchObject({ required: true });
		}
	});
});

describe("API reference", () => {
	test("is an HTML page that loads the document, with telemetry off", async () => {
		const response: Response = await appWith().request(DOCS_PATH);
		expect(response.status).toBe(200);
		expect(response.headers.get("content-type")).toContain("text/html");
		const html: string = await response.text();
		expect(html).toContain(OPENAPI_PATH);
		expect(html).toContain('"telemetry": false');
		expect(html).not.toContain("proxyUrl");
	});

	test("loads the bundle of one pinned version", async () => {
		const html: string = await (await appWith().request(DOCS_PATH)).text();
		const sources: string[] = [...html.matchAll(/<script src="([^"]+)"/g)].map(
			(match: RegExpMatchArray): string => match[1] ?? "",
		);
		expect(sources).toEqual([
			"https://cdn.jsdelivr.net/npm/@scalar/api-reference@1.86.0",
		]);
	});
});
