import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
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

const open = async (api = fakeApi()) => {
  render(App, { api });
  await screen.findByRole("button", { name: /AAPL/ });
  return api;
};
const click = (name: string | RegExp, role = "button") => fireEvent.click(screen.getByRole(role, { name }));

describe("the window", () => {
  it("shows the signal and says that no orders are placed", async () => {
    await open();
    expect(screen.getByText(/no orders are placed/)).toBeTruthy();
    expect(await screen.findByText(/Agrees ·/)).toBeTruthy();
    expect(screen.getByText(/Sample data, not market prices/)).toBeTruthy();
  });

  it("names each screen in the side menu", async () => {
    await open();
    for (const name of ["Terminal", "Claude drawings", "Strategies", "Backtest", "Scorecard", "Settings"]) {
      expect(screen.getByRole("button", { name }).querySelector(".tip")?.textContent).toBe(name);
    }
  });

  it("fetches the timeframe on the chart and stays there", async () => {
    const api = await open();
    const fetched = vi.spyOn(api, "fetchAndAnalyse");
    const pressed = () => screen.getByRole("button", { name: "1H" }).getAttribute("aria-pressed");
    await click("1H");
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "Fetch and analyse" });
    await waitFor(() => expect(button.disabled).toBe(false));
    await fireEvent.click(button);
    expect(fetched).toHaveBeenCalledWith("1h");
    await waitFor(() => expect(button.disabled).toBe(false));
    expect(pressed()).toBe("true");
  });

  it("carries the brand", async () => {
    await open();
    expect(screen.getByRole("img", { name: "Signal Desk mark" })).toBeTruthy();
    expect(screen.getByText("Signal Desk")).toBeTruthy();
  });

  it("warns during a news blackout", async () => {
    const api = fakeApi();
    api.agenda = async () => ({ windows: [], blackout: { reason: "USD Core CPI", until: "2026-01-01T13:00:00" } });
    await open(api);
    expect((await screen.findByRole("status")).textContent).toContain("No new trades until");
  });

  it("reads the news on request, with its sources", async () => {
    const api = await open();
    const opened = vi.spyOn(api, "openLink");
    await click("News", "tab");
    await click("Read the news");
    await fireEvent.click(await screen.findByRole("button", { name: "Sample headline" }));
    expect(opened).toHaveBeenCalledWith("https://example.com/story");
  });

  it("answers a question and lists what was drawn", async () => {
    await open();
    await click("Ask Claude", "tab");
    await fireEvent.input(screen.getByLabelText("Message Claude"), { target: { value: "levels?" } });
    await click("Send");
    expect(await screen.findByRole("button", { name: /Recent low/ })).toBeTruthy();
    await click("Clear all");
    expect(screen.queryByRole("button", { name: /Recent low/ })).toBeNull();
  });

  it("shows the reply while it is written", async () => {
    const api = fakeApi();
    let finish = () => {};
    api.ask = (_symbol, _timeframe, _history, _question, onReply) => {
      onReply("The trend");
      return new Promise((done) => (finish = () => done({ reply: "The trend is up.", drawings: [], left_out: [] })));
    };
    await open(api);
    await click("Ask Claude", "tab");
    // The suggestions can't be used while the window is loading.
    await waitFor(() => expect(screen.getByRole<HTMLButtonElement>("button", { name: "Draw the trend" }).disabled).toBe(false));
    await click("Draw the trend");
    expect(await screen.findByText("The trend")).toBeTruthy();
    finish();
    expect(await screen.findByText("The trend is up.")).toBeTruthy();
    expect(screen.queryByText("The trend")).toBeNull();
  });

  it("says plainly what went wrong, and keeps the question", async () => {
    const api = fakeApi();
    const opened = vi.spyOn(api, "openLink");
    const refuse = async () => Promise.reject("Claude 400 Bad Request: Your credit balance is too low to access the Anthropic API.");
    api.ask = refuse;
    api.sentiment = refuse;
    await open(api);
    await click("Ask Claude", "tab");
    const box = screen.getByLabelText<HTMLInputElement>("Message Claude");
    await fireEvent.input(box, { target: { value: "levels?" } });
    await click("Send");
    expect((await screen.findByRole("alert")).textContent).toContain("no API credits");
    await waitFor(() => expect(box.value).toBe("levels?"));
    await click("Add credits");
    expect(opened).toHaveBeenCalledWith("https://platform.claude.com/buy_credits");
    await click("Dismiss");
    expect(screen.queryByRole("alert")).toBeNull();
    await click("News", "tab");
    await click("Read the news");
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  it("says what went wrong in a scheduled run, for a symbol and with a link", async () => {
    const api = fakeApi();
    let finished: Parameters<typeof api.onRunFinished>[0] = () => {};
    api.onRunFinished = async (then) => {
      finished = then;
      return () => {};
    };
    await open(api);
    finished([{ about: "AAPL", message: "Twelve Data: bad key" }]);
    expect(await screen.findByText("AAPL: Twelve Data: bad key")).toBeTruthy();
    api.lastSentiment = async () => Promise.reject("the reading can't be read");
    await click(/EUR\/USD/);
    expect(await screen.findByText("the reading can't be read")).toBeTruthy();
    api.openLink = async () => Promise.reject("no browser");
    api.lastSentiment = fakeApi().lastSentiment;
    await click("News", "tab");
    await click("Read the news");
    await fireEvent.click(await screen.findByRole("button", { name: "Sample headline" }));
    expect(await screen.findByText("The link didn't open: no browser")).toBeTruthy();
  });

  it("shows that a backtest ran, or why not", async () => {
    const api = fakeApi();
    await open(api);
    await click("Backtest");
    expect(await screen.findByText(/AAPL 1D · 110 bars · run at/)).toBeTruthy();
    expect(screen.getByText(/Long while SMA\(20\) is above SMA\(50\)/)).toBeTruthy();
    api.backtest = async () => Promise.reject("no candles for AAPL at 1h yet");
    await click("Run backtest");
    expect((await screen.findByRole("alert")).textContent).toContain("no candles for AAPL at 1h");
    expect(screen.queryByText(/run at/)).toBeNull();
  });

  it("backtests and scores", async () => {
    await open();
    await click("Backtest");
    expect(await screen.findByText("Performance")).toBeTruthy();
    await click("Scorecard");
    expect(await screen.findByText(/Too few signals/)).toBeTruthy();
  });

  it("says how far a sign-in is", async () => {
    const api = fakeApi();
    let step: Parameters<typeof api.signIn>[0] = () => {};
    let fail = (_: string) => {};
    api.signIn = (onStep) => {
      step = onStep;
      return new Promise((_, reject) => (fail = reject));
    };
    await open(api);
    await click("Settings");
    await fireEvent.click(await screen.findByRole("button", { name: "Sign in to Claude" }));
    step({ downloading: null });
    expect(await screen.findByRole("button", { name: "Downloading the sign-in tool…" })).toBeTruthy();
    step({ downloading: 40 });
    expect(await screen.findByRole("button", { name: "Downloading the sign-in tool… 40%" })).toBeTruthy();
    step("in_browser");
    expect(await screen.findByRole("button", { name: "Finish in your browser…" })).toBeTruthy();
    fail("it broke");
    expect(await screen.findByRole("button", { name: "Sign in to Claude" })).toBeTruthy();
  });

  it("saves settings and keys", async () => {
    const api = await open();
    await click("Settings");
    await click("Sign in to Claude");
    expect(await screen.findByText("Signed in.")).toBeTruthy();
    await click("Sign out");
    await fireEvent.input(await screen.findByLabelText(/Twelve Data API key/), { target: { value: "key" } });
    await fireEvent.click(screen.getByLabelText(/Yellow/));
    await click("Add instrument");
    await fireEvent.input(screen.getAllByLabelText("Symbol")[3]!, { target: { value: "GBP/USD" } });
    await click("Save changes");
    expect(await screen.findByText("Saved.")).toBeTruthy();
    const settings = await api.settings();
    expect(settings.news_guard.impacts).toContain("low");
    expect(settings.instruments.at(-1)?.symbol).toBe("GBP/USD");
    await click("Forget");
    await waitFor(async () => expect((await api.secretsSet())[0]).toEqual(["twelve_data_key", false]));
  });

  it("lets a stock go short once that is ticked", async () => {
    const api = await open();
    await click("Settings");
    const shorts = (await screen.findAllByLabelText("May go short")) as HTMLInputElement[];
    expect(shorts.map((box) => box.checked)).toEqual([false, true, true]);
    await fireEvent.click(shorts[0]!);
    await click("Save changes");
    expect(await screen.findByText("Saved.")).toBeTruthy();
    expect((await api.settings()).instruments.map((i) => i.short)).toEqual([true, undefined, undefined]);
  });

  it("offers an update and installs it", async () => {
    const api = fakeApi();
    api.aboutUpdates = async () => ({ version: "1.0.0", able: true, auto: true });
    api.checkUpdate = async () => ({ version: "1.1.0", notes: "Better." });
    const installed = vi.spyOn(api, "installUpdate");
    await open(api);
    await fireEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0" }));
    await click("Install and Restart");
    expect(installed).toHaveBeenCalled();
  });
});
