// @expect {"success":false,"diagnostics":[{"code":2322,"line":7,"column":50}]}
interface User {
  name: string;
  profile: { age: number; email: string };
}
async function run() {
  const user: User = { name: "Alice", profile: { age: "thirty", email: "alice@example.com" } };
  return user;
}
