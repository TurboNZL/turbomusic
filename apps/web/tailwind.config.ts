import type { Config } from 'tailwindcss';
import turbothemes from 'turbothemes/tailwind';

export default {
  presets: [turbothemes], // the colour names (bg, surface, accent ...), rounded-theme and font-sans come from the themes
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  // corners follow the look (--radius), so a 'rounded-lg' tile is square in Groove and soft in Liquid Glass; rounded-full and rounded-none stay as they are
  theme: { extend: { borderRadius: {
    sm: 'min(calc(var(--radius) * 0.3), 4px)', DEFAULT: 'min(calc(var(--radius) * 0.4), 10px)', md: 'min(calc(var(--radius) * 0.6), 12px)',
    lg: 'min(var(--radius), 18px)', xl: 'calc(var(--radius) * 1.2)', '2xl': 'calc(var(--radius) * 1.6)',
  } } },
} satisfies Config;
