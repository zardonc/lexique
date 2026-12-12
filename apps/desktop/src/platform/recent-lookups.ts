import { invoke, isTauri } from '@tauri-apps/api/core';
import { z } from 'zod';

const headwordSchema = z.string().refine((value) => value.trim().length > 0
  && Array.from(value).length <= 200 && !/\p{Cc}/u.test(value));
const historySchema = z.array(headwordSchema).max(10).refine((values) =>
  values.every((value) => value === value.normalize('NFC')) && new Set(values).size === values.length).readonly();
let sessionHistory: readonly string[] = [];

export const recentLookupsRuntime = {
  async recentLookups(headword?: string): Promise<readonly string[]> {
    const valid = headword === undefined ? null : headwordSchema.parse(headword).normalize('NFC');
    if (!isTauri()) {
      if (valid !== null) sessionHistory = [valid, ...sessionHistory.filter((value) => value !== valid)].slice(0, 10);
      return sessionHistory;
    }
    return historySchema.parse(await invoke('dictionary_recent_lookups', { headword: valid }));
  },
};
