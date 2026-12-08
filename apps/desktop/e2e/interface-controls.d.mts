import type { Page } from '@playwright/test';

export function openSettings(page: Page, group?: string): Promise<void>;
export function chooseInterface(page: Page, choice: 'locale' | 'theme', value: string): Promise<void>;
