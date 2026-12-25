# Signal Desk

A desktop app that watches stocks, forex and commodities, and says when a simple rule would buy or sell. Claude reviews
each new position, reads the news and draws on the chart when asked. **No orders are placed.** It is not financial
advice, and a backtest says nothing certain about the future.

## Run it

With [devbox](https://www.jetify.com/devbox): `devbox run dev`. Without it: Node 26, stable Rust and
[Tauri's system packages](https://v2.tauri.app/start/prerequisites/), then `npm install` and `npm run tauri dev`.

To try it without any key, turn on **Sample data** in Settings. For real use, add in Settings:

- a [Twelve Data](https://twelvedata.com) API key, for candles;
- a Claude Console account with API credit, for reviews, chat and news. Sign in from Settings (or `signal-desk login`
  on the command line); the app downloads Anthropic's `ant` tool the first time. `ANTHROPIC_API_KEY`, if set, is used
  instead. Each call costs API credit, and a news reading also pays for web search.

Keys are kept in the system keychain.

## News

The calendar is Forex Factory's public weekly feed. No new position is opened around red and orange events in the
instrument's currencies; Settings changes which colours and how long. The feed is for your own use; check Forex
Factory's terms before passing its data on.

## Without the window

`cargo run --manifest-path src-tauri/Cargo.toml -p signaldesk-cli -- --help`

## More

[Domain model](docs/domain-model.md) · [Contributing and releasing](CONTRIBUTING.md) · [Security](SECURITY.md)

Charts are drawn with [TradingView Lightweight Charts](https://www.tradingview.com/).

## MetaTrader 5

The rule in `src-tauri/domain/src/portable` is translated to native MQL5. Edit the Rust, then:

```sh
cargo run --manifest-path src-tauri/Cargo.toml -p signaldesk-mql5 -- generate
```

To check MetaTrader agrees with the app:

1. In MetaTrader, File > Open Data Folder. Copy `mql5/Include/SignalDesk.mqh` into `MQL5/Include` and
   `mql5/Scripts/SignalDeskParity.mq5` into `MQL5/Scripts`.
2. Compile the script in MetaEditor and drag it onto a chart.
3. Run `cargo run --manifest-path src-tauri/Cargo.toml -p signaldesk-mql5 -- check <path to MQL5/Files/signaldesk-parity.csv>`.
   Add `--long-only` if you set `Can_short` to false.

There is no Expert Advisor yet, so nothing places orders.
