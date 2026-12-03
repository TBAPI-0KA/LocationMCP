import { describe, expect, test } from "bun:test";
import type { Place } from "@location-mcp/contracts";
import type {
	McpUiDisplayMode,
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
import type { Bounds } from "../../src/geometry/search.ts";
import { searchRadius } from "../../src/geometry/search.ts";
import type {
	ToolResult,
	ViewHost,
	ViewListener,
} from "../../src/host/view-host.ts";
import type {
	Appearance,
	Controls,
	MapListener,
	MapRenderer,
} from "../../src/map/map-renderer.ts";
import { MORE_PLACES } from "../../src/scenes/places.ts";
import type { LatLng, Marker, Scene, Shape } from "../../src/scenes/scene.ts";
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

/** The visible part of the map, around the Louvre, and a point clicked on it. */
const VIEW: Bounds = { south: 48.84, west: 2.3, north: 48.88, east: 2.38 };
const CLICKED: LatLng = { latitude: 48.85, longitude: 2.31 };

const COPYRIGHT: string = "https://www.openstreetmap.org/copyright";

/** A tool call that the host relayed. */
interface ToolCall {
	readonly name: string;
	readonly args: Record<string, unknown>;
}

/** What the host announces besides resource reads; it relays tool calls and opens links unless told otherwise. */
interface Offers {
	readonly toolCalls?: boolean;
	readonly links?: boolean;
}

/** A request the fake host holds until the test releases it. */
interface HeldRequest {
	readonly answer: Promise<unknown>;
	release(): void;
}

/** A host that connects at once with its context, keeping the listener it is given and the requests it gets. */
class FakeHost implements ViewHost {
	public listener: ViewListener | undefined;
	public relays: boolean = true;
	public readonly reads: string[] = [];
	public readonly calls: ToolCall[] = [];
	public readonly updates: string[] = [];
	public readonly modes: McpUiDisplayMode[] = [];
	public readonly opened: string[] = [];
	/** What a resource read answers with; an error rejects. */
	public resource: string | Error = "";
	/** What a tool call answers with; an error rejects, as the host's refusal does. */
	public answer: ToolResult | Error = { content: [] };
	public refusesUpdates: boolean = false;
	/** While set, tool calls and resource reads wait for the test to release them, in any order. */
	public holding: boolean = false;
	public readonly held: HeldRequest[] = [];
	/** The answer to the last request. */
	public lastRequest: Promise<unknown> = Promise.resolve();
	private readonly context: McpUiHostContext;
	private readonly offers: Offers;

	public constructor(context: McpUiHostContext, offers: Offers) {
		this.context = context;
		this.offers = offers;
	}

	public relaysResourceReads(): boolean {
		return this.relays;
	}

	public relaysToolCalls(): boolean {
		return this.offers.toolCalls ?? true;
	}

	public opensLinks(): boolean {
		return this.offers.links ?? true;
	}

	public readResource(uri: string): Promise<string> {
		this.reads.push(uri);
		const resource: string | Error = this.resource;
		return this.maybeHeld(
			(): Promise<string> =>
				resource instanceof Error
					? Promise.reject(resource)
					: Promise.resolve(resource),
		);
	}

	public callTool(
		name: string,
		args: Record<string, unknown>,
	): Promise<ToolResult> {
		this.calls.push({ name, args });
		const answer: ToolResult | Error = this.answer;
		return this.answered(
			this.maybeHeld(
				(): Promise<ToolResult> =>
					answer instanceof Error
						? Promise.reject(answer)
						: Promise.resolve(answer),
			),
		);
	}

	public updateModelContext(text: string): Promise<void> {
		this.updates.push(text);
		return this.answered(
			this.refusesUpdates
				? Promise.reject(new Error("The host refused the update."))
				: Promise.resolve(),
		);
	}

	public requestDisplayMode(mode: McpUiDisplayMode): Promise<void> {
		this.modes.push(mode);
		return this.answered(Promise.resolve());
	}

	public openLink(url: string): Promise<void> {
		this.opened.push(url);
		return this.answered(Promise.resolve());
	}

	public connect(listener: ViewListener): Promise<McpUiHostContext> {
		this.listener = listener;
		return Promise.resolve(this.context);
	}

	/** The answer as it is, or, while holding, a promise that settles with it once the test releases it. */
	private maybeHeld<T>(answer: () => Promise<T>): Promise<T> {
		if (!this.holding) {
			return answer();
		}
		let settle: () => void = (): void => undefined;
		const held: Promise<T> = new Promise<T>(
			(
				resolve: (value: T) => void,
				reject: (reason: unknown) => void,
			): void => {
				settle = (): void => {
					answer().then(resolve, reject);
				};
			},
		);
		this.held.push({
			answer: held,
			release: (): void => {
				settle();
			},
		});
		return held;
	}

	private answered<T>(answer: Promise<T>): Promise<T> {
		this.lastRequest = answer;
		return answer;
	}
}

/** A renderer that records what it is asked to do, showing VIEW of the map. */
class RecordingRenderer implements MapRenderer {
	public listener: MapListener | undefined;
	public readonly appearances: Appearance[] = [];
	public readonly scenes: Scene[] = [];
	public readonly messages: (readonly string[])[] = [];
	public readonly controls: Controls[] = [];
	public readonly selections: Shape[] = [];
	public readonly offers: LatLng[] = [];
	public removed: boolean = false;

	public listen(listener: MapListener): void {
		this.listener = listener;
	}

	public applyAppearance(appearance: Appearance): void {
		this.appearances.push(appearance);
	}

	public draw(scene: Scene): void {
		this.scenes.push(scene);
	}

	public showMessages(messages: readonly string[]): void {
		this.messages.push(messages);
	}

	public showControls(controls: Controls): void {
		this.controls.push(controls);
	}

	public select(shape: Shape): void {
		this.selections.push(shape);
	}

	public offerSearch(point: LatLng): void {
		this.offers.push(point);
	}

	public visibleBounds(): Bounds {
		return VIEW;
	}

	public remove(): void {
		this.removed = true;
	}
}

interface Started {
	host: FakeHost;
	listener: ViewListener;
	/** The controller as the map's listener, through which the test clicks. */
	map: MapListener;
	renderer: RecordingRenderer;
}

function contextFor(toolName: string): McpUiHostContext {
	return {
		toolInfo: { tool: { name: toolName, inputSchema: { type: "object" } } },
	};
}

/** A host that offers full screen and shows the view inline. */
const FULL_SCREEN_HOST: McpUiHostContext = {
	...contextFor("list_places"),
	availableDisplayModes: ["inline", "fullscreen"],
	displayMode: "inline",
};

function result(structuredContent: Record<string, unknown>): ToolResult {
	return {
		content: [{ type: "text", text: JSON.stringify(structuredContent) }],
		structuredContent,
	};
}

async function started(
	context: McpUiHostContext,
	offers: Offers = {},
): Promise<Started> {
	const host: FakeHost = new FakeHost(context, offers);
	const renderer: RecordingRenderer = new RecordingRenderer();
	await new MapController({ viewHost: host, mapRenderer: renderer }).start();
	if (host.listener === undefined || renderer.listener === undefined) {
		throw new Error("The controller did not connect.");
	}
	return { host, listener: host.listener, map: renderer.listener, renderer };
}

/** Waits, up to a deadline, for the condition to hold. */
async function until(condition: () => boolean, failure: string): Promise<void> {
	const deadline: number = Date.now() + 2000;
	while (!condition()) {
		if (Date.now() > deadline) {
			throw new Error(failure);
		}
		await Bun.sleep(1);
	}
}

/** Waits, up to a deadline, for the renderer to have drawn. */
async function drawn(renderer: RecordingRenderer): Promise<Scene> {
	await until(
		(): boolean => renderer.scenes.length > 0,
		"The controller drew nothing.",
	);
	return renderer.scenes[0] ?? messageScene("");
}

/** Waits for the answer to a request to settle; the controller's handlers, attached first, have run by then. */
async function settled(answer: Promise<unknown>): Promise<void> {
	await answer.then(
		(): undefined => undefined,
		(): undefined => undefined,
	);
}

/** A shape that the controller drew; the test fails without it. */
function drawnShape<T extends Shape>(shape: T | undefined): T {
	if (shape === undefined) {
		throw new Error("The controller drew no such shape.");
	}
	return shape;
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

	test("offers the search at a point clicked outside the shapes only when the host relays tool calls", async () => {
		const relaying: Started = await started(contextFor("list_places"));
		relaying.map.mapClicked(CLICKED);
		const silent: Started = await started(contextFor("list_places"), {
			toolCalls: false,
		});
		silent.map.mapClicked(CLICKED);
		expect(relaying.renderer.offers).toEqual([CLICKED]);
		expect(silent.renderer.offers).toEqual([]);
	});

	test("searches around the point with the radius of the visible map, and draws the places found", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.answer = result({ items: [{ place: LOUVRE, distance: 1234 }] });
		map.searchClicked(CLICKED);
		await until(
			(): boolean => renderer.scenes.length === 2,
			"The controller drew no search.",
		);
		expect(host.calls).toEqual([
			{
				name: "find_nearby_places",
				args: {
					latitude: 48.85,
					longitude: 2.31,
					radius: searchRadius(CLICKED, VIEW),
					limit: 50,
				},
			},
		]);
		const search: Scene | undefined = renderer.scenes[1];
		expect(
			search?.markers.map((marker: Marker): LatLng => marker.position),
		).toEqual([CLICKED, { latitude: 48.8606, longitude: 2.3376 }]);
		expect(search?.areas).toHaveLength(1);
		expect(renderer.controls.at(-1)?.back).toBe(true);
	});

	test("draws only the latest of two searches, whichever answers first", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.holding = true;
		host.answer = result({
			items: [{ place: { ...LOUVRE, name: "First" }, distance: 1 }],
		});
		map.searchClicked(CLICKED);
		host.answer = result({
			items: [{ place: { ...LOUVRE, name: "Second" }, distance: 1 }],
		});
		map.searchClicked(CLICKED);
		const [first, second]: HeldRequest[] = host.held;
		second?.release();
		await settled(second?.answer ?? Promise.resolve());
		first?.release();
		await settled(first?.answer ?? Promise.resolve());
		expect(renderer.scenes).toHaveLength(2);
		expect(labels(renderer.scenes[1])).toContain("Second");
	});

	test("keeps a batch read that answers after a search began as the drawing Back returns to", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("convert_file"),
		);
		host.holding = true;
		host.resource = JSON.stringify({ points: batchPoints(1000) });
		listener.toolInput({ path: "samples/grid-1000.csv", to: "ecef" });
		listener.toolResult(result({ job: JOB }));
		host.answer = result({ items: [{ place: LOUVRE, distance: 1 }] });
		map.searchClicked(CLICKED);
		const [read, search]: HeldRequest[] = host.held;
		search?.release();
		await settled(search?.answer ?? Promise.resolve());
		read?.release();
		await settled(read?.answer ?? Promise.resolve());
		expect(renderer.scenes).toHaveLength(1);
		expect(labels(renderer.scenes[0])).toContain("Louvre");
		map.backClicked();
		expect(renderer.scenes.at(-1)?.markers).toHaveLength(1000);
	});

	test("draws nothing after teardown, whatever answers later", async () => {
		const { host, listener, renderer }: Started = await started(
			contextFor("convert_file"),
		);
		host.holding = true;
		host.resource = JSON.stringify({ points: batchPoints(1000) });
		listener.toolInput({ path: "samples/grid-1000.csv", to: "ecef" });
		listener.toolResult(result({ job: JOB }));
		listener.teardown();
		const [read]: HeldRequest[] = host.held;
		read?.release();
		await settled(read?.answer ?? Promise.resolve());
		expect(renderer.removed).toBe(true);
		expect(renderer.scenes).toEqual([]);
	});

	test("searches around a point beyond the antimeridian with its longitude in the tools' range", async () => {
		const { host, map }: Started = await started(contextFor("list_places"));
		host.answer = result({ items: [] });
		map.searchClicked({ latitude: -17, longitude: 181.5 });
		await settled(host.lastRequest);
		expect(host.calls[0]?.args["latitude"]).toBe(-17);
		expect(host.calls[0]?.args["longitude"]).toBe(-178.5);
	});

	test("goes back to the drawing of the call that opened the view, also after a second search", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.answer = result({ items: [] });
		map.searchClicked(CLICKED);
		await until(
			(): boolean => renderer.scenes.length === 2,
			"The controller drew no search.",
		);
		map.searchClicked(CLICKED);
		await until(
			(): boolean => renderer.scenes.length === 3,
			"The controller drew no second search.",
		);
		map.backClicked();
		expect(renderer.scenes).toHaveLength(4);
		expect(renderer.scenes[3]).toEqual(renderer.scenes[0]);
		expect(
			renderer.controls.map((controls: Controls): boolean => controls.back),
		).toEqual([false, false, true, true, false]);
	});

	test("shows the text of a failed search over the drawing it keeps", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE], nextCursor: "b3BhcXVl" }));
		host.answer = {
			content: [{ type: "text", text: "radius: must be at most 21000000" }],
			isError: true,
		};
		map.searchClicked(CLICKED);
		await until(
			(): boolean => renderer.messages.length > 0,
			"The controller showed no message.",
		);
		expect(renderer.messages).toEqual([
			[MORE_PLACES, "radius: must be at most 21000000"],
		]);
		expect(renderer.scenes).toHaveLength(1);
		expect(renderer.controls.at(-1)?.back).toBe(false);
	});

	test("says that it cannot draw a search's answer without the places' distances, and leads back", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.answer = result({ items: [{ place: LOUVRE }] });
		map.searchClicked(CLICKED);
		await until(
			(): boolean => renderer.scenes.length === 2,
			"The controller drew no search.",
		);
		expect(renderer.scenes[1]).toEqual(messageScene(CANNOT_DRAW));
		expect(renderer.controls.at(-1)?.back).toBe(true);
	});

	test("leaves the map as it was when the host refuses the search", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.answer = new Error("The user declined the call.");
		map.searchClicked(CLICKED);
		await settled(host.lastRequest);
		expect(host.calls).toHaveLength(1);
		expect(renderer.scenes).toHaveLength(1);
		expect(renderer.messages).toEqual([]);
	});

	test("selects a clicked place and tells the model its name, id and coordinates", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		const marker: Marker = drawnShape(renderer.scenes[0]?.markers[0]);
		map.shapeClicked(marker);
		expect(renderer.selections).toEqual([marker]);
		expect(host.updates).toEqual([
			"Selected on the map: the place Louvre (id 0197f3a2-6c1e-7b52-9d4a-3f8e2b1c7a91), latitude 48.860600, longitude 2.337600.",
		]);
	});

	test("tells the model of each selection in turn: a point, then a measurement", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("measure_distance"),
		);
		listener.toolInput({
			from: { latitude: 48.8566, longitude: 2.3522 },
			to: { latitude: 48.8606, longitude: 2.3376 },
		});
		listener.toolResult(result({ distance: 1171.25, method: "haversine" }));
		const point: Marker = drawnShape(renderer.scenes[0]?.markers[0]);
		map.shapeClicked(point);
		map.shapeClicked(drawnShape(renderer.scenes[0]?.paths[0]));
		expect(renderer.selections).toHaveLength(2);
		expect(host.updates).toEqual([
			"Selected on the map: the point at latitude 48.856600, longitude 2.352200.",
			"Selected on the map: the distance of 1.171 km (haversine) from latitude 48.856600, longitude 2.352200 to latitude 48.860600, longitude 2.337600.",
		]);
	});

	test("keeps the selection and shows no error when the host refuses the update", async () => {
		const { host, listener, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		listener.toolResult(result({ items: [LOUVRE] }));
		host.refusesUpdates = true;
		const marker: Marker = drawnShape(renderer.scenes[0]?.markers[0]);
		map.shapeClicked(marker);
		await settled(host.lastRequest);
		expect(host.updates).toHaveLength(1);
		expect(renderer.selections).toEqual([marker]);
		expect(renderer.scenes).toHaveLength(1);
		expect(renderer.messages).toEqual([]);
	});

	test("requests full screen inline and inline in full screen, sized by the context's display mode", async () => {
		const { host, listener, map, renderer }: Started =
			await started(FULL_SCREEN_HOST);
		expect(renderer.controls.at(-1)?.displayMode).toBe("fullscreen");
		map.fullScreenClicked();
		await settled(host.lastRequest);
		expect(renderer.appearances.at(-1)?.height).toBe(INLINE_HEIGHT);
		listener.contextChanged({ ...FULL_SCREEN_HOST, displayMode: "fullscreen" });
		expect(renderer.appearances.at(-1)?.height).toBeUndefined();
		expect(renderer.controls.at(-1)?.displayMode).toBe("inline");
		map.fullScreenClicked();
		expect(host.modes).toEqual(["fullscreen", "inline"]);
	});

	test("offers no full screen to a host that offers only inline or names no modes", async () => {
		const inlineOnly: Started = await started({
			...contextFor("list_places"),
			availableDisplayModes: ["inline"],
		});
		const unnamed: Started = await started(contextFor("list_places"));
		inlineOnly.map.fullScreenClicked();
		expect(inlineOnly.renderer.controls.at(-1)?.displayMode).toBeUndefined();
		expect(unnamed.renderer.controls.at(-1)?.displayMode).toBeUndefined();
		expect(inlineOnly.host.modes).toEqual([]);
	});

	test("links the attribution when the host opens links, and opens the link through the host", async () => {
		const { host, map, renderer }: Started = await started(
			contextFor("list_places"),
		);
		expect(renderer.controls.at(-1)?.links).toBe(true);
		map.linkClicked(COPYRIGHT);
		expect(host.opened).toEqual([COPYRIGHT]);
	});

	test("keeps the attribution plain text when the host does not open links", async () => {
		const { renderer }: Started = await started(contextFor("list_places"), {
			links: false,
		});
		expect(renderer.controls).toEqual([
			{ displayMode: undefined, back: false, links: false },
		]);
	});
});
