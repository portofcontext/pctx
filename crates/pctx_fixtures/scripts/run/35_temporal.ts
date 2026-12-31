// @expect {"success":true,"output":{"plain":"2026-11-05","dstGap":"2026-03-08T03:30:00-04:00[America/New_York]","until":"P1M1D","now":"number"}}
async function run() {
  const T = (globalThis as any).Temporal;
  return {
    plain: T.PlainDate.from("2026-10-05").add({ months: 1 }).toString(),
    dstGap: T.ZonedDateTime.from("2026-03-08T01:30[America/New_York]").add({ hours: 1 }).toString(),
    until: T.PlainDate.from("2026-01-31").until("2026-03-01", { largestUnit: "month" }).toString(),
    now: typeof T.Now.instant().epochMilliseconds,
  };
}
