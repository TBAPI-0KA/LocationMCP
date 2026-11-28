import { join } from "node:path";

export interface VersionInfo {
	commit: string;
	builtAt?: string;
}

export const DEV_VERSION: VersionInfo = { commit: "dev" };

/** Parses the one-line `<commit> <UTC ISO-8601 build time>` format. */
export function parseVersion(text: string): VersionInfo {
	const [commit, builtAt]: (string | undefined)[] = text.trim().split(/\s+/);
	if (commit === undefined || commit === "") {
		throw new Error("VERSION file is empty.");
	}
	return builtAt === undefined ? { commit } : { commit, builtAt };
}

/** Reads `VERSION` from the directory of the entry point; `dev` when there is none. */
export async function readVersion(directory: string): Promise<VersionInfo> {
	const file: Bun.BunFile = Bun.file(join(directory, "VERSION"));
	return (await file.exists()) ? parseVersion(await file.text()) : DEV_VERSION;
}
