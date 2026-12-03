import { mkdir, readdir } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import type {
	BuildArtifact,
	BuildMetafile,
	BuildOutput,
	BunPlugin,
	OnLoadArgs,
	OnLoadResult,
	OnResolveArgs,
	OnResolveResult,
	PluginBuilder,
} from "bun";

// Builds the map view into one self-contained document, artifacts/map-view/map.html, which the
// MCP server embeds: the script, the styles and the land outline inline, and the license notices
// of what it bundles in a comment.

const APP_DIR: string = import.meta.dir;
const OUTPUT: string = join(
	APP_DIR,
	"..",
	"..",
	"..",
	"artifacts",
	"map-view",
	"map.html",
);
/** The one host the document may reference besides data: URLs, as the view's csp declares it. */
const TILE_HOST: string = "https://tile.openstreetmap.org/";
const MAX_BYTES: number = 1024 * 1024;
const LAND: string = Bun.resolveSync("world-atlas/land-110m.json", APP_DIR);
const NATURAL_EARTH: string =
	"Natural Earth: the land outline is Natural Earth's 1:110m land, through world-atlas, and is in the public domain.";

/** The src and href attributes with a literal value, in the markup or in the script's strings. */
const ATTRIBUTE_REFERENCE: RegExp = /\b(?:src|href)\s*=\s*(["'])(.*?)\1/gis;
/**
 * CSS url() references: quoted, or holding a character of a URL, unlike a call of a url() method
 * in the script; lowercase, unlike the script's URL constructor.
 */
const URL_REFERENCE: RegExp =
	/\burl\(\s*(?:(["'])(.*?)\1|([^\s"')]*[:/.#][^\s"')]*))\s*\)/gs;

/**
 * Leaflet's default attribution prefix links to leafletjs.com. The view sets its own prefix, so
 * the build drops the default, the one external link the document would otherwise hold.
 */
const leafletPrefix: BunPlugin = {
	name: "leaflet-prefix",
	setup(build: PluginBuilder): void {
		build.onLoad(
			{ filter: /[\\/]leaflet[\\/]dist[\\/]leaflet-src\.js$/ },
			async ({ path }: OnLoadArgs): Promise<OnLoadResult> => {
				const source: string = await Bun.file(path).text();
				const patched: string = source.replace(
					/prefix: '<a href="https:\/\/leafletjs\.com".*$/m,
					"prefix: false",
				);
				if (patched === source) {
					throw new Error(`No attribution prefix found in ${path}.`);
				}
				return { contents: patched, loader: "js" };
			},
		);
	},
};

/** PNG files as data URLs: Bun's CSS bundler would leave the file paths of Leaflet's control images. */
const pngAsDataUrl: BunPlugin = {
	name: "png-as-data-url",
	setup(build: PluginBuilder): void {
		build.onResolve(
			{ filter: /\.png$/ },
			async ({ path, resolveDir }: OnResolveArgs): Promise<OnResolveResult> => {
				const bytes: Uint8Array = await Bun.file(
					join(resolveDir, path),
				).bytes();
				return {
					path: `data:image/png;base64,${Buffer.from(bytes).toString("base64")}`,
					external: true,
				};
			},
		);
	},
};

/** The package directories under node_modules that contribute code to the bundle; the metafile's paths are relative to the working directory. */
function bundledPackages(metafile: BuildMetafile): Set<string> {
	const packages: Set<string> = new Set<string>();
	for (const output of Object.values(metafile.outputs)) {
		for (const [input, { bytesInOutput }] of Object.entries(output.inputs)) {
			const match: RegExpMatchArray | null =
				/^(.*[\\/]node_modules[\\/](?:@[^\\/]+[\\/])?[^\\/]+)[\\/]/.exec(input);
			if (match?.[1] !== undefined && bytesInOutput > 0) {
				packages.add(resolve(match[1]));
			}
		}
	}
	return packages;
}

/** The package's name and the text of its license file. */
async function licenseOf(
	directory: string,
): Promise<{ name: string; text: string }> {
	const { name }: { name: string } = (await Bun.file(
		join(directory, "package.json"),
	).json()) as { name: string };
	const file: string | undefined = (await readdir(directory)).find(
		(entry: string): boolean => /^licen[cs]e/i.test(entry),
	);
	if (file === undefined) {
		throw new Error(`${name} has no license file.`);
	}
	return { name, text: (await Bun.file(join(directory, file)).text()).trim() };
}

/** The license texts as an HTML comment, each text once, under the names of the packages it covers. */
async function notices(directories: Iterable<string>): Promise<string> {
	const packagesByText: Map<string, string[]> = new Map<string, string[]>();
	for (const directory of directories) {
		const { name, text }: { name: string; text: string } =
			await licenseOf(directory);
		packagesByText.set(text, [...(packagesByText.get(text) ?? []), name]);
	}
	const sections: string[] = [...packagesByText]
		.map(([text, names]: [string, string[]]): string =>
			[names.sort().join(", "), text].join("\n\n"),
		)
		.sort();
	const comment: string = [
		"The map view bundles these packages, under these licenses.",
		...sections,
		NATURAL_EARTH,
	].join("\n\n========\n\n");
	if (/--!?>/.test(comment)) {
		throw new Error("A license text would end the comment that holds it.");
	}
	return `<!--\n${comment}\n-->`;
}

/** The document; the script and the outline escape what would end their elements early. */
function documentOf(parts: {
	notices: string;
	styles: string;
	land: string;
	script: string;
}): string {
	return [
		"<!DOCTYPE html>",
		'<html lang="en">',
		"<head>",
		'<meta charset="utf-8">',
		'<meta name="viewport" content="width=device-width, initial-scale=1">',
		"<title>Location map</title>",
		parts.notices,
		`<style>${parts.styles}</style>`,
		"</head>",
		"<body>",
		`<script type="application/json" id="land">${parts.land.replaceAll("<", "\\u003c")}</script>`,
		`<script type="module">${parts.script.replace(/<(\/script|!--)/gi, "\\x3C$1")}</script>`,
		"</body>",
		"</html>",
		"",
	].join("\n");
}

/** The references that are neither data: URLs, nor tiles, nor fragments of the document itself. */
function foreignReferences(document: string): string[] {
	return [
		...[...document.matchAll(ATTRIBUTE_REFERENCE)].map(
			(match: RegExpExecArray): string => match[2] ?? "",
		),
		...[...document.matchAll(URL_REFERENCE)].map(
			(match: RegExpExecArray): string => match[2] ?? match[3] ?? "",
		),
	].filter(
		(reference: string): boolean =>
			!reference.startsWith("data:") &&
			!reference.startsWith(TILE_HOST) &&
			!reference.startsWith("#"),
	);
}

process.chdir(APP_DIR);
const result: BuildOutput = await Bun.build({
	entrypoints: [
		join(APP_DIR, "src", "main.ts"),
		join(APP_DIR, "src", "styles.css"),
	],
	target: "browser",
	minify: true,
	sourcemap: "none",
	metafile: true,
	plugins: [leafletPrefix, pngAsDataUrl],
});
async function output(extension: string): Promise<string> {
	const artifact: BuildArtifact | undefined = result.outputs.find(
		(candidate: BuildArtifact): boolean => candidate.path.endsWith(extension),
	);
	if (artifact === undefined) {
		throw new Error(`The build wrote no ${extension} file.`);
	}
	return await artifact.text();
}
if (result.metafile === undefined) {
	throw new Error("The build wrote no metafile.");
}
const document: string = documentOf({
	notices: await notices([...bundledPackages(result.metafile), dirname(LAND)]),
	styles: await output(".css"),
	land: JSON.stringify(await Bun.file(LAND).json()),
	script: await output(".js"),
});

const failures: string[] = foreignReferences(document).map(
	(reference: string): string => `references ${reference}`,
);
const size: number = Buffer.byteLength(document);
if (size > MAX_BYTES) {
	failures.push(`is ${String(size)} bytes, over ${String(MAX_BYTES)}`);
}
if (failures.length > 0) {
	console.error(
		failures
			.map((failure: string): string => `The map view ${failure}.`)
			.join("\n"),
	);
	process.exit(1);
}
await mkdir(dirname(OUTPUT), { recursive: true });
await Bun.write(OUTPUT, document);
console.log(`artifacts/map-view/map.html: ${String(size)} bytes`);
