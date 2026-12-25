import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";
import Markdown from "./components/Markdown.svelte";

afterEach(cleanup);

const show = (text: string, open = vi.fn()) => {
  const { container } = render(Markdown, { text, open });
  return container.querySelector(".markdown")!;
};
const texts = (root: Element, selector: string) => [...root.querySelectorAll(selector)].map((e) => e.textContent);

it("shows what Claude writes as it is meant", () => {
  const root = show("## Levels\n\nThe trend is **up**, *for now*.\n\n- Support `222.6`\n- Resistance\n  1. **240**\n\n| Level | Price |\n|---|--:|\n| Low | 185.75 |\n\n> Careful\n\n```\nx < 1\n```");
  expect(texts(root, "h3")).toEqual(["Levels"]);
  expect(texts(root, "strong")).toEqual(["up", "240"]);
  expect(texts(root, "em")).toEqual(["for now"]);
  expect(texts(root, "ul > li").length).toBe(2);
  expect(texts(root, "ol > li")).toEqual(["240"]);
  expect(texts(root, "code")).toEqual(["222.6", "x < 1"]);
  expect(texts(root, "th, td")).toEqual(["Level", "Price", "Low", "185.75"]);
  expect(texts(root, "blockquote")).toEqual(["Careful"]);
  expect(root.textContent).not.toMatch(/[*#|`]/);
});

it("leaves prices alone", () => {
  const root = show("From ~220 to ~230, R&D < 5 * 3 * 2\nnext line, ~~gone~~");
  expect(texts(root, "del")).toEqual(["gone"]);
  expect(root.textContent).toBe("From ~220 to ~230, R&D < 5 * 3 * 2next line, gone");
  expect(root.querySelectorAll("br").length).toBe(1);
});

it("copes with a reply that is half written", () => {
  for (const text of ["", "The **tre", "- ", "| a | b |\n|--", "```\nx", "[link](https://exa"]) expect(() => show(text)).not.toThrow();
});

it("never makes HTML of it, and opens only secure links", async () => {
  const open = vi.fn();
  const root = show('<img src=x onerror="alert(1)"> [ok](https://example.com/a) [bad](javascript:alert(1)) ![pic](https://example.com/p.png)', open);
  expect(root.querySelector("img, a, script")).toBeNull();
  expect(root.textContent).toContain("<img src=x");
  await fireEvent.click(screen.getByRole("button", { name: "ok" }));
  expect(open.mock.calls).toEqual([["https://example.com/a"]]);
  expect(screen.queryByRole("button", { name: "bad" })).toBeNull();
});
