import type {
	McpUiHostContext,
	McpUiToolResultNotification,
} from "@modelcontextprotocol/ext-apps";

/** The result of the call that opened the view, as the host delivers it. */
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
	/** The text of a resource of the server, read through the host. */
	readResource(uri: string): Promise<string>;
}
