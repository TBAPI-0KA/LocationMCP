import "./zod-config.ts";
import type { AwilixContainer } from "awilix";
import { asClass, createContainer, InjectionMode } from "awilix";
import { MapController } from "./controller.ts";
import { AppViewHost } from "./host/app-view-host.ts";
import type { ViewHost } from "./host/view-host.ts";
import { LeafletRenderer } from "./map/leaflet-renderer.ts";
import type { MapRenderer } from "./map/map-renderer.ts";

interface Cradle {
	viewHost: ViewHost;
	mapRenderer: MapRenderer;
	mapController: MapController;
}

// The composition root: the only place that knows which implementation backs which name.
const container: AwilixContainer<Cradle> = createContainer<Cradle>({
	injectionMode: InjectionMode.PROXY,
	strict: true,
});
container.register({
	viewHost: asClass(AppViewHost).singleton(),
	mapRenderer: asClass(LeafletRenderer).singleton(),
	mapController: asClass(MapController).singleton(),
});

await container.cradle.mapController.start();
