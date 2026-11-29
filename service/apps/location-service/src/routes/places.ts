import type { RouteConfig, RouteHandler } from "@hono/zod-openapi";
import { createRoute, z } from "@hono/zod-openapi";
import type { Place, PlaceCreate, PlacePatch } from "@location-mcp/contracts";
import {
	nearbyPlaceListSchema,
	nearbyQuerySchema,
	placeCreateSchema,
	placeIdParamsSchema,
	placeListQuerySchema,
	placeListSchema,
	placeNameTakenProblemSchema,
	placePatchSchema,
	placeSchema,
	problemDetailsSchema,
} from "@location-mcp/contracts";
import type { App } from "../app.ts";
import type { Cradle } from "../container.ts";
import type { ApiRoute, JsonBody, ResponseConfig } from "./openapi.ts";
import {
	INVALID_BODY_RESPONSE,
	INVALID_PARAMETERS_RESPONSE,
	jsonBody,
	jsonResponseConfig,
	problemResponseConfig,
	TOO_LARGE_RESPONSE,
	UNEXPECTED_ERROR_RESPONSE,
} from "./openapi.ts";

interface IdRequest {
	params: typeof placeIdParamsSchema;
}

type ListRoute = ApiRoute<"get", { query: typeof placeListQuerySchema }>;
type CreateRoute = ApiRoute<"post", { body: JsonBody<PlaceCreate> }>;
type NearbyRoute = ApiRoute<"get", { query: typeof nearbyQuerySchema }>;
type ReadRoute = ApiRoute<"get", IdRequest>;
type UpdateRoute = ApiRoute<
	"patch",
	IdRequest & { body: JsonBody<PlacePatch> }
>;
type DeleteRoute = ApiRoute<"delete", IdRequest>;

type Context<R extends RouteConfig> = Parameters<RouteHandler<R>>[0];

const PLACES_PATH: string = "/api/v1/places";
const PLACE_PATH: string = `${PLACES_PATH}/{id}`;
const TAGS: string[] = ["Places"];

const PLACE_RESPONSE: ResponseConfig = jsonResponseConfig(
	"The place.",
	placeSchema,
);

const NOT_FOUND_RESPONSE: ResponseConfig = problemResponseConfig(
	"No place has this id.",
	problemDetailsSchema,
);

const NAME_TAKEN_RESPONSE: ResponseConfig = problemResponseConfig(
	"Another place has this name, regardless of case.",
	placeNameTakenProblemSchema,
);

const listPlacesRoute: ListRoute = createRoute({
	method: "get",
	path: PLACES_PATH,
	tags: TAGS,
	summary: "List places in creation order",
	request: { query: placeListQuerySchema },
	responses: {
		200: jsonResponseConfig(
			"A page of places; `nextCursor`, present while more follow, continues after it.",
			placeListSchema,
		),
		400: INVALID_PARAMETERS_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const createPlaceRoute: CreateRoute = createRoute({
	method: "post",
	path: PLACES_PATH,
	tags: TAGS,
	summary: "Create a place",
	request: { body: jsonBody(placeCreateSchema) },
	responses: {
		201: {
			description: "The place, created.",
			headers: z.object({
				Location: z.string().openapi({
					description: "The path of the place.",
					example: "/api/v1/places/0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a90",
				}),
			}),
			content: { "application/json": { schema: placeSchema } },
		},
		400: INVALID_BODY_RESPONSE,
		409: NAME_TAKEN_RESPONSE,
		413: TOO_LARGE_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const nearbyPlacesRoute: NearbyRoute = createRoute({
	method: "get",
	path: `${PLACES_PATH}/nearby`,
	tags: TAGS,
	summary: "Places within a geodesic distance, nearest first",
	request: { query: nearbyQuerySchema },
	responses: {
		200: jsonResponseConfig(
			"The places within the radius, each with its distance in meters.",
			nearbyPlaceListSchema,
		),
		400: INVALID_PARAMETERS_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const readPlaceRoute: ReadRoute = createRoute({
	method: "get",
	path: PLACE_PATH,
	tags: TAGS,
	summary: "Read a place",
	request: { params: placeIdParamsSchema },
	responses: {
		200: PLACE_RESPONSE,
		400: INVALID_PARAMETERS_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const updatePlaceRoute: UpdateRoute = createRoute({
	method: "patch",
	path: PLACE_PATH,
	tags: TAGS,
	summary: "Change a place",
	description:
		"Changes the members given, at least one; `description` null removes the description.",
	request: { params: placeIdParamsSchema, body: jsonBody(placePatchSchema) },
	responses: {
		200: PLACE_RESPONSE,
		400: INVALID_BODY_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		409: NAME_TAKEN_RESPONSE,
		413: TOO_LARGE_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

const deletePlaceRoute: DeleteRoute = createRoute({
	method: "delete",
	path: PLACE_PATH,
	tags: TAGS,
	summary: "Delete a place",
	request: { params: placeIdParamsSchema },
	responses: {
		204: { description: "The place is deleted." },
		400: INVALID_PARAMETERS_RESPONSE,
		404: NOT_FOUND_RESPONSE,
		500: UNEXPECTED_ERROR_RESPONSE,
	},
});

export function registerPlaceRoutes(
	app: App,
	{ placeService }: Pick<Cradle, "placeService">,
): void {
	app.openapi(
		listPlacesRoute,
		async (c: Context<ListRoute>): Promise<Response> =>
			c.json(await placeService.list(c.req.valid("query")), 200),
	);
	app.openapi(
		createPlaceRoute,
		async (c: Context<CreateRoute>): Promise<Response> => {
			const place: Place = await placeService.create(c.req.valid("json"));
			return c.json(place, 201, { Location: `${PLACES_PATH}/${place.id}` });
		},
	);
	// Registered before the routes with an id, so that the static segment wins over the parameter.
	app.openapi(
		nearbyPlacesRoute,
		async (c: Context<NearbyRoute>): Promise<Response> =>
			c.json(await placeService.nearby(c.req.valid("query")), 200),
	);
	app.openapi(
		readPlaceRoute,
		async (c: Context<ReadRoute>): Promise<Response> =>
			c.json(await placeService.get(c.req.valid("param").id), 200),
	);
	app.openapi(
		updatePlaceRoute,
		async (c: Context<UpdateRoute>): Promise<Response> =>
			c.json(
				await placeService.update(c.req.valid("param").id, c.req.valid("json")),
				200,
			),
	);
	app.openapi(
		deletePlaceRoute,
		async (c: Context<DeleteRoute>): Promise<Response> => {
			await placeService.delete(c.req.valid("param").id);
			return c.body(null, 204);
		},
	);
}
