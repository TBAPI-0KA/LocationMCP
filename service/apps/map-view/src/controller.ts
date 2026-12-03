import type { McpUiHostContext } from "@modelcontextprotocol/ext-apps";
import { z } from "zod";
import { searchCenter, searchRadius } from "./geometry/search.ts";
import type { ToolResult, ViewHost, ViewListener } from "./host/view-host.ts";
import type {
	Appearance,
	Controls,
	MapListener,
	MapRenderer,
} from "./map/map-renderer.ts";
import { alignLongitudes } from "./scenes/align.ts";
import { pointsResourceFor, sceneBuilderFor } from "./scenes/index.ts";
import { nearbyPlacesScene } from "./scenes/places.ts";
import type { LatLng, Scene, SceneBuilder, Shape } from "./scenes/scene.ts";
import { messageScene } from "./scenes/scene.ts";

/** The map's height inline, unless the host fixes the container's height. */
export const INLINE_HEIGHT: number = 400;

export const CALL_FAILED: string = "The call failed.";
export const CALL_CANCELLED: string = "The call was cancelled.";
export const NO_TOOL: string =
	"The host did not name the tool, so the map draws nothing.";
export const CANNOT_DRAW: string = "The map cannot draw this result.";

/** The tool that the map's search calls, and the most places it asks for. */
const SEARCH_TOOL: string = "find_nearby_places";
const SEARCH_LIMIT: number = 50;

/** The empty map, before the call's result arrives. */
const NOTHING: Scene = { markers: [], paths: [], areas: [], messages: [] };

/** What a job's result resource holds. */
const jobResultSchema: z.ZodType<{ points: unknown[] }> = z.object({
	points: z.array(z.unknown()),
});

export interface MapControllerDependencies {
	viewHost: ViewHost;
	mapRenderer: MapRenderer;
}

type ContentBlock = ToolResult["content"][number];

/**
 * Draws on the map the result of the call that opened the view, for the tool the host context
 * names, and answers the user's clicks with what the host offers.
 */
export class MapController implements ViewListener, MapListener {
	private readonly viewHost: ViewHost;
	private readonly mapRenderer: MapRenderer;
	private context: McpUiHostContext = {};
	private toolArguments: Readonly<Record<string, unknown>> = {};
	/** The drawing of the call that opened the view, which "Back" returns to. */
	private opening: Scene = NOTHING;
	/** The drawing on the map: the opening call's, or a search's. */
	private shown: Scene = NOTHING;
	/** Counts the drawings begun: an answer that arrives after a newer one began is not drawn. */
	private drawings: number = 0;
	/** Set by teardown, after which nothing is drawn. */
	private removed: boolean = false;

	public constructor({ viewHost, mapRenderer }: MapControllerDependencies) {
		this.viewHost = viewHost;
		this.mapRenderer = mapRenderer;
	}

	/** Listens to the map, connects to the host and applies its context; the call's notifications follow. */
	public async start(): Promise<void> {
		this.mapRenderer.listen(this);
		this.contextChanged(await this.viewHost.connect(this));
	}

	public toolInput(args: Readonly<Record<string, unknown>>): void {
		this.toolArguments = args;
	}

	public toolResult(result: ToolResult): void {
		const drawing: number = this.begin();
		const resource: string | undefined = this.pointsResourceOf(result);
		if (resource === undefined || !this.viewHost.relaysResourceReads()) {
			this.drawOpening(this.sceneOf(result));
			return;
		}
		void this.drawWithResource(result, resource, drawing);
	}

	public toolCancelled(reason: string | undefined): void {
		this.begin();
		this.drawOpening(
			messageScene(
				reason === undefined ? CALL_CANCELLED : `${CALL_CANCELLED} ${reason}`,
			),
		);
	}

	public contextChanged(context: McpUiHostContext): void {
		this.context = context;
		this.mapRenderer.applyAppearance(this.appearanceOf(context));
		this.mapRenderer.showControls(this.controls());
	}

	public teardown(): void {
		this.begin();
		this.removed = true;
		this.mapRenderer.remove();
	}

	/** Offers the search for places near the point when the host relays tool calls. */
	public mapClicked(point: LatLng): void {
		if (this.viewHost.relaysToolCalls()) {
			this.mapRenderer.offerSearch(point);
		}
	}

	public searchClicked(point: LatLng): void {
		void this.search(point);
	}

	/** Selects the shape and tells the model about it; a refused update leaves the selection as it is. */
	public shapeClicked(shape: Shape): void {
		this.mapRenderer.select(shape);
		if (shape.selection !== undefined) {
			unlessRefused(this.viewHost.updateModelContext(shape.selection));
		}
	}

	public backClicked(): void {
		this.begin();
		this.show(this.opening);
	}

	/** Requests the display mode the control offers; the map's size follows the mode the host context then reports. */
	public fullScreenClicked(): void {
		const mode: Controls["displayMode"] = this.offeredDisplayMode();
		if (mode !== undefined) {
			unlessRefused(this.viewHost.requestDisplayMode(mode));
		}
	}

	public linkClicked(url: string): void {
		unlessRefused(this.viewHost.openLink(url));
	}

	/** Draws the drawing of the call that opened the view. */
	private drawOpening(scene: Scene): void {
		this.opening = scene;
		this.show(scene);
	}

