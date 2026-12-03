import { z } from 'zod';

export const interfacePreferencesSchema = z.object({
  locale: z.enum(['zh', 'en', 'fr']),
  theme: z.enum(['e_ink', 'neo_ink', 'gray_eink']),
}).strict().readonly();

export type InterfacePreferences = z.infer<typeof interfacePreferencesSchema>;
