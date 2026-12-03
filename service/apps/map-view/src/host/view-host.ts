import type {
	McpUiDisplayMode,
	McpUiHostContext,
	McpUiToolResultNotification,
} from "@modelcontextprotocol/ext-apps";

/** The result of a tool call, as the host delivers it: of the call that opened the view, or of one the view made. */
export type ToolResult = McpUiToolResultNotification["params"];

/** What the view hears from its host: the call it shows, and changes of the host context. */
export interface ViewListener {
	/** The call's complete arguments, which arrive before its result. */
	toolInput(args: Readonly<Record<string, unknown>>): void;
	toolResult(result: ToolResult): void;
	toolCancelled(reason: string | undefined): void;
	/** The host context as it stands after a change. */
	contextChanged(context: McpUiHostContext): void;
	/** The host is about to remove the view. */
	teardown(): void;
}

/** What the view uses of its host. */
export interface ViewHost {
	/** Connects to the host with the listener in place, and returns the host context. */
	connect(listener: ViewListener): Promise<McpUiHostContext>;
	/** Whether the host relays the view's reads of the server's resources; known once connected. */
	relaysResourceReads(): boolean;
	/** Whether the host relays the view's calls of the server's tools; known once connected. */
	relaysToolCalls(): boolean;
	/** Whether the host opens links for the view; known once connected. */
	opensLinks(): boolean;
	/** The text of a resource of the server, read through the host. */
	readResource(uri: string): Promise<string>;
	/** Calls a tool of the server through the host. A failed call answers with `isError`; the host's refusal rejects. */
	callTool(name: string, args: Record<string, unknown>): Promise<ToolResult>;
	/** Puts the text in the model's context, in place of what the view put there before; a refusal rejects. */
	updateModelContext(text: string): Promise<void>;
	/** Asks the host for a display mode; the host context reports the mode the host sets. */
	requestDisplayMode(mode: McpUiDisplayMode): Promise<void>;
	/** Asks the host to open the URL; the host may decline. */
	openLink(url: string): Promise<void>;
}
