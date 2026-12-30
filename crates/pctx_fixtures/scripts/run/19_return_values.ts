// @expect {"success":true,"output":{"string":"Hello, World!","number":2,"boolean":true,"null":null,"array":[1,2,3,4,5],"nested":{"user":{"name":"Alice","profile":{"age":30,"email":"alice@example.com"}},"settings":{"theme":"dark","notifications":true}}}}
async function run() {
  return {
    string: "Hello, World!",
    number: 1 + 1,
    boolean: true,
    null: null,
    array: [1, 2, 3, 4, 5],
    nested: {
      user: { name: "Alice", profile: { age: 30, email: "alice@example.com" } },
      settings: { theme: "dark", notifications: true },
    },
  };
}
