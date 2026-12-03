import { applyHostStyleVariables } from "@modelcontextprotocol/ext-apps";
import * as L from "leaflet";
import { feature } from "topojson-client";
import type { LatLng, MarkerKind, Popup, Scene } from "../scenes/scene.ts";
import { labelContent, messageContent, popupContent } from "./content.ts";
import type { Appearance, MapRenderer } from "./map-renderer.ts";

/** OpenStreetMap's standard tiles, the one host the view's `csp` declares. */
const TILE_URL: string = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
const TILE_MAX_ZOOM: number = 19;
const ATTRIBUTION: string = "© OpenStreetMap contributors";

/** The element of the document that holds the land outline as TopoJSON. */
const LAND_ELEMENT_ID: string = "land";
/** The pane of the land outline, beneath the tile pane (z-index 200), so that tiles cover it wherever they load. */
const LAND_PANE: string = "land";
const LAND_PANE_Z_INDEX: string = "150";

const FIT_PADDING: L.PointTuple = [32, 32];
const FIT_MAX_ZOOM: number = 16;

const ACCENT: string = "#2563eb";
const MARKER_STYLES: Readonly<Record<MarkerKind, L.CircleMarkerOptions>> = {
	place: {
		radius: 7,
		color: "#ffffff",
		weight: 2,
		fillColor: ACCENT,
		fillOpacity: 1,
	},
	"deleted-place": { radius: 7, color: "#dc2626", weight: 3, fill: false },
	point: {
		radius: 5,
		color: "#ffffff",
		weight: 2,
		fillColor: "#111827",
		fillOpacity: 1,
	},
	origin: {
		radius: 7,
		color: "#ffffff",
		weight: 2,
		fillColor: "#ea580c",
		fillOpacity: 1,
	},
};
const PATH_STYLE: L.PolylineOptions = { color: ACCENT, weight: 3 };
/** Where a label sits: right of a marker, above the middle of a path, on the center of an area, so that it hides neither the shape nor its ends. */
const LABEL_PLACEMENTS: Readonly<
	Record<"marker" | "path" | "area", L.TooltipOptions>
> = {
	marker: { direction: "right", offset: [8, 0] },
	path: { direction: "top", offset: [0, -6] },
	area: { direction: "center", offset: [0, 0] },
};
const AREA_STYLE: L.PolylineOptions = {
	color: ACCENT,
	weight: 2,
	fillOpacity: 0.08,
};

const THEMES: readonly Appearance["theme"][] = ["light", "dark"];

/** The land outline's TopoJSON, as topojson-client types it. */
type Topology = Parameters<typeof feature>[0];

/** Draws scenes with Leaflet over OpenStreetMap's tiles and Natural Earth's land outline. */
export class LeafletRenderer implements MapRenderer {
	private readonly element: HTMLElement = document.createElement("div");
	private readonly messages: HTMLElement = document.createElement("div");
	private readonly map: L.Map;
	// Markers are vector circles on a canvas: no marker image, and fast with many points.
	private readonly canvas: L.Canvas = L.canvas();
	private readonly scene: L.FeatureGroup = L.featureGroup();

	public constructor() {
		this.element.className = "map";
		document.body.append(this.element);
		this.map = L.map(this.element, {
			attributionControl: false,
			worldCopyJump: true,
		}).setView([20, 0], 1);
		L.control.attribution({ prefix: false }).addTo(this.map);
		this.addLand();
		L.tileLayer(TILE_URL, {
			maxZoom: TILE_MAX_ZOOM,
			attribution: ATTRIBUTION,
		}).addTo(this.map);
		this.scene.addTo(this.map);
		this.addMessages();
	}

	public applyAppearance(appearance: Appearance): void {
		const root: HTMLElement = document.documentElement;
		root.classList.remove(...THEMES);
		root.classList.add(appearance.theme);
		if (appearance.styleVariables !== undefined) {
			applyHostStyleVariables(appearance.styleVariables);
		}
		this.element.style.height =
			appearance.height === undefined
				? "100vh"
				: `${String(appearance.height)}px`;
		this.map.invalidateSize();
	}

	public draw(scene: Scene): void {
		this.scene.clearLayers();
		for (const area of scene.areas) {
			this.add(
				L.polygon(latLngs(area.boundary), {
					...AREA_STYLE,
					renderer: this.canvas,
				}),
				area,
				LABEL_PLACEMENTS.area,
			);
		}
		for (const path of scene.paths) {
			this.add(
				L.polyline(latLngs(path.points), {
					...PATH_STYLE,
					renderer: this.canvas,
				}),
				path,
				LABEL_PLACEMENTS.path,
			);
		}
		for (const marker of scene.markers) {
			this.add(
				L.circleMarker(latLng(marker.position), {
					...MARKER_STYLES[marker.kind],
					renderer: this.canvas,
				}),
				marker,
				LABEL_PLACEMENTS.marker,
			);
		}
		this.messages.replaceChildren(
			...scene.messages.map(
				(message: string): HTMLElement => messageContent(document, message),
			),
		);
		this.messages.hidden = scene.messages.length === 0;
		const bounds: L.LatLngBounds = this.scene.getBounds();
		if (bounds.isValid()) {
			this.map.fitBounds(bounds, {
				padding: FIT_PADDING,
				maxZoom: FIT_MAX_ZOOM,
			});
		}
	}

	public remove(): void {
		this.map.remove();
	}

	private add(
		layer: L.Path,
		shape: { readonly label?: string; readonly popup?: Popup },
		placement: L.TooltipOptions,
	): void {
		if (shape.label !== undefined) {
			layer.bindTooltip(labelContent(document, shape.label), {
				...placement,
				permanent: true,
				className: "label",
			});
		}
		if (shape.popup !== undefined) {
			// Built on opening: a batch has thousands of popups, and few are opened.
			const popup: Popup = shape.popup;
			layer.bindPopup((): HTMLElement => popupContent(document, popup));
		}
		this.scene.addLayer(layer);
	}

	/** Natural Earth's land outline, from the document; the map's own pane gives it an SVG renderer, which the stylesheet colors. */
	private addLand(): void {
		this.map.createPane(LAND_PANE).style.zIndex = LAND_PANE_Z_INDEX;
		const topology: Topology = JSON.parse(
			document.getElementById(LAND_ELEMENT_ID)?.textContent ?? "",
		) as Topology;
		L.geoJSON(feature(topology, "land"), {
			pane: LAND_PANE,
			interactive: false,
		}).addTo(this.map);
	}

	private addMessages(): void {
		this.messages.className = "messages";
		this.messages.setAttribute("role", "status");
		this.messages.hidden = true;
		const control: L.Control = new L.Control({ position: "topright" });
		control.onAdd = (): HTMLElement => this.messages;
		control.addTo(this.map);
		L.DomEvent.disableClickPropagation(this.messages);
		L.DomEvent.disableScrollPropagation(this.messages);
	}
}

function latLng(point: LatLng): L.LatLngTuple {
	return [point.latitude, point.longitude];
}

function latLngs(points: readonly LatLng[]): L.LatLngTuple[] {
	return points.map(latLng);
}
