import { EditorView } from "@codemirror/view";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeApi } from "./lib/fake";

// jsdom has no canvas to draw a chart on.
vi.mock("./components/Chart.svelte", async () => ({ default: (await import("./test/Blank.svelte")).default }));

// Nor does it lay anything out, which the equity curve asks to be told about.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

afterEach(cleanup);

const ORB = "30-minute opening range breakout";
const button = (name: string, within_ = document.body) => within(within_).getByRole<HTMLButtonElement>("button", { name });
/** Clicks once the window has finished what it was doing. */
const click = async (name: string, inside?: string) => {
  const find = () => button(name, inside ? screen.getByLabelText(inside) : undefined);
  await waitFor(() => expect(find().disabled).toBe(false));
  await fireEvent.click(find());
};

async function open() {
  const api = fakeApi();
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(button("Strategies"));
  await screen.findByRole("button", { name: ORB });
  return api;
}

it("tests, saves, uses and exports a ready-made strategy", async () => {
  const api = await open();
  const backtest = vi.spyOn(api, "backtest");
  await click(ORB);
  await click("Backtest", "Test and use");
  await screen.findByText(/AAPL 15m · 110 bars · run at/);
  expect(backtest.mock.lastCall?.[3]).toMatchObject({ name: ORB, day_trade: true });
  await click("Save strategy");
  await screen.findByText("Saved.");
  const gold = await screen.findByRole<HTMLInputElement>("checkbox", { name: /XAU\/USD/ });
  await waitFor(() => expect(gold.disabled).toBe(false));
  await fireEvent.click(gold);
  await waitFor(async () => expect((await api.settings()).instruments.map((i) => i.strategy ?? null)).toEqual([null, null, ORB]));
  await click("Export to MQL5");
  await screen.findByText(`Written to /Downloads/${ORB}.mq5`);
  // Under a new name it is still the same strategy, and still followed.
  await fireEvent.input(screen.getByLabelText("Name"), { target: { value: "ORB" } });
  await click("Save strategy");
  await waitFor(async () => expect((await api.settings()).strategies.map((s) => s.name)).toEqual(["ORB"]));
  expect((await api.settings()).instruments[2]!.strategy).toBe("ORB");
  await click("Delete");
  await waitFor(async () => expect((await api.settings()).strategies).toEqual([]));
  expect((await api.settings()).instruments[2]!.strategy).toBeNull();
});

it("tests a strategy for London on something that trades there", async () => {
  const api = fakeApi();
  const [orb] = await api.presets();
  api.presets = async () => [{ ...orb!, name: ORB }, { ...orb!, name: "London open breakout", session: "london" }];
  const backtest = vi.spyOn(api, "backtest");
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(button("Strategies"));
  await screen.findByRole("button", { name: "London open breakout" });
  await click("London open breakout");
  await click("Backtest", "Test and use");
  await screen.findByText(/EUR\/USD 15m/);
  expect(backtest.mock.lastCall?.[3]).toMatchObject({ session: "london" });
  await fireEvent.change(screen.getByLabelText("Buy when, 1, right"), { target: { value: "bollinger_lower" } });
  await fireEvent.input(screen.getByLabelText("Buy when, 1, right: standard deviations"), { target: { value: "2.5" } });
  await click("Save strategy");
  await screen.findByText("Saved.");
  expect((await api.settings()).strategies[0]!.open_long[0]!.right).toEqual({ kind: "bollinger_lower", period: 20, value: 2.5 });
});

it("backtests any strategy from the Backtest screen, with nothing saved", async () => {
  const api = fakeApi();
  const backtest = vi.spyOn(api, "backtest");
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(button("Backtest"));
  await screen.findByText(/AAPL 1D · 110 bars · run at/);
  expect(backtest.mock.lastCall).toEqual(["AAPL", "1day", null, null]);
  const pick = (name: string, value: string) => fireEvent.change(screen.getByRole("combobox", { name }), { target: { value } });
  await pick("Strategy", ORB);
  // It runs at once, on candles that the strategy can be judged on.
  await screen.findByText(/AAPL 15m · 110 bars · run at/);
  expect(backtest.mock.lastCall?.[3]).toMatchObject({ name: ORB });
  await pick("Timeframe", "1min");
  await screen.findByText(/AAPL 1m · 110 bars · run at/);
  await pick("Strategy", "");
  await waitFor(() => expect(backtest.mock.lastCall).toEqual(["AAPL", "1min", null, null]));
  expect((await api.settings()).strategies).toEqual([]);
});

