export function createGenerationQueue(onChange) {
  const waiting = [];
  let running = false;

  async function drain() {
    running = true;
    while (waiting.length) {
      const { task, resolve, reject } = waiting.shift();
      onChange(waiting.length);
      try {
        resolve(await task());
      } catch (error) {
        reject(error);
      }
    }
    running = false;
  }

  return function enqueue(task) {
    return new Promise((resolve, reject) => {
      waiting.push({ task, resolve, reject });
      if (running) onChange(waiting.length);
      else void drain();
    });
  };
}
