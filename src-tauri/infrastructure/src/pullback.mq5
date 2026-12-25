   double vwap[];
   ArrayResize(vwap, count);
   sd_vwap_pullback(opens, highs, lows, closes, volumes, days, PeriodSeconds() / 60, {SIDES}, {BIAS}, {TARGET_R}, Can_short, vwap, stances);