	private show(scene: Scene): void {
		if (this.removed) {
			return;
		}
		this.shown = scene;
		this.mapRenderer.draw(alignLongitudes(scene));
		this.mapRenderer.showControls(this.controls());
	}

	/**
	 * Calls `find_nearby_places` through the host with a radius that reaches the farthest corner
	 * of the visible map, and draws the answer. A failed search shows its text over the drawing; a
	 * refused one leaves the map as it was.
	 */
	private async search(point: LatLng): Promise<void> {
		const drawing: number = this.begin();
		let args: Record<string, unknown>;
		let result: ToolResult;
		try {
			const center: LatLng = searchCenter(point);
			args = {
				latitude: center.latitude,
				longitude: center.longitude,
				radius: searchRadius(point, this.mapRenderer.visibleBounds()),
				limit: SEARCH_LIMIT,
			};
			result = await this.viewHost.callTool(SEARCH_TOOL, args);
		} catch {
			return;
		}
		if (!this.current(drawing)) {
			return;
		}
		if (result.isError === true) {
			this.mapRenderer.showMessages([
				...this.shown.messages,
				errorText(result),
			]);
			return;
		}
		this.show(
			nearbyPlacesScene(args, result.structuredContent) ??
				messageScene(CANNOT_DRAW),
		);
	}

	/** The resource that holds the points of a completed batch whose result does not carry them. */
	private pointsResourceOf(result: ToolResult): string | undefined {
		const toolName: string | undefined = this.context.toolInfo?.tool.name;
		return result.isError === true || toolName === undefined
			? undefined
			: pointsResourceFor(toolName, result.structuredContent);
	}

	/**
	 * Draws the batch with the points read through the host; when the read fails, the batch's
	 * summary and the reason. The read's answer becomes the opening drawing whenever it arrives,
	 * and shows unless another drawing has taken the map meanwhile.
	 */
	private async drawWithResource(
		result: ToolResult,
		resource: string,
		drawing: number,
	): Promise<void> {
		let points: unknown[] | undefined;
		let failure: string = "";
		try {
			points = jobResultSchema.parse(
				JSON.parse(await this.viewHost.readResource(resource)),
			).points;
		} catch (error) {
			failure = error instanceof Error ? error.message : String(error);
		}
		const summary: Scene = this.sceneOf(result);
		const opening: Scene =
			points === undefined
				? {
						...summary,
						messages: [
							...summary.messages,
							`Reading ${resource} through the host failed: ${failure}`,
						],
					}
				: this.sceneOf({
						...result,
						structuredContent: { ...(result.structuredContent ?? {}), points },
					});
		const showsOpening: boolean = this.shown === this.opening;
		this.opening = opening;
		if (this.current(drawing) || showsOpening) {
			this.show(opening);
		}
	}

	/** Begins a drawing, which outdates any answer still awaited for an earlier one. */
	private begin(): number {
		this.drawings += 1;
		return this.drawings;
	}

	private current(drawing: number): boolean {
		return drawing === this.drawings;
	}

	private sceneOf(result: ToolResult): Scene {
		if (result.isError === true) {
			return messageScene(errorText(result));
		}
		const toolName: string | undefined = this.context.toolInfo?.tool.name;
		if (toolName === undefined) {
			return messageScene(NO_TOOL);
		}
		const builder: SceneBuilder | undefined = sceneBuilderFor(toolName);
		if (builder === undefined) {
			return messageScene(`The map does not draw the results of ${toolName}.`);
		}
		return (
			builder(this.toolArguments, result.structuredContent) ??
			messageScene(CANNOT_DRAW)
		);
	}

	/** The controls as the host's offers and the drawing make them: "Back" while a search's drawing shows. */
	private controls(): Controls {
		return {
			displayMode: this.offeredDisplayMode(),
			back: this.shown !== this.opening,
			links: this.viewHost.opensLinks(),
		};
	}

	/** The display mode the full-screen control requests: inline in full screen, full screen otherwise, when the host offers it. */
	private offeredDisplayMode(): Controls["displayMode"] {
		if (this.context.availableDisplayModes?.includes("fullscreen") !== true) {
			return undefined;
		}
		return this.context.displayMode === "fullscreen" ? "inline" : "fullscreen";
	}

	private appearanceOf(context: McpUiHostContext): Appearance {
		const dimensions: McpUiHostContext["containerDimensions"] =
			context.containerDimensions;
		const fixedHeight: number | undefined =
			dimensions !== undefined && "height" in dimensions
				? dimensions.height
				: undefined;
		return {
			theme: context.theme ?? "light",
			styleVariables: context.styles?.variables,
			height:
				(context.displayMode ?? "inline") === "inline"
					? (fixedHeight ?? INLINE_HEIGHT)
					: undefined,
		};
	}
}

/** The text of an error result, or a general failure when it has none. */
function errorText(result: ToolResult): string {
	const text: string = result.content
		.flatMap((block: ContentBlock): string[] =>
			block.type === "text" ? [block.text] : [],
		)
		.join("\n");
	return text === "" ? CALL_FAILED : text;
}

/** Lets a request run whose refusal leaves the map as it was. */
function unlessRefused(request: Promise<void>): void {
	request.catch((): void => undefined);
}
