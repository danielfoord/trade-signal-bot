# trade-signal-bot

Proof of concept: daily trade signals for stocks, forex and commodities.
Code does the maths, Claude reviews the result. **Alerts only: it places no trades.**

## Try it offline

```sh
cargo run -- --data demo demo-data
cargo run -- --data demo backtest
cargo run -- --data demo signal --no-claude --journal demo.jsonl
```

Demo data is a random walk, so its results mean nothing.

## Run it for real

Set the variables in `.env.example` in your shell (the file is not loaded automatically).

```sh
cargo run --release -- fetch
cargo run --release -- backtest
cargo run --release -- signal
cargo run --release -- score --horizon 10   # after a few weeks
```

Run `fetch` then `signal` once a day after the markets close (cron or Task Scheduler).

## How it decides

1. Rule: 20/50-day moving average trend, with an RSI filter on new entries.
   Stocks are long or flat; forex and commodities can also be short.
2. Claude receives the indicators, the last 30 bars and recent backtest figures.
3. Claude can veto a new position. It cannot create one or block an exit.
4. Every signal is written to `signals.jsonl`, and `score` compares the outcomes of
   signals Claude agreed and disagreed with.

## Limits

- Claude's layer is not backtested: the model may already know what happened next.
  Judge it on the forward journal only.
- Costs in `config.toml` are placeholders.
- No position sizing, stop losses, news or earnings calendar.
- Sharpe assumes 252 bars a year and a zero risk-free rate.
- A vetoed entry is not remembered: the next day's signal shows HOLD with the rule's target.
- XAU/USD may need a paid Twelve Data plan.
- This is a learning tool, not financial advice.
