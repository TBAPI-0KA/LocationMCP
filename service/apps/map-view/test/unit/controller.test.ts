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
	public relays: boolean = true;
	public readonly reads: string[] = [];
	/** What a resource read answers with; an error rejects. */
	public resource: string | Error = "";
	private readonly context: McpUiHostContext;

	public constructor(context: McpUiHostContext) {
		this.context = context;
	}

	public relaysResourceReads(): boolean {
		return this.relays;
	}

	public readResource(uri: string): Promise<string> {
		this.reads.push(uri);
		return this.resource instanceof Error
			? Promise.reject(this.resource)
			: Promise.resolve(this.resource);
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
	host: FakeHost;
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
	return { host, listener: host.listener, renderer };
}

/** Waits, up to a deadline, for the renderer to have drawn. */
async function drawn(renderer: RecordingRenderer): Promise<Scene> {
	const deadline: number = Date.now() + 2000;
	while (renderer.scenes.length === 0) {
		if (Date.now() > deadline) {
			throw new Error("The controller drew nothing.");
		}
		await Bun.sleep(1);
	}
	return renderer.scenes[0] ?? messageScene("");
}

const JOB: Record<string, unknown> = {
	id: "job-1",
	status: "completed",
	from: "llh",
	to: "ecef",
	total: 1000,
	processed: 1000,
};

function batchPoints(count: number): Record<string, number>[] {
	return Array.from({ length: count }, (_: unknown, index: number) => ({
		x: 6378137 + index,
		y: 0,
		z: 0,
	}));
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
		const unknown: Started = await started(contextFor("describe_place"));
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
			messageScene("The map does not draw the results of describe_place."),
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

	test("reads the points of a large batch through the host and draws them", async () => {
		const { host, listener, renderer }: Started = await started(
			contextFor("convert_file"),
		);
		host.resource = JSON.stringify({ points: batchPoints(1000) });
		listener.toolInput({ path: "samples/grid-1000.csv", to: "ecef" });
		listener.toolResult(result({ job: JOB }));
		const scene: Scene = await drawn(renderer);
		expect(host.reads).toEqual(["location://jobs/job-1/result"]);
		expect(scene.markers).toHaveLength(1000);
		expect(scene.messages).toEqual([]);
	});

	test("does not read when the batch's content carries its points", async () => {
		const { host, listener, renderer }: Started = await started(
			contextFor("convert_points"),
		);
		listener.toolInput({
			from: "llh",
			to: "ecef",
			points: [{ latitude: 0, longitude: 0, height: 0 }],
		});
		listener.toolResult(
			result({ job: { ...JOB, total: 1 }, points: batchPoints(1) }),
		);
		expect(host.reads).toEqual([]);
		expect(renderer.scenes[0]?.markers).toHaveLength(1);
	});

	test("names the resource, the job and its count when the host does not relay reads", async () => {
		const { host, listener, renderer }: Started = await started(
			contextFor("convert_file"),
		);
		host.relays = false;
		listener.toolResult(result({ job: JOB }));
		expect(host.reads).toEqual([]);
		expect(renderer.scenes).toHaveLength(1);
		expect(renderer.scenes[0]?.markers).toEqual([]);
		expect(renderer.scenes[0]?.messages[0]).toContain(
			"The 1000 points of job job-1 are at location://jobs/job-1/result",
		);
	});

	test("keeps the summary and gives the reason when the read fails or its content is not a point list", async () => {
		const failing: Started = await started(contextFor("convert_file"));
		failing.host.resource = new Error("host refused");
		failing.listener.toolResult(result({ job: JOB }));
		const refused: Scene = await drawn(failing.renderer);
		const malformed: Started = await started(contextFor("convert_file"));
		malformed.host.resource = "{}";
		malformed.listener.toolResult(result({ job: JOB }));
		const unreadable: Scene = await drawn(malformed.renderer);
		expect(refused.markers).toEqual([]);
		expect(refused.messages[0]).toContain("location://jobs/job-1/result");
		expect(refused.messages[1]).toBe(
			"Reading location://jobs/job-1/result through the host failed: host refused",
		);
		expect(unreadable.markers).toEqual([]);
		expect(unreadable.messages[1]).toContain(
			"Reading location://jobs/job-1/result through the host failed",
		);
	});

	test("removes the map on teardown", async () => {
		const { listener, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.teardown();
		expect(renderer.removed).toBe(true);
	});
});
