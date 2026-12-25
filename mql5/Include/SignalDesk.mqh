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

void sd_opening_range(const double &values[], const int &session[], int minutes, bool upper, double &out[])
{
   double reached = 0.0;
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      out[i] = 0.0;
      if((session[i] == 0))
      {
         reached = values[i];
      }
      else
      if(((session[i] < 0) || ((i > 0) && (session[i] < session[(i - 1)]))))
      {
         reached = 0.0;
      }
      else
      if((session[i] < ((int)(minutes))))
      {
         if((reached > 0.0))
         {
            reached = (upper ? MathMax(reached, values[i]) : MathMin(reached, values[i]));
         }
      }
      else
      {
         out[i] = reached;
      }
   }
}

void sd_previous_day(const double &values[], const int &days[], bool upper, double &out[])
{
   double level = 0.0;
   double reached = 0.0;
   bool whole = false;
   for(int i = 0, i_end = ArraySize(values); i < i_end; i++)
   {
      if(((i > 0) && (days[i] != days[(i - 1)])))
      {
         level = (whole ? reached : 0.0);
         whole = true;
         reached = values[i];
      }
      else
      if((i == 0))
      {
         reached = values[i];
      }
      else
      {
         reached = (upper ? MathMax(reached, values[i]) : MathMin(reached, values[i]));
      }
      out[i] = level;
   }
}

void sd_bollinger(const double &values[], int n, double width, double &out[])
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
         double mean = (sum / ((double)(n)));
         double squares = 0.0;
         for(int k = ((i + 1) - n), k_end = i; k <= k_end; k++)
         {
            squares += ((values[k] - mean) * (values[k] - mean));
         }
         out[i] = (mean + (width * MathSqrt((squares / ((double)(n))))));
      }
   }
}

// session.rs
int sd_date_of(int day)
{
   int shifted = (day + 719468);
   int era = (shifted / 146097);
   int of_era = (shifted % 146097);
   int year_of_era = ((((of_era - (of_era / 1460)) + (of_era / 36524)) - (of_era / 146096)) / 365);
   int of_year = (of_era - (((365 * year_of_era) + (year_of_era / 4)) - (year_of_era / 100)));
   int from_march = (((5 * of_year) + 2) / 153);
   int month = ((from_march < 10) ? (from_march + 3) : (from_march - 9));
   int year = ((year_of_era + (era * 400)) + ((month <= 2) ? 1 : 0));
   return (((((year * 10000) + (month * 100)) + of_year) - (((153 * from_march) + 2) / 5)) + 1);
}

int sd_day_of(int year, int month, int date)
{
   int y = ((month <= 2) ? (year - 1) : year);
   int from_march = ((month > 2) ? (month - 3) : (month + 9));
   int of_year = (((((153 * from_march) + 2) / 5) + date) - 1);
   int of_era = (((((y % 400) * 365) + ((y % 400) / 4)) - ((y % 400) / 100)) + of_year);
   return ((((y / 400) * 146097) + of_era) - 719468);
}

int sd_weekday(int day)
{
   return ((day + 4) % 7);
}

int sd_easter(int year)
{
   int a = (year % 19);
   int b = (year / 100);
   int c = (year % 100);
   int h = ((((((19 * a) + b) - (b / 4)) - (((b - ((b + 8) / 25)) + 1) / 3)) + 15) % 30);
   int l = (((((32 + (2 * (b % 4))) + (2 * (c / 4))) - h) - (c % 4)) % 7);
   int m = (((a + (11 * h)) + (22 * l)) / 451);
   int n = (((h + l) - (7 * m)) + 114);
   return sd_day_of(year, (n / 31), ((n % 31) + 1));
}

bool sd_kept_on(int day, int holiday)
{
   return (((day == holiday) || ((sd_weekday(holiday) == 6) && (day == (holiday - 1)))) || ((sd_weekday(holiday) == 0) && (day == (holiday + 1))));
}

int sd_session_length(int day)
{
   int w = sd_weekday(day);
   if(((w == 0) || (w == 6)))
   {
      return 0;
   }
   int year = (sd_date_of(day) / 10000);
   int month = ((sd_date_of(day) / 100) % 100);
   int date = (sd_date_of(day) % 100);
   if(((sd_kept_on(day, sd_day_of(year, 1, 1)) || sd_kept_on(day, sd_day_of(year, 7, 4))) || sd_kept_on(day, sd_day_of(year, 12, 25))))
   {
      return 0;
   }
   if((((year >= 2022) && sd_kept_on(day, sd_day_of(year, 6, 19))) || (day == (sd_easter(year) - 2))))
   {
      return 0;
   }
   if(((w == 1) && ((((((month == 1) || (month == 2)) && (date >= 15)) && (date <= 21)) || ((month == 5) && (date >= 25))) || ((month == 9) && (date <= 7)))))
   {
      return 0;
   }
   if(((((month == 11) && (w == 4)) && (date >= 22)) && (date <= 28)))
   {
      return 0;
   }
   if(((((((month == 11) && (w == 5)) && (date >= 23)) && (date <= 29)) || ((month == 7) && (date == 3))) || ((month == 12) && (date == 24))))
   {
      return 210;
   }
   return 390;
}

