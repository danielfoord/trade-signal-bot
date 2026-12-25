// The few parts of MQL5 that the generated code uses, for a C++ compiler.
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <string>
#include <vector>
#define input
#define MathMax std::max
#define MathMin std::min
#define MathAbs std::fabs
#define MathSqrt std::sqrt
typedef long datetime;
typedef std::string string;
const double EMPTY_VALUE = 1.7976931348623157e308;
const int INIT_SUCCEEDED = 0, INDICATOR_DATA = 0, PLOT_ARROW = 0, PLOT_EMPTY_VALUE = 0, _Period = 0;
const string _Symbol = "TEST";
int PeriodSeconds() { return 900; }
string EnumToString(int) { return "M15"; }
template<class... T> void Alert(T...) {}
template<class T> bool SetIndexBuffer(int, std::vector<T>&, int) { return true; }
bool PlotIndexSetInteger(int, int, int) { return true; }
bool PlotIndexSetDouble(int, int, double) { return true; }
template<class T> bool ArraySetAsSeries(const std::vector<T>&, bool) { return true; }
template<class T> int ArraySize(const std::vector<T>& v) { return (int)v.size(); }
template<class T> void ArrayResize(std::vector<T>& v, int n) { v.resize(n); }
template<class T, class U> void ArrayInitialize(std::vector<T>& v, U x) { std::fill(v.begin(), v.end(), (T)x); }
template<class T> void ArrayCopy(std::vector<T>& to, const std::vector<T>& from, int, int start, int count) {
  to.assign(from.begin() + start, from.begin() + start + count);
}
