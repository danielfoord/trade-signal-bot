import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";
import App from "./App.svelte";
import { fakeApi } from "./lib/fake";

vi.mock("./components/Chart.svelte", async () => ({ default: (await import("./test/Blank.svelte")).default }));

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function open(api = fakeApi()) {
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  await fireEvent.click(screen.getByRole("button", { name: "Rotation" }));
  await screen.findByText(/^Hold [A-Z]{3}|Candles needed/);
  return api;
}

it("says what to hold and what to change, and records it once it is on", async () => {
  const api = await open();
  expect(screen.getByText("Hold SPY, QQQ, IWM")).toBeTruthy();
  const changes = within(screen.getByRole("region", { name: "What to change" }));
  expect(changes.getByText("▼ SELL").closest("tr")!.textContent).toContain("VNQ");
  const update = vi.spyOn(api, "updateRotation");
  await fireEvent.click(screen.getByRole("checkbox", { name: /Record it/ }));
  await screen.findByText(/On record since/);
  expect((await api.settings()).rotation.on).toBe(true);
  await waitFor(() => expect(update).toHaveBeenCalled());
});

it("saves other funds", async () => {
  const api = await open();
  await fireEvent.input(screen.getByLabelText("Funds"), { target: { value: "spy, gld tlt" } });
  await fireEvent.input(screen.getByLabelText("Hold at once"), { target: { value: "2" } });
  await fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await screen.findByText("Hold SPY, GLD");
  expect((await api.settings()).rotation).toMatchObject({ hold: 2, symbols: ["SPY", "GLD", "TLT"] });
});

it("goes on after a minute when the data plan holds some funds back", async () => {
  const api = fakeApi();
  const whole = api.rotation;
  api.rotation = async () => ({ ...(await whole()), sample: false, held: null, behind: ["VNQ"] });
  const update = vi.fn(async () => (update.mock.calls.length === 1 ? { left: ["VNQ"], downloaded: 8, problems: [{ about: "VNQ", message: "out of credits" }] } : { left: [], downloaded: 1, problems: [] }));
  api.updateRotation = update;
  await open(api);
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await fireEvent.click(screen.getByRole("button", { name: "Get candles" }));
  await screen.findByText(/1 more to get/);
  expect(screen.queryByText(/out of credits/)).toBeNull();
  await vi.advanceTimersByTimeAsync(61_000);
  await waitFor(() => expect(update).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.queryByText(/more to get/)).toBeNull());
});
