import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeApi } from "./lib/fake";

// jsdom has no canvas to draw a chart on.
vi.mock("./components/Chart.svelte", async () => ({ default: (await import("./test/Blank.svelte")).default }));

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
