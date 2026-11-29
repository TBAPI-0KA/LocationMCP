import { Scalar } from "@scalar/hono-api-reference";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";

export const OPENAPI_PATH: string = "/api/v1/openapi.json";
export const DOCS_PATH: string = "/docs";

/** The browser bundle of the reference, pinned so the page never picks up a release nobody chose. */
const SCALAR_BUNDLE: string =
	"https://cdn.jsdelivr.net/npm/@scalar/api-reference@1.86.0";

/** Call after every other route: the document lists the routes registered so far. */
export function registerDocsRoutes(
	app: App,
	{ version }: Pick<Cradle, "version">,
): void {
	app.doc31(OPENAPI_PATH, {
		openapi: "3.1.0",
		info: { title: "Location Service", version: version.commit },
	});
	app.get(
		DOCS_PATH,
		Scalar({
			url: OPENAPI_PATH,
			cdn: SCALAR_BUNDLE,
			telemetry: false,
			pageTitle: "Location Service API",
		}),
	);
}
