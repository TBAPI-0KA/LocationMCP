import { afterAll, describe, expect, test } from "bun:test";
import { Window } from "happy-dom";
import {
	buttonContent,
	labelContent,
	messageContent,
	popupContent,
} from "../../../src/map/content.ts";

const MARKUP: string = "<img src=x onerror=alert(1)>";

const window: Window = new Window();
// happy-dom's document stands in for the browser's, which its types do not declare it to be.
const document: Document = window.document as unknown as Document;

afterAll(async (): Promise<void> => {
	await window.happyDOM.close();
});

describe("content", () => {
	test("a label shows markup in a name as text and creates no element from it", () => {
		const label: HTMLElement = labelContent(document, MARKUP);
		expect(label.textContent).toBe(MARKUP);
		expect(label.children).toHaveLength(0);
	});

	test("a popup shows its title and lines as text and creates no element from them", () => {
		const popup: HTMLElement = popupContent(document, {
			title: MARKUP,
			lines: [
				{ label: "Description", value: MARKUP },
				{ label: "Tags", value: "landmark" },
			],
		});
		expect(popup.querySelector("img")).toBeNull();
		expect(popup.querySelector("strong")?.textContent).toBe(MARKUP);
		expect(
			[...popup.querySelectorAll("dt, dd")].map(
				(element: Element): string | null => element.textContent,
			),
		).toEqual(["Description", MARKUP, "Tags", "landmark"]);
	});

	test("a message shows markup as text", () => {
		const message: HTMLElement = messageContent(document, MARKUP);
		expect(message.textContent).toBe(MARKUP);
		expect(message.children).toHaveLength(0);
	});

	test("a button shows its text as text, links nowhere and runs its action on a click", () => {
		let clicks: number = 0;
		const button: HTMLButtonElement = buttonContent(
			document,
			MARKUP,
			(): void => {
				clicks++;
			},
		);
		button.click();
		expect(button.textContent).toBe(MARKUP);
		expect(button.children).toHaveLength(0);
		expect(button.type).toBe("button");
		expect(button.hasAttribute("href")).toBe(false);
		expect(clicks).toBe(1);
	});
});
