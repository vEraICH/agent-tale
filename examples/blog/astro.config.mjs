import { defineConfig } from 'astro/config';
import tailwindcss from '@tailwindcss/vite';
import react from '@astrojs/react';
import agentTale from '@agent-tale/astro-integration';

export default defineConfig({
  site: 'https://example.com',
  // Same as sites/vra-lab: Astro 7 otherwise strips the spaces between inline elements that the
  // theme relies on.
  compressHTML: true,
  integrations: [
    react(),
    agentTale({ contentDir: './content/posts' }),
  ],
  vite: {
    plugins: [tailwindcss()],
  },
});
