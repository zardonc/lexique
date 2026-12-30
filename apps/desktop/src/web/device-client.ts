let worker: Promise<ServiceWorkerRegistration> | undefined;

async function lifecycleWorker() {
  worker ??= (async () => {
    if (!('serviceWorker' in navigator)) throw new Error('Temporary device lifecycle requires service workers.');
    await navigator.serviceWorker.register('/sw.js', { updateViaCache: 'none' });
    const registration = await navigator.serviceWorker.ready;
    if (!registration.active) throw new Error('Device lifecycle worker is unavailable.');
    if (!navigator.serviceWorker.controller) await new Promise<void>((resolve) => {
      navigator.serviceWorker.addEventListener('controllerchange', () => resolve(), { once: true });
    });
    return registration;
  })();
  const active = (await worker).active;
  if (!active) throw new Error('Device lifecycle worker is unavailable.');
  return active;
}

export async function deviceClient<T extends string | boolean>(type: 'LEXIQUE_SESSION_CLIENT' | 'LEXIQUE_SESSION_ACTIVE', sentinel?: string): Promise<T> {
  const active = await lifecycleWorker();
  return new Promise((resolve, reject) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = (event: MessageEvent<{ readonly value: T; readonly error?: string }>) => {
      channel.port1.close();
      if (event.data.error) reject(new Error(event.data.error)); else resolve(event.data.value);
    };
    active.postMessage({ type, sentinel }, [channel.port2]);
  });
}