it("puts a ready-made strategy to use straight from the chart", async () => {
  const api = fakeApi();
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  const pick = screen.getByRole<HTMLSelectElement>("combobox", { name: "Strategy" });
  await waitFor(() => expect(pick.disabled).toBe(false));
  await fireEvent.change(pick, { target: { value: ORB } });
  expect(await screen.findByRole("heading", { name: ORB })).toBeTruthy();
  expect((await api.settings()).strategies.map((s) => s.name)).toEqual([ORB]);
});

it("says what scheduled runs on short candles ask of the data plan", async () => {
  render(App, { api: fakeApi() });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(button("Settings"));
  const pick = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Timeframe" });
  expect(screen.queryByText(/times a day/)).toBeNull();
  await fireEvent.change(pick, { target: { value: "1min" } });
  await screen.findByText(/at 1m ask Twelve Data for candles 4,320 times a day/);
});

it("has Claude write a strategy and then change it", async () => {
  const api = await open();
  const drafted = vi.spyOn(api, "draftStrategy");
  const say = (value: string) => fireEvent.input(screen.getByRole("textbox", { name: /Claude/ }), { target: { value } });
  await say("buy breakouts");
  await click("Draft with Claude");
  await screen.findByText(/Sample draft for “buy breakouts”/);
  expect(drafted.mock.lastCall).toEqual(["buy breakouts", null]);
  await say("tighter stop");
  await click("Change with Claude");
  await screen.findByText(/Sample draft for “tighter stop”/);
  expect(drafted.mock.lastCall?.[1]).toMatchObject({ name: "Sample draft", stop_pct: 3 });
});

it("keeps the words when Claude can't be asked", async () => {
  const api = await open();
  api.draftStrategy = async () => Promise.reject("Claude 400 Bad Request: Your credit balance is too low to access the Anthropic API.");
  const box = screen.getByRole<HTMLTextAreaElement>("textbox", { name: /Claude/ });
  await fireEvent.input(box, { target: { value: "buy dips" } });
  await click("Draft with Claude");
  expect((await screen.findByRole("alert")).textContent).toContain("no API credits");
  expect(box.value).toBe("buy dips");
});

it("builds one by hand", async () => {
  const api = await open();
  await click("New strategy");
  await fireEvent.input(screen.getByLabelText("Name"), { target: { value: "Mine" } });
  await fireEvent.click(within(screen.getByRole("region", { name: "Buy when" })).getByRole("button", { name: "Add condition" }));
  await fireEvent.change(screen.getByLabelText("Buy when, 1, left"), { target: { value: "rsi" } });
  await fireEvent.change(screen.getByLabelText("Buy when, 1, right"), { target: { value: "number" } });
  await fireEvent.input(screen.getByLabelText("Buy when, 1, right: number"), { target: { value: "30" } });
  await click("Save strategy");
  await screen.findByText("Saved.");
  expect((await api.settings()).strategies[0]).toMatchObject({
    name: "Mine",
    open_long: [{ left: { kind: "rsi", period: 14 }, is: "above", right: { kind: "number", value: 30 } }],
  });
});

it("changes what a chart follows from the chart", async () => {
  const api = await open();
  await click(ORB);
  await click("Save strategy");
  await screen.findByText("Saved.");
  await fireEvent.click(button("Terminal"));
  const pick = screen.getByRole<HTMLSelectElement>("combobox", { name: "Strategy" });
  await waitFor(() => expect(pick.disabled).toBe(false));
  await fireEvent.change(pick, { target: { value: ORB } });
  await waitFor(async () => expect((await api.settings()).instruments[0]!.strategy).toBe(ORB));
  expect(await screen.findByRole("heading", { name: ORB })).toBeTruthy();
});

