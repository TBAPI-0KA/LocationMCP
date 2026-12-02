import { describe, expect, test } from "bun:test";
import type { Place } from "@location-mcp/contracts";
import type {
	McpUiHostContext,
	McpUiStyles,
} from "@modelcontextprotocol/ext-apps";
import {
	CALL_CANCELLED,
	CALL_FAILED,
	CANNOT_DRAW,
	INLINE_HEIGHT,
	MapController,
	NO_TOOL,
} from "../../src/controller.ts";
import type {
	ToolResult,
	ViewHost,
	ViewListener,
} from "../../src/host/view-host.ts";
import type { Appearance, MapRenderer } from "../../src/map/map-renderer.ts";
import type { Marker, Scene } from "../../src/scenes/scene.ts";
import { messageScene } from "../../src/scenes/scene.ts";

const LOUVRE: Place = {
	id: "0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91",
	name: "Louvre",
	latitude: 48.8606,
	longitude: 2.3376,
	height: 35,
	tags: ["museum"],
	createdAt: "2026-03-14T09:27:00.000Z",
	updatedAt: "2026-03-14T09:27:00.000Z",
};

/** A host that connects at once with its context, keeping the listener it is given. */
class FakeHost implements ViewHost {
	public listener: ViewListener | undefined;
	private readonly context: McpUiHostContext;

	public constructor(context: McpUiHostContext) {
		this.context = context;
	}

	public connect(listener: ViewListener): Promise<McpUiHostContext> {
		this.listener = listener;
		return Promise.resolve(this.context);
	}
}

/** A renderer that records what it is asked to do. */
class RecordingRenderer implements MapRenderer {
	public readonly appearances: Appearance[] = [];
	public readonly scenes: Scene[] = [];
	public removed: boolean = false;

	public applyAppearance(appearance: Appearance): void {
		this.appearances.push(appearance);
	}

	public draw(scene: Scene): void {
		this.scenes.push(scene);
	}

	public remove(): void {
		this.removed = true;
	}
}

interface Started {
	listener: ViewListener;
	renderer: RecordingRenderer;
}

function contextFor(toolName: string): McpUiHostContext {
	return {
		toolInfo: { tool: { name: toolName, inputSchema: { type: "object" } } },
	};
}

function result(structuredContent: Record<string, unknown>): ToolResult {
	return {
		content: [{ type: "text", text: JSON.stringify(structuredContent) }],
		structuredContent,
	};
}

async function started(context: McpUiHostContext): Promise<Started> {
	const host: FakeHost = new FakeHost(context);
	const renderer: RecordingRenderer = new RecordingRenderer();
	await new MapController({ viewHost: host, mapRenderer: renderer }).start();
	if (host.listener === undefined) {
		throw new Error("The controller did not connect.");
	}
	return { listener: host.listener, renderer };
}

function labels(scene: Scene | undefined): (string | undefined)[] {
	return (scene?.markers ?? []).map(
		(marker: Marker): string | undefined => marker.label,
	);
}

describe("MapController", () => {
	test("draws the result for the tool the host context names", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolInput({ limit: 50 });
		listener.toolResult(result({ items: [LOUVRE] }));
		expect(renderer.scenes).toHaveLength(1);
		expect(labels(renderer.scenes[0])).toEqual(["Louvre"]);
	});

	test("draws from the call's arguments", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("find_nearby_places"),
		);
		listener.toolInput({ latitude: 48.8566, longitude: 2.3522, radius: 5000 });
		listener.toolResult(result({ items: [{ place: LOUVRE, distance: 1234 }] }));
		expect(renderer.scenes[0]?.areas).toHaveLength(1);
		expect(labels(renderer.scenes[0])).toEqual([undefined, "Louvre"]);
	});

	test("draws places on both sides of the antimeridian next to each other", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolInput({});
		listener.toolResult(
			result({
				items: [
					{ ...LOUVRE, name: "Taveuni East", longitude: -179.5 },
					{ ...LOUVRE, name: "Taveuni West", longitude: 179.5 },
				],
			}),
		);
		expect(
			(renderer.scenes[0]?.markers ?? []).map(
				(marker: Marker): number => marker.position.longitude,
			),
		).toEqual([180.5, 179.5]);
	});

	test("shows the text of an error result and draws nothing", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("find_nearby_places"),
		);
		listener.toolResult({
			content: [{ type: "text", text: "radius: must be more than 0" }],
			isError: true,
		});
		listener.toolResult({ content: [], isError: true });
		expect(renderer.scenes).toEqual([
			messageScene("radius: must be more than 0"),
			messageScene(CALL_FAILED),
		]);
	});

	test("says that the call was cancelled and draws nothing", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolCancelled(undefined);
		listener.toolCancelled("user action");
		expect(renderer.scenes).toEqual([
			messageScene(CALL_CANCELLED),
			messageScene(`${CALL_CANCELLED} user action`),
		]);
	});

	test("says why it draws nothing for an unknown tool, no tool or content it cannot draw", async () => {
		const unknown: Started = await started(contextFor("measure_distance"));
		unknown.listener.toolResult(result({ distance: 1 }));
		const unnamed: Started = await started({});
		unnamed.listener.toolResult(result({ items: [LOUVRE] }));
		const unreadable: Started = await started(contextFor("create_place"));
		unreadable.listener.toolResult(result({ name: "Louvre" }));
		expect([
			...unknown.renderer.scenes,
			...unnamed.renderer.scenes,
			...unreadable.renderer.scenes,
		]).toEqual([
			messageScene("The map does not draw the results of measure_distance."),
			messageScene(NO_TOOL),
			messageScene(CANNOT_DRAW),
		]);
	});

	test("applies the host's theme, style variables and container at connection", async () => {
		const inline: Started = await started(contextFor("list_places"));
		const fixed: Started = await started({
			theme: "dark",
			displayMode: "inline",
			containerDimensions: { height: 600, maxWidth: 800 },
		});
		const fullscreen: Started = await started({
			displayMode: "fullscreen",
			containerDimensions: { height: 900, width: 1200 },
		});
		expect(inline.renderer.appearances).toEqual([
			{ theme: "light", styleVariables: undefined, height: INLINE_HEIGHT },
		]);
		expect(fixed.renderer.appearances).toEqual([
			{ theme: "dark", styleVariables: undefined, height: 600 },
		]);
		expect(fullscreen.renderer.appearances).toEqual([
			{ theme: "light", styleVariables: undefined, height: undefined },
		]);
	});

	test("applies a change of the host context without a redraw", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		// The host sends the variables it has; the type lists every key.
		const variables: McpUiStyles = {
			"--color-background-primary": "#111111",
		} as McpUiStyles;
		listener.contextChanged({
			...contextFor("list_places"),
			theme: "dark",
			styles: { variables },
		});
		expect(renderer.appearances.at(-1)).toEqual({
			theme: "dark",
			styleVariables: variables,
			height: INLINE_HEIGHT,
		});
		expect(renderer.scenes).toHaveLength(1);
	});

	test("removes the map on teardown", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.teardown();
		expect(renderer.removed).toBe(true);
	});
});
