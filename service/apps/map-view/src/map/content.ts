import type { Popup } from "../scenes/scene.ts";

// Every string comes from a call or its host, so it becomes text content, never markup.

/** A shape's label. */
export function labelContent(document: Document, text: string): HTMLElement {
	return textElement(document, "span", text);
}

/** A popup: its title, then its lines as a description list. */
export function popupContent(document: Document, popup: Popup): HTMLElement {
	const lines: HTMLElement = document.createElement("dl");
	for (const line of popup.lines) {
		lines.append(
			textElement(document, "dt", line.label),
			textElement(document, "dd", line.value),
		);
	}
	const content: HTMLElement = document.createElement("div");
	content.append(textElement(document, "strong", popup.title), lines);
	return content;
}

/** A message shown over the map. */
export function messageContent(
	document: Document,
	message: string,
): HTMLElement {
	return textElement(document, "p", message);
}

function textElement(
	document: Document,
	tagName: string,
	text: string,
): HTMLElement {
	const element: HTMLElement = document.createElement(tagName);
	element.textContent = text;
	return element;
}