int sd_london_session_length(int day)
{
   int w = sd_weekday(day);
   if(((w == 0) || (w == 6)))
   {
      return 0;
   }
   int year = (sd_date_of(day) / 10000);
   int month = ((sd_date_of(day) / 100) % 100);
   int date = (sd_date_of(day) % 100);
   if(((month == 1) && ((date == 1) || ((w == 1) && (date <= 3)))))
   {
      return 0;
   }
   if(((month == 12) && (((date == 25) || (date == 26)) || (((date == 27) || (date == 28)) && (w <= 2)))))
   {
      return 0;
   }
   if(((day == (sd_easter(year) - 2)) || (day == (sd_easter(year) + 1))))
   {
      return 0;
   }
   if(((w == 1) && (((month == 5) && ((date <= 7) || (date >= 25))) || ((month == 8) && (date >= 25)))))
   {
      return 0;
   }
   if(((month == 12) && (((date == 24) || (date == 31)) || ((w == 5) && ((((date == 22) || (date == 23)) || (date == 29)) || (date == 30))))))
   {
      return 270;
   }
   return 510;
}

int sd_london(int utc)
{
   int year = (sd_date_of((utc / 1440)) / 10000);
   int march = sd_day_of(year, 3, 31);
   int october = sd_day_of(year, 10, 31);
   if(((utc >= (((march - sd_weekday(march)) * 1440) + 60)) && (utc < (((october - sd_weekday(october)) * 1440) + 60))))
   {
      return (utc + 60);
   }
   return utc;
}

int sd_new_york(int utc)
{
   int winter = (utc - 300);
   int year = (sd_date_of((winter / 1440)) / 10000);
   int march = sd_day_of(year, 3, 1);
   int november = sd_day_of(year, 11, 1);
   int from = ((((march + ((7 - sd_weekday(march)) % 7)) + 7) * 1440) + 120);
   int to = (((november + ((7 - sd_weekday(november)) % 7)) * 1440) + 60);
   if(((winter >= from) && (winter < to)))
   {
      return (winter + 60);
   }
   return winter;
}

int sd_from_new_york(int time)
{
   if((sd_new_york((time + 300)) == time))
   {
      return (time + 300);
   }
   return (time + 240);
}

void sd_trading_day(const int &times[], int bar_minutes, bool in_london, int &session[], bool &over[], int &days[])
{
   for(int i = 0, i_end = ArraySize(times); i < i_end; i++)
   {
      int here = sd_new_york(times[i]);
      int there = sd_london(times[i]);
      days[i] = ((here + 420) / 1440);
      int since = (in_london ? ((there % 1440) - 480) : ((here % 1440) - 570));
      int length = (in_london ? sd_london_session_length((there / 1440)) : sd_session_length((here / 1440)));
      bool inside = ((since >= 0) && (since < length));
      session[i] = (inside ? since : (-1));
      over[i] = ((!inside) || (since >= (length - (2 * bar_minutes))));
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
int sd_operand(int kind, int period, double number, const double &opens[], const double &highs[], const double &lows[], const double &closes[], const int &session[], const int &days[], double &out[])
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
   if((kind == 10))
   {
      sd_opening_range(highs, session, period, true, out);
   }
   else
   if((kind == 11))
   {
      sd_opening_range(lows, session, period, false, out);
   }
   else
   if((kind == 12))
   {
      sd_previous_day(highs, days, true, out);
   }
   else
   if((kind == 13))
   {
      sd_previous_day(lows, days, false, out);
   }
   else
   if((kind == 14))
   {
      sd_bollinger(closes, period, number, out);
      ready = (period - 1);
   }
   else
   if((kind == 15))
   {
      sd_bollinger(closes, period, (-number), out);
      ready = (period - 1);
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

bool sd_missing(int kind, double value)
{
   return (((kind >= 10) && (kind <= 13)) && (value == 0.0));
}

void sd_rules(const double &opens[], const double &highs[], const double &lows[], const double &closes[], const int &parts[], const int &left_kinds[], const int &left_periods[], const double &left_numbers[], const int &comparisons[], const int &right_kinds[], const int &right_periods[], const double &right_numbers[], double stop_pct, double target_pct, const int &session[], const bool &over[], const int &days[], bool day_trade, bool can_short, int &out[])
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
      int left_ready = sd_operand(left_kinds[c], left_periods[c], left_numbers[c], opens, highs, lows, closes, session, days, left);
      int right_ready = sd_operand(right_kinds[c], right_periods[c], right_numbers[c], opens, highs, lows, closes, session, days, right);
      for(int i = 0, i_end = len; i < i_end; i++)
      {
         bool holds = false;
         bool waits = (sd_missing(left_kinds[c], left[i]) || sd_missing(right_kinds[c], right[i]));
         if((((i >= left_ready) && (i >= right_ready)) && (!waits)))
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
            if(((((i > left_ready) && (i > right_ready)) && (!sd_missing(left_kinds[c], left[(i - 1)]))) && (!sd_missing(right_kinds[c], right[(i - 1)]))))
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
   bool opened = false;
   for(int i = 0, i_end = len; i < i_end; i++)
   {
      if((((i == 0) || (session[i] < 0)) || (session[i] <= session[(i - 1)])))
      {
         opened = false;
      }
      bool may_open = ((!day_trade) || ((!over[i]) && (!opened)));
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
         if((((day_trade && over[i]) || ((current == 1) && close_long[i])) || ((current == (-1)) && close_short[i])))
         {
            current = 0;
         }
      }
      bool buys = (((may_open && open_long[i]) && (!close_long[i])) && (stopped != 1));
      bool sells = ((((may_open && can_short) && open_short[i]) && (!close_short[i])) && (stopped != (-1)));
      if(((buys && (!sells)) && (current != 1)))
      {
         current = 1;
         opened = true;
         entry = closes[i];
      }
      else
      if(((sells && (!buys)) && (current != (-1))))
      {
         current = (-1);
         opened = true;
         entry = closes[i];
      }
      out[i] = current;
   }
}

