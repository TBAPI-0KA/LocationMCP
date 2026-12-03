import type { ReadResourceResult } from "@modelcontextprotocol/client";
import {
	App,
	type McpUiDisplayMode,
	type McpUiHostContext,
	type McpUiResourceTeardownResult,
	type McpUiToolCancelledNotification,
	type McpUiToolInputNotification,
} from "@modelcontextprotocol/ext-apps";
import type { ToolResult, ViewHost, ViewListener } from "./view-host.ts";

/** The view's side of MCP Apps, over the SDK's `App`. */
export class AppViewHost implements ViewHost {
	// The view declares the display modes it can be shown in; autoResize reports the view's size
	// changes to the host.
	private readonly app: App = new App(
		{ name: "location-mcp-map", version: "0.0.0" },
		{ availableDisplayModes: ["inline", "fullscreen"] },
		{ autoResize: true },
	);

	public async connect(listener: ViewListener): Promise<McpUiHostContext> {
		// Before the handshake: the host may send the call's notifications as soon as it completes.
		this.app.addEventListener(
			"toolinput",
			(params: McpUiToolInputNotification["params"]): void => {
				listener.toolInput(params.arguments ?? {});
			},
		);
		this.app.addEventListener("toolresult", (result: ToolResult): void => {
			listener.toolResult(result);
		});
		this.app.addEventListener(
			"toolcancelled",
			(params: McpUiToolCancelledNotification["params"]): void => {
				listener.toolCancelled(params.reason);
			},
		);
		// The SDK merges each partial change into the context it keeps.
		this.app.addEventListener("hostcontextchanged", (): void => {
			listener.contextChanged(this.context());
		});
		this.app.onteardown = (): McpUiResourceTeardownResult => {
			listener.teardown();
			return {};
		};
		await this.app.connect();
		return this.context();
	}

	public relaysResourceReads(): boolean {
		return this.app.getHostCapabilities()?.serverResources !== undefined;
	}

	public relaysToolCalls(): boolean {
		return this.app.getHostCapabilities()?.serverTools !== undefined;
	}

	public opensLinks(): boolean {
		return this.app.getHostCapabilities()?.openLinks !== undefined;
	}

	public async readResource(uri: string): Promise<string> {
		const { contents }: ReadResourceResult = await this.app.readServerResource({
			uri,
		});
		for (const content of contents) {
			if ("text" in content) {
				return content.text;
			}
		}
		throw new Error(`${uri} has no text content.`);
	}

	public async callTool(
		name: string,
		args: Record<string, unknown>,
	): Promise<ToolResult> {
		return await this.app.callServerTool({ name, arguments: args });
	}

	public async updateModelContext(text: string): Promise<void> {
		await this.app.updateModelContext({ content: [{ type: "text", text }] });
	}

	public async requestDisplayMode(mode: McpUiDisplayMode): Promise<void> {
		await this.app.requestDisplayMode({ mode });
	}

	public async openLink(url: string): Promise<void> {
		await this.app.openLink({ url });
	}

	private context(): McpUiHostContext {
		return this.app.getHostContext() ?? {};
	}
}
