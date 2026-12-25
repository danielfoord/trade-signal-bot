# trade-signal-bot

Proof of concept: trade signals for stocks, forex and commodities.
Code does the maths, Claude reviews the result. **Alerts only: it places no trades.**

## Try it offline

```sh
cargo run -- --data demo demo-data
cargo run -- --data demo backtest
cargo run -- --data demo signal --no-claude --journal demo.jsonl
```

Demo data is a random walk, so its results mean nothing.

## Timeframe

Set `interval` in `config.toml` (`15min`, `1h`, `4h`, `1day`, `1week`), or override it for one run:

```sh
cargo run --release -- --interval 1h fetch
cargo run --release -- --interval 1h backtest
cargo run --release -- --interval 1h signal
```

Each interval has its own cache, and `score --horizon` counts bars of the chosen interval.
Schedule `fetch` then `signal` just after each bar closes. A missed run misses that bar's change.

## Run it for real

Set the variables in `.env.example` in your shell (the file is not loaded automatically).

```sh
cargo run --release -- fetch
cargo run --release -- backtest
cargo run --release -- signal
cargo run --release -- score --horizon 10   # after a few weeks
```

Use cron or Task Scheduler.

## How it decides

1. Rule: 20/50-bar moving average trend, with an RSI filter on new entries.
   Stocks are long or flat; forex and commodities can also be short.
2. When the rule opens a new position, Claude receives the indicators, the last 30 bars and recent backtest figures.
3. Claude can veto a new position. It cannot create one or block an exit.
4. Every signal is written to `signals.jsonl`, and `score` compares the outcomes of
   signals Claude agreed and disagreed with.

## Limits

- Claude's layer is not backtested: the model may already know what happened next.
  Judge it on the forward journal only.
- Costs in `config.toml` are placeholders.
- No position sizing, stop losses, news or earnings calendar.
- Sharpe and financing use approximate session lengths (6.5h stocks, 24h others).
- 5000 bars is only a few months of 15min forex data, and costs weigh more on short timeframes.
- A vetoed entry is not remembered: the next bar's signal shows HOLD with the rule's target.
- XAU/USD may need a paid Twelve Data plan.
- This is a learning tool, not financial advice.
