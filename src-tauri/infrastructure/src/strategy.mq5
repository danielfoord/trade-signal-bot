// Made by Signal Desk. Shows arrows and alerts; it places no trades.
//
{ABOUT}//
// Copy to MQL5/Indicators, compile it in MetaEditor and drop it on a chart.
#property indicator_chart_window
#property indicator_buffers 2
#property indicator_plots 2
#property indicator_label1 "Buy"
#property indicator_type1 DRAW_ARROW
#property indicator_color1 clrSeaGreen
#property indicator_width1 2
#property indicator_label2 "Sell"
#property indicator_type2 DRAW_ARROW
#property indicator_color2 clrCrimson
#property indicator_width2 2

input bool Can_short = true;   // Allow short positions
input bool Alerts    = true;   // Alert when the position changes
input int  Hours_ahead = 7;     // Hours your broker's clock is ahead of New York, for rules about the trading day
input bool Count_volume = true; // Weigh a VWAP by volume; the backtest does only where its data has volume
input int  Max_bars  = 5000;   // Bars to look at

{LIBRARY}
double buys[];
double sells[];
datetime alerted = 0;

int OnInit()
{
   SetIndexBuffer(0, buys, INDICATOR_DATA);
   SetIndexBuffer(1, sells, INDICATOR_DATA);
   PlotIndexSetInteger(0, PLOT_ARROW, 233);
   PlotIndexSetInteger(1, PLOT_ARROW, 234);
   PlotIndexSetDouble(0, PLOT_EMPTY_VALUE, EMPTY_VALUE);
   PlotIndexSetDouble(1, PLOT_EMPTY_VALUE, EMPTY_VALUE);
   return INIT_SUCCEEDED;
}

int OnCalculate(const int rates_total,
                const int prev_calculated,
                const datetime &time[],
                const double &open[],
                const double &high[],
                const double &low[],
                const double &close[],
                const long &tick_volume[],
                const long &volume[],
                const int &spread[])
{
   // Something changes only when a bar has closed.
   if(prev_calculated == rates_total)
      return rates_total;
   // Oldest first, and without the last bar: it is still forming.
   ArraySetAsSeries(time, false);
   ArraySetAsSeries(open, false);
   ArraySetAsSeries(high, false);
   ArraySetAsSeries(low, false);
   ArraySetAsSeries(close, false);
   ArraySetAsSeries(tick_volume, false);
   ArraySetAsSeries(volume, false);
   ArraySetAsSeries(buys, false);
   ArraySetAsSeries(sells, false);
   ArrayInitialize(buys, EMPTY_VALUE);
   ArrayInitialize(sells, EMPTY_VALUE);
   int count = MathMin(rates_total - 1, Max_bars);
   if(count <= {WARM_UP})
      return rates_total;
   int from = rates_total - 1 - count;

   double opens[];
   double highs[];
   double lows[];
   double closes[];
   ArrayCopy(opens, open, 0, from, count);
   ArrayCopy(highs, high, 0, from, count);
   ArrayCopy(lows, low, 0, from, count);
   ArrayCopy(closes, close, 0, from, count);

   // Traded volume where the broker gives it, else the number of price changes.
   bool traded = false;
   for(int i = 0; i < count; i++)
      traded = traded || volume[from + i] > 0;
   double volumes[];
   ArrayResize(volumes, count);
   for(int i = 0; i < count; i++)
      volumes[i] = !Count_volume ? 0.0 : (double)(traded ? volume[from + i] : tick_volume[from + i]);

   int times[];
   int session[];
   bool over[];
   int days[];
   ArrayResize(times, count);
   ArrayResize(session, count);
   ArrayResize(over, count);
   ArrayResize(days, count);
   for(int i = 0; i < count; i++)
      times[i] = sd_from_new_york((int)(time[from + i] / 60) - Hours_ahead * 60);
   sd_trading_day(times, PeriodSeconds() / 60, {LONDON}, session, over, days);

   int stances[];
   ArrayResize(stances, count);
{DECIDE}
   for(int i = 1; i < count; i++)
   {
      if(stances[i] > stances[i - 1])
         buys[from + i] = lows[i];
      if(stances[i] < stances[i - 1])
         sells[from + i] = highs[i];
   }

   int last = count - 1;
   if(Alerts && prev_calculated > 0 && stances[last] != stances[last - 1] && time[from + last] != alerted)
   {
      alerted = time[from + last];
      string target = stances[last] > 0 ? "long" : (stances[last] < 0 ? "short" : "flat");
      Alert(_Symbol, " ", EnumToString(_Period), ": go ", target);
   }
   return rates_total;
}
