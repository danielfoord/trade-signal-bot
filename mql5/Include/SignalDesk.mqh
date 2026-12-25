// Generated from src-tauri/domain/src/portable by signaldesk-mql5. Do not edit.
#property strict

// indicators.rs
void sd_sma(const double &values[], int n, double &out[])
{
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      out[i] = 0.0;
      if(((n > 0) && ((i + 1) >= n)))
      {
         double sum = 0.0;
         for(int j = ((i + 1) - n), j_end = i; j <= j_end; j++)
         {
            sum += values[j];
         }
         out[i] = (sum / ((double)(n)));
      }
   }
}

void sd_rsi(const double &closes[], int n, double &out[])
{
   for(int i = 0, i_end = ArraySize(closes); i < i_end; i++)
   {
      out[i] = 0.0;
   }
   if(((n == 0) || (ArraySize(closes) <= n)))
   {
      return;
   }
   double gain = 0.0;
   double loss = 0.0;
   for(int i = 1, i_end = ArraySize(closes); i < i_end; i++)
   {
      double up = MathMax((closes[i] - closes[(i - 1)]), 0.0);
      double down = MathMax((closes[(i - 1)] - closes[i]), 0.0);
      if((i <= n))
      {
         gain += up;
         loss += down;
         if((i == n))
         {
            gain /= ((double)(n));
            loss /= ((double)(n));
         }
      }
      else
      {
         gain = (((gain * ((double)((n - 1)))) + up) / ((double)(n)));
         loss = (((loss * ((double)((n - 1)))) + down) / ((double)(n)));
      }
      if((i >= n))
      {
         out[i] = (((gain + loss) == 0.0) ? 50.0 : ((100.0 * gain) / (gain + loss)));
      }
   }
}

void sd_ema(const double &values[], int n, double &out[])
{
   double average = 0.0;
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      out[i] = 0.0;
      if((n > 0))
      {
         if((i < n))
         {
            average += (values[i] / ((double)(n)));
         }
         else
         {
            average += (((values[i] - average) * 2.0) / ((double)((n + 1))));
         }
         if(((i + 1) >= n))
         {
            out[i] = average;
         }
      }
   }
}

void sd_highest(const double &values[], int n, double &out[])
{
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      out[i] = 0.0;
      if(((n > 0) && (i >= n)))
      {
         double most = values[(i - n)];
         for(int j = (i - n), j_end = i; j < j_end; j++)
         {
            most = MathMax(most, values[j]);
         }
         out[i] = most;
      }
   }
}

void sd_lowest(const double &values[], int n, double &out[])
{
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      out[i] = 0.0;
      if(((n > 0) && (i >= n)))
      {
         double least = values[(i - n)];
         for(int j = (i - n), j_end = i; j < j_end; j++)
         {
            least = MathMin(least, values[j]);
         }
         out[i] = least;
      }
   }
}

// ma_crossover.rs
void sd_ma_crossover(const double &closes[], int fast, int slow, int rsi_period, double rsi_max_long, double rsi_min_short, bool can_short, int &out[])
{
   int len = ArraySize(closes);
   double fast_average[];
   ArrayResize(fast_average, len);
   ArrayInitialize(fast_average, 0.0);
   double slow_average[];
   ArrayResize(slow_average, len);
   ArrayInitialize(slow_average, 0.0);
   double strength[];
   ArrayResize(strength, len);
   ArrayInitialize(strength, 0.0);
   sd_sma(closes, fast, fast_average);
   sd_sma(closes, slow, slow_average);
   sd_rsi(closes, rsi_period, strength);
   int current = 0;
   for(int i = 0, i_end = len; i < i_end; i++)
   {
      if(((((i + 1) >= fast) && ((i + 1) >= slow)) && (i >= rsi_period)))
      {
         int trend = 0;
         if((fast_average[i] > slow_average[i]))
         {
            trend = 1;
         }
         else
         if(((fast_average[i] < slow_average[i]) && can_short))
         {
            trend = (-1);
         }
         bool stretched = (((trend == 1) && (strength[i] > rsi_max_long)) || ((trend == (-1)) && (strength[i] < rsi_min_short)));
         if((trend != current))
         {
            current = (stretched ? 0 : trend);
         }
      }
      out[i] = current;
   }
}

