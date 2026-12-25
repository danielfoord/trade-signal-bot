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

