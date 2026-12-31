// @expect {"success":true,"output":1,"contains":["late timer fired","late tool {\"text\":\"late\"}"]}
// Work started but not awaited still runs before the result is returned.
async function run() {
  setTimeout(() => console.log("late timer fired"), 50);
  invoke({ name: "ledger__echo", arguments: { text: "late", delay_ms: 50 } }).then((v) => console.log("late tool", JSON.stringify(v)));
  return 1;
}
