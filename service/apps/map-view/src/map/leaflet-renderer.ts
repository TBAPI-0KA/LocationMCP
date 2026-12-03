import { applyHostStyleVariables } from "@modelcontextprotocol/ext-apps";
import * as L from "leaflet";
import { feature } from "topojson-client";
import type { Bounds } from "../geometry/search.ts";
import type {
	LatLng,
	MarkerKind,
	Popup,
	Scene,
	Shape,
} from "../scenes/scene.ts";
import {
	buttonContent,
	labelContent,
	messageContent,
	popupContent,
} from "./content.ts";
import type {
	Appearance,
	Controls,
	MapListener,
	MapRenderer,
} from "./map-renderer.ts";

/** OpenStreetMap's standard tiles, the one host the view's `csp` declares. */
const TILE_URL: string = "https://tile.openstreetmap.org/{z}/{x}/{y}.png";
const TILE_MAX_ZOOM: number = 19;
/** The page that "OpenStreetMap" in the attribution links to; the host opens it, since the sandbox may forbid navigation. */
const COPYRIGHT_URL: string = "https://www.openstreetmap.org/copyright";

const SEARCH: string = "Places near here";
const BACK: string = "Back";
const FULL_SCREEN: string = "Full screen";
const EXIT_FULL_SCREEN: string = "Exit full screen";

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
/** How the selected shape stands out: the members of its style that a selection changes. */
const SELECTED_STYLE: L.PathOptions = { color: "#f59e0b", weight: 4 };

const THEMES: readonly Appearance["theme"][] = ["light", "dark"];

/** The land outline's TopoJSON, as topojson-client types it. */
type Topology = Parameters<typeof feature>[0];

/** The selected shape's layer, and the style it takes back when another shape is selected. */
interface Selected {
	readonly layer: L.Path;
	readonly style: L.PathOptions;
}

/** Draws scenes with Leaflet over OpenStreetMap's tiles and Natural Earth's land outline. */
export class LeafletRenderer implements MapRenderer {
	private readonly element: HTMLElement = document.createElement("div");
	private readonly messages: HTMLElement = document.createElement("div");
	private readonly attribution: HTMLElement = document.createElement("div");
	private readonly fullScreen: HTMLButtonElement = buttonContent(
		document,
		FULL_SCREEN,
		(): void => {
			this.listener?.fullScreenClicked();
		},
	);
	private readonly fullScreenBar: HTMLElement = barOf(this.fullScreen);
	private readonly backBar: HTMLElement = barOf(
		buttonContent(document, BACK, (): void => {
			this.listener?.backClicked();
		}),
	);
	private readonly map: L.Map;
	// Markers are vector circles on a canvas: no marker image, and fast with many points.
	private readonly canvas: L.Canvas = L.canvas();
	private readonly scene: L.FeatureGroup = L.featureGroup();
	/** The layer of each shape of the drawn scene. */
	private readonly layers: Map<Shape, L.Path> = new Map<Shape, L.Path>();
	private selected: Selected | undefined;
	private listener: MapListener | undefined;

	public constructor() {
		this.element.className = "map";
		document.body.append(this.element);
		this.map = L.map(this.element, {
			attributionControl: false,
			worldCopyJump: true,
		}).setView([20, 0], 1);
		this.addLand();
		L.tileLayer(TILE_URL, { maxZoom: TILE_MAX_ZOOM }).addTo(this.map);
		this.scene.addTo(this.map);
		this.addMessages();
		this.addControl(this.fullScreenBar, "topleft");
		this.addControl(this.backBar, "topleft");
		this.addAttribution();
		this.map.on("click", (event: L.LeafletMouseEvent): void => {
			this.listener?.mapClicked(pointOf(event.latlng));
		});
	}

	public listen(listener: MapListener): void {
		this.listener = listener;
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
		this.layers.clear();
		this.selected = undefined;
		for (const area of scene.areas) {
			this.add(
				L.polygon(latLngs(area.boundary), {
					...AREA_STYLE,
					interactive: isInteractive(area),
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
					interactive: isInteractive(path),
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
					interactive: isInteractive(marker),
					renderer: this.canvas,
				}),
				marker,
				LABEL_PLACEMENTS.marker,
			);
		}
		this.showMessages(scene.messages);
		const bounds: L.LatLngBounds = this.scene.getBounds();
		if (bounds.isValid()) {
			this.map.fitBounds(bounds, {
				padding: FIT_PADDING,
				maxZoom: FIT_MAX_ZOOM,
			});
		}
	}

