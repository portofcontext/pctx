// @expect {"success":true,"output":5}
async function run() {
  let n = 0;
  await new Promise<void>((resolve) => {
    const id = setInterval(() => {
      n++;
      if (n === 5) {
        clearInterval(id);
        resolve();
      }
    }, 5);
  });
  return n;
}