// rules.rs
int sd_operand(int kind, int period, double number, const double &opens[], const double &highs[], const double &lows[], const double &closes[], double &out[])
{
   int ready = 0;
   if((kind == 5))
   {
      sd_sma(closes, period, out);
      ready = (period - 1);
   }
   else
   if((kind == 6))
   {
      sd_ema(closes, period, out);
      ready = (period - 1);
   }
   else
   if((kind == 7))
   {
      sd_rsi(closes, period, out);
      ready = period;
   }
   else
   if((kind == 8))
   {
      sd_highest(highs, period, out);
      ready = period;
   }
   else
   if((kind == 9))
   {
      sd_lowest(lows, period, out);
      ready = period;
   }
   else
   {
      for(int i = 0, i_end = ArraySize(closes); i < i_end; i++)
      {
         out[i] = number;
         if((kind == 1))
         {
            out[i] = opens[i];
         }
         else
         if((kind == 2))
         {
            out[i] = highs[i];
         }
         else
         if((kind == 3))
         {
            out[i] = lows[i];
         }
         else
         if((kind == 4))
         {
            out[i] = closes[i];
         }
      }
   }
   return ready;
}

void sd_rules(const double &opens[], const double &highs[], const double &lows[], const double &closes[], const int &parts[], const int &left_kinds[], const int &left_periods[], const double &left_numbers[], const int &comparisons[], const int &right_kinds[], const int &right_periods[], const double &right_numbers[], double stop_pct, double target_pct, bool can_short, int &out[])
{
   int len = ArraySize(closes);
   bool open_long[];
   ArrayResize(open_long, len);
   ArrayInitialize(open_long, false);
   bool close_long[];
   ArrayResize(close_long, len);
   ArrayInitialize(close_long, false);
   bool open_short[];
   ArrayResize(open_short, len);
   ArrayInitialize(open_short, false);
   bool close_short[];
   ArrayResize(close_short, len);
   ArrayInitialize(close_short, false);
   for(int c = 0, c_end = ArraySize(parts); c < c_end; c++)
   {
      for(int i = 0, i_end = len; i < i_end; i++)
      {
         if((parts[c] == 0))
         {
            open_long[i] = true;
         }
         else
         if((parts[c] == 2))
         {
            open_short[i] = true;
         }
      }
   }
   double left[];
   ArrayResize(left, len);
   ArrayInitialize(left, 0.0);
   double right[];
   ArrayResize(right, len);
   ArrayInitialize(right, 0.0);
   for(int c = 0, c_end = ArraySize(parts); c < c_end; c++)
   {
      int left_ready = sd_operand(left_kinds[c], left_periods[c], left_numbers[c], opens, highs, lows, closes, left);
      int right_ready = sd_operand(right_kinds[c], right_periods[c], right_numbers[c], opens, highs, lows, closes, right);
      for(int i = 0, i_end = len; i < i_end; i++)
      {
         bool holds = false;
         if(((i >= left_ready) && (i >= right_ready)))
         {
            if((comparisons[c] == 0))
            {
               holds = (left[i] > right[i]);
            }
            else
            if((comparisons[c] == 1))
            {
               holds = (left[i] < right[i]);
            }
            else
            if(((i > left_ready) && (i > right_ready)))
            {
               if((comparisons[c] == 2))
               {
                  holds = ((left[i] > right[i]) && (left[(i - 1)] <= right[(i - 1)]));
               }
               else
               {
                  holds = ((left[i] < right[i]) && (left[(i - 1)] >= right[(i - 1)]));
               }
            }
         }
         if((parts[c] == 0))
         {
            open_long[i] = (open_long[i] && holds);
         }
         else
         if((parts[c] == 1))
         {
            close_long[i] = (close_long[i] || holds);
         }
         else
         if((parts[c] == 2))
         {
            open_short[i] = (open_short[i] && holds);
         }
         else
         {
            close_short[i] = (close_short[i] || holds);
         }
      }
   }
   int current = 0;
   double entry = 0.0;
   int stopped = 0;
   for(int i = 0, i_end = len; i < i_end; i++)
   {
      if((((stopped == 1) && (!open_long[i])) || ((stopped == (-1)) && (!open_short[i]))))
      {
         stopped = 0;
      }
      if((current != 0))
      {
         double gain_pct = ((((closes[i] / entry) - 1.0) * 100.0) * ((double)(current)));
         if((((stop_pct > 0.0) && (gain_pct <= (-stop_pct))) || ((target_pct > 0.0) && (gain_pct >= target_pct))))
         {
            stopped = current;
            current = 0;
         }
         else
         if((((current == 1) && close_long[i]) || ((current == (-1)) && close_short[i])))
         {
            current = 0;
         }
      }
      bool buys = ((open_long[i] && (!close_long[i])) && (stopped != 1));
      bool sells = (((can_short && open_short[i]) && (!close_short[i])) && (stopped != (-1)));
      if(((buys && (!sells)) && (current != 1)))
      {
         current = 1;
         entry = closes[i];
      }
      else
      if(((sells && (!buys)) && (current != (-1))))
      {
         current = (-1);
         entry = closes[i];
      }
      out[i] = current;
   }
}

