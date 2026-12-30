export type RatePolicy = 'authorization' | 'token';
export type RateLimit = (key: string, policy: RatePolicy) => Promise<boolean>;

export function memoryRateLimit(now: () => number = Date.now): RateLimit {
  const buckets = new Map<string, { count: number; until: number }>();
  return async (key, policy) => {
    const time = now();
    const limit = policy === 'authorization' ? 10 : 12;
    const name = `${policy}:${key}`;
    const previous = buckets.get(name);
    if (previous && previous.until > time) {
      previous.count++;
      return previous.count <= limit;
    }
    if (buckets.size >= 10_000) {
      for (const [id, bucket] of buckets) if (bucket.until <= time) buckets.delete(id);
      if (buckets.size >= 10_000) return false;
    }
    buckets.set(name, { count: 1, until: time + 60_000 });
    return true;
  };
}
