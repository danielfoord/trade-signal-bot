// Writes this chart's closed bars and the stance the translated rule takes on each, for
// `signaldesk-mql5 check` to compare with the app's own.
#property strict
#property script_show_inputs

#include <SignalDesk.mqh>

input int  Bars_to_check = 1000;
input bool Can_short     = true;

void OnStart()
{
   double closes[];
   datetime times[];
   // From bar 1: bar 0 has not closed. Both arrays run oldest first.
   int count = CopyClose(_Symbol, _Period, 1, Bars_to_check, closes);
   if(count <= 0 || CopyTime(_Symbol, _Period, 1, count, times) != count)
   {
      Print("No history: ", GetLastError());
      return;
   }
   int stances[];
   ArrayResize(stances, count);
   sd_ma_crossover(closes, 20, 50, 14, 70.0, 30.0, Can_short, stances);

   int file = FileOpen("signaldesk-parity.csv", FILE_WRITE | FILE_TXT | FILE_ANSI);
   if(file == INVALID_HANDLE)
   {
      Print("Can't write: ", GetLastError());
      return;
   }
   FileWrite(file, "time,close,stance");
   for(int i = 0; i < count; i++)
      FileWrite(file, StringFormat("%s,%.17g,%d", TimeToString(times[i]), closes[i], stances[i]));
   FileClose(file);
   Print("Wrote ", count, " bars to MQL5/Files/signaldesk-parity.csv");
}
