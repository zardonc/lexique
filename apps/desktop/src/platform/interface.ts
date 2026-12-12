import { z } from 'zod';
import { invoke, isTauri } from '@tauri-apps/api/core';

export const interfacePreferencesSchema = z.object({
  locale: z.enum(['zh', 'en', 'fr']),
  theme: z.enum(['e_ink', 'neo_ink', 'gray_eink']),
}).strict().readonly();

export type InterfacePreferences = z.infer<typeof interfacePreferencesSchema>;

export const interfaceRuntime = {
  async interfacePreferences(preferences?: InterfacePreferences): Promise<InterfacePreferences | null> {
    const valid = preferences === undefined ? null : interfacePreferencesSchema.parse(preferences);
    if (!isTauri()) return null;
    const result = interfacePreferencesSchema.parse(await invoke('interface_preferences', { preferences: valid }));
    if (valid && (result.locale !== valid.locale || result.theme !== valid.theme)) throw new Error('Saved interface preferences differ from the request');
    return result;
  },
};
