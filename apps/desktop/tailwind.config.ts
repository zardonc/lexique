import type { Config } from 'tailwindcss';

export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        background: 'var(--lx-bg)', foreground: 'var(--lx-text)',
        surface: 'var(--lx-surface)', muted: 'var(--lx-muted)',
        primary: 'var(--lx-primary)', 'primary-foreground': 'var(--lx-on-primary)',
        accent: 'var(--lx-primary-container)', 'accent-foreground': 'var(--lx-on-primary-container)',
        border: 'var(--lx-border)',
      },
      borderRadius: { md: 'var(--lx-radius-sm)', lg: 'var(--lx-radius-md)', xl: 'var(--lx-radius-lg)' },
      fontFamily: { sans: ['var(--lx-font-ui)'], serif: ['var(--lx-font-serif)'], mono: ['var(--lx-font-mono)'] },
    },
  },
} satisfies Config;