	public showMessages(messages: readonly string[]): void {
		this.messages.replaceChildren(
			...messages.map(
				(message: string): HTMLElement => messageContent(document, message),
			),
		);
		this.messages.hidden = messages.length === 0;
	}

	public showControls(controls: Controls): void {
		this.fullScreenBar.hidden = controls.displayMode === undefined;
		this.fullScreen.textContent =
			controls.displayMode === "inline" ? EXIT_FULL_SCREEN : FULL_SCREEN;
		this.backBar.hidden = !controls.back;
		this.showAttribution(controls.links);
	}

	public select(shape: Shape): void {
		if (this.selected !== undefined) {
			this.selected.layer.setStyle(this.selected.style);
		}
		const layer: L.Path | undefined = this.layers.get(shape);
		this.selected =
			layer === undefined
				? undefined
				: {
						layer,
						style: { color: layer.options.color, weight: layer.options.weight },
					};
		layer?.setStyle(SELECTED_STYLE).bringToFront();
	}

	public offerSearch(point: LatLng): void {
		L.popup()
			.setLatLng(latLng(point))
			.setContent(
				buttonContent(document, SEARCH, (): void => {
					this.map.closePopup();
					this.listener?.searchClicked(point);
				}),
			)
			.openOn(this.map);
	}

	public visibleBounds(): Bounds {
		const bounds: L.LatLngBounds = this.map.getBounds();
		return {
			south: bounds.getSouth(),
			west: bounds.getWest(),
			north: bounds.getNorth(),
			east: bounds.getEast(),
		};
	}

	public remove(): void {
		this.map.remove();
	}

	private add(layer: L.Path, shape: Shape, placement: L.TooltipOptions): void {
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
		// The click is the shape's alone, as Leaflet's popups have it; a double click still zooms the map.
		layer.on("click", (event: L.LeafletMouseEvent): void => {
			L.DomEvent.stopPropagation(event);
			this.listener?.shapeClicked(shape);
		});
		this.layers.set(shape, layer);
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
		this.addControl(this.messages, "topright");
	}

	/** The tiles' attribution, in place of Leaflet's control, which takes HTML strings alone. */
	private addAttribution(): void {
		this.attribution.className = "leaflet-control-attribution";
		this.showAttribution(false);
		this.addControl(this.attribution, "bottomright");
	}

	/**
	 * "© OpenStreetMap contributors". When the host opens links, "OpenStreetMap" is a button styled
	 * as a link, whose click goes to the listener: the document holds no external `href`.
	 */
	private showAttribution(links: boolean): void {
		this.attribution.replaceChildren(
			"© ",
			links
				? buttonContent(document, "OpenStreetMap", (): void => {
						this.listener?.linkClicked(COPYRIGHT_URL);
					})
				: "OpenStreetMap",
			" contributors",
		);
	}

	/** Shows the element in a corner of the map; its clicks and scrolls do not reach the map. */
	private addControl(element: HTMLElement, position: L.ControlPosition): void {
		const control: L.Control = new L.Control({ position });
		control.onAdd = (): HTMLElement => element;
		control.addTo(this.map);
		L.DomEvent.disableClickPropagation(element);
		L.DomEvent.disableScrollPropagation(element);
	}
}

/** A Leaflet bar that holds the button, hidden until the controls show it. */
function barOf(button: HTMLButtonElement): HTMLElement {
	const bar: HTMLElement = document.createElement("div");
	bar.className = "leaflet-bar";
	bar.hidden = true;
	bar.append(button);
	return bar;
}

/** Whether a shape answers clicks: only one with a popup or a selection does, so that a click inside any other reaches the map. */
function isInteractive(shape: {
	readonly popup?: Popup;
	readonly selection?: string;
}): boolean {
	return shape.popup !== undefined || shape.selection !== undefined;
}

function latLng(point: LatLng): L.LatLngTuple {
	return [point.latitude, point.longitude];
}

function latLngs(points: readonly LatLng[]): L.LatLngTuple[] {
	return points.map(latLng);
}

function pointOf(position: L.LatLng): LatLng {
	return { latitude: position.lat, longitude: position.lng };
}