it("shows a VWAP pullback's own settings and tests it on short candles", async () => {
  const api = fakeApi();
  const [orb] = await api.presets();
  const glow = { ...orb!, name: "GlowVwap pullback", day_trade: false, open_long: [], close_long: [], open_short: [], close_short: [], pullback: { sides: "both", bias: "block", target_r: 2 } as const };
  api.presets = async () => [orb!, glow];
  const backtest = vi.spyOn(api, "backtest");
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(button("Strategies"));
  await screen.findByRole("button", { name: glow.name });
  await click(glow.name);
  expect(screen.queryByLabelText("Stop loss %")).toBeNull();
  expect(screen.queryByText("Add condition")).toBeNull();
  await fireEvent.change(screen.getByRole("combobox", { name: "Direction" }), { target: { value: "long" } });
  await fireEvent.input(screen.getByLabelText("Take profit, × risk"), { target: { value: "1.5" } });
  await click("Backtest", "Test and use");
  await screen.findByText(/AAPL 15m/);
  expect(backtest.mock.lastCall?.[3]).toMatchObject({ pullback: { sides: "long", bias: "block", target_r: 1.5 } });
  await click("Save strategy");
  await screen.findByText("Saved.");
  expect((await api.settings()).strategies[0]!.pullback).toEqual({ sides: "long", bias: "block", target_r: 1.5 });
});

/** The text in the code editor, once it is there. */
const code = async () => EditorView.findFromDOM(await screen.findByRole("textbox", { name: "Code" }))!;
const write = async (text: string) => {
  const view = await code();
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
};

it("shows the code of a strategy, and has a copy of it edited, tested and saved", async () => {
  const api = await open();
  const backtest = vi.spyOn(api, "backtest");
  await click(ORB);
  await click("Code", "Show");
  await waitFor(async () => expect((await code()).state.doc.toString()).toContain(`// ${ORB}.`));
  expect((await code()).state.readOnly).toBe(true);
  await click("Duplicate and edit");
  await waitFor(async () => expect((await code()).state.readOnly).toBe(false));
  expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(`${ORB} 2`);
  await screen.findByText("No faults found.");
  await write("fn candle() {\n    oops\n}");
  await screen.findByText("Line 2: there is nothing called oops");
  // It is marked where it is, and doesn't get as far as a backtest.
  await waitFor(() => expect(document.querySelector(".cm-lintRange-error")?.textContent).toBe("oops"));
  await click("Backtest", "Test and use");
  expect((await screen.findByRole("alert")).textContent).toContain("line 2");
  expect(backtest).not.toHaveBeenCalled();
  await write("fn candle() { LONG }");
  await screen.findByText("No faults found.");
  await click("Backtest", "Test and use");
  await screen.findByText(/110 bars · run at/);
  expect(backtest.mock.lastCall?.[3]).toMatchObject({ code: "fn candle() { LONG }", open_long: [] });
  expect(button("Export to MQL5").disabled).toBe(true);
  await click("Save strategy");
  await screen.findByText("Saved.");
  expect((await api.settings()).strategies).toMatchObject([{ name: `${ORB} 2`, code: "fn candle() { LONG }" }]);
});

it("starts one in code, from nothing or from the built-in rule, and has Claude change it", async () => {
  const api = await open();
  const drafted = vi.spyOn(api, "draftStrategy");
  await click("+ Code");
  expect((await code()).state.doc.toString()).toContain("fn candle()");
  await click("Built-in trend rule");
  await waitFor(async () => expect((await code()).state.doc.toString()).toContain("// Built-in trend rule."));
  await fireEvent.input(screen.getByRole("textbox", { name: /Claude/ }), { target: { value: "stop after two losses" } });
  await click("Change with Claude");
  await waitFor(async () => expect((await code()).state.doc.toString()).toContain("// Changed for “stop after two losses”."));
  expect(drafted.mock.lastCall?.[1]?.code).toContain("// Built-in trend rule.");
  expect(screen.getByText("What the code can use")).toBeTruthy();
});
