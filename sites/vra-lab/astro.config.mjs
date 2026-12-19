import { defineConfig, passthroughImageService } from 'astro/config';
import tailwindcss from '@tailwindcss/vite';
import react from '@astrojs/react';
import node from '@astrojs/node';
import agentTale from '@agent-tale/astro-integration';
import { BUILD_NO } from './src/build.ts';

export default defineConfig({
  site: 'https://www.vra-lab.tech',
  adapter: node({ mode: 'standalone' }),
  server: { host: '0.0.0.0' },
  // Security: no server-side image processing (GHSA-26w7-cxv4-gfx2, AVIF via sharp).
  // The site uses no optimized images, so nothing changes for readers.
  image: { service: passthroughImageService() },
  // Astro 7 strips whitespace by JSX rules by default, which removes the spaces between inline
  // elements that the themes rely on (separators, card metadata). Keep HTML rules.
  compressHTML: true,
  markdown: {
    shikiConfig: {
      themes: {
        light: 'github-light',
        dark: 'github-dark',
      },
      defaultColor: false,
    },
  },
  integrations: [
    react(),
    agentTale({ contentDir: './content' }),
  ],
  vite: {
    plugins: [tailwindcss()],
    define: {
      __BUILD_NO__: JSON.stringify(BUILD_NO),
    },
  },
});
