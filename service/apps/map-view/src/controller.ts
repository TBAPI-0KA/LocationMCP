import type { McpUiHostContext } from "@modelcontextprotocol/ext-apps";
import { z } from "zod";
import type { ToolResult, ViewHost, ViewListener } from "./host/view-host.ts";
import type { Appearance, MapRenderer } from "./map/map-renderer.ts";
import { alignLongitudes } from "./scenes/align.ts";
import { pointsResourceFor, sceneBuilderFor } from "./scenes/index.ts";
import type { Scene, SceneBuilder } from "./scenes/scene.ts";
import { messageScene } from "./scenes/scene.ts";

/** The map's height inline, unless the host fixes the container's height. */
export const INLINE_HEIGHT: number = 400;

export const CALL_FAILED: string = "The call failed.";
export const CALL_CANCELLED: string = "The call was cancelled.";
export const NO_TOOL: string =
	"The host did not name the tool, so the map draws nothing.";
export const CANNOT_DRAW: string = "The map cannot draw this result.";

/** What a job's result resource holds. */
const jobResultSchema: z.ZodType<{ points: unknown[] }> = z.object({
	points: z.array(z.unknown()),
});

export interface MapControllerDependencies {
	viewHost: ViewHost;
	mapRenderer: MapRenderer;
}

type ContentBlock = ToolResult["content"][number];

/** Draws on the map the result of the call that opened the view, for the tool the host context names. */
export class MapController implements ViewListener {
	private readonly viewHost: ViewHost;
	private readonly mapRenderer: MapRenderer;
	private context: McpUiHostContext = {};
	private toolArguments: Readonly<Record<string, unknown>> = {};

	public constructor({ viewHost, mapRenderer }: MapControllerDependencies) {
		this.viewHost = viewHost;
		this.mapRenderer = mapRenderer;
	}

	/** Connects to the host and applies its context; the call's notifications follow. */
	public async start(): Promise<void> {
		this.contextChanged(await this.viewHost.connect(this));
	}

	public toolInput(args: Readonly<Record<string, unknown>>): void {
		this.toolArguments = args;
	}

	public toolResult(result: ToolResult): void {
		const resource: string | undefined = this.pointsResourceOf(result);
		if (resource === undefined || !this.viewHost.relaysResourceReads()) {
			this.draw(this.sceneOf(result));
			return;
		}
		void this.drawWithResource(result, resource);
	}

	public toolCancelled(reason: string | undefined): void {
		this.mapRenderer.draw(
			messageScene(
				reason === undefined ? CALL_CANCELLED : `${CALL_CANCELLED} ${reason}`,
			),
		);
	}

	public contextChanged(context: McpUiHostContext): void {
		this.context = context;
		this.mapRenderer.applyAppearance(this.appearanceOf(context));
	}

	public teardown(): void {
		this.mapRenderer.remove();
	}

	private draw(scene: Scene): void {
		this.mapRenderer.draw(alignLongitudes(scene));
	}

	/** The resource that holds the points of a completed batch whose result does not carry them. */
	private pointsResourceOf(result: ToolResult): string | undefined {
		const toolName: string | undefined = this.context.toolInfo?.tool.name;
		return result.isError === true || toolName === undefined
			? undefined
			: pointsResourceFor(toolName, result.structuredContent);
	}

	/** Draws the batch with the points read through the host; when the read fails, the batch's summary and the reason. */
	private async drawWithResource(
		result: ToolResult,
		resource: string,
	): Promise<void> {
		try {
			const { points }: { points: unknown[] } = jobResultSchema.parse(
				JSON.parse(await this.viewHost.readResource(resource)),
			);
			this.draw(
				this.sceneOf({
					...result,
					structuredContent: { ...(result.structuredContent ?? {}), points },
				}),
			);
		} catch (error) {
			const summary: Scene = this.sceneOf(result);
			const reason: string =
				error instanceof Error ? error.message : String(error);
			this.draw({
				...summary,
				messages: [
					...summary.messages,
					`Reading ${resource} through the host failed: ${reason}`,
				],
			});
		}
	}

	private sceneOf(result: ToolResult): Scene {
		if (result.isError === true) {
			const text: string = result.content
				.flatMap((block: ContentBlock): string[] =>
					block.type === "text" ? [block.text] : [],
				)
				.join("\n");
			return messageScene(text === "" ? CALL_FAILED : text);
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
