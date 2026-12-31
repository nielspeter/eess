import { defineConfig } from 'vitepress'

export default defineConfig({
  title: 'eess',
  description:
    'Architecture guardrails for AI coding agents — deterministic gates that ground the agent loop; drift fails the build',
  base: '/eess/',

  themeConfig: {
    nav: [
      { text: 'Guide', link: '/getting-started' },
      { text: 'API', link: '/api-reference' },
      { text: 'Dialects', link: '/mermaid' },
      { text: 'GitHub', link: 'https://github.com/NielsPeter/eess' },
    ],

    sidebar: [
      {
        text: 'Introduction',
        items: [
          { text: 'What is eess?', link: '/what-is-eess' },
          { text: 'The Manifesto', link: '/manifesto' },
          { text: 'Tests Cannot Lie', link: '/tests-cannot-lie' },
          { text: 'Agent Integration', link: '/agent-integration' },
          { text: 'Calculator Walkthrough', link: '/eess-walkthrough-calculator' },
          { text: 'eess as a Harness', link: '/eess-as-a-harness' },
          { text: 'Getting Started', link: '/getting-started' },
          { text: 'What to Check', link: '/what-to-check' },
        ],
      },
      {
        // Its own group, not part of Introduction. A brand-new reader walks
        // Introduction top to bottom, and a migration page is useless to someone
        // installing fresh — while the release convention guarantees more of
        // them arrive every time a train carries breaks.
        text: 'Releases & migration',
        items: [
          { text: 'Migrating to 2.0', link: '/migrating-to-2.0' },
          { text: 'Migrating to 1.0', link: '/migrating-to-1.0' },
          { text: 'Migrating to 0.22', link: '/migrating-to-0.22' },
          { text: 'Migrating to 0.17', link: '/migrating-to-0.17' },
          { text: 'Migrating to 0.15', link: '/migrating-to-0.15' },
          { text: 'Migrating to 0.14', link: '/migrating-to-0.14' },
          { text: 'Migrating to 0.13', link: '/migrating-to-0.13' },
          { text: 'Migrating to 0.12', link: '/migrating-to-0.12' },
          { text: 'Migrating to 0.10', link: '/migrating-to-0.10' },
          { text: 'Migrating to 0.9', link: '/migrating-to-0.9' },
          { text: 'Migrating to 0.8', link: '/migrating-to-0.8' },
          { text: 'Migrating to 0.7', link: '/migrating-to-0.7' },
          { text: 'Migrating to eess-ts 0.6', link: '/migrating-to-eess-ts-0.6' },
          { text: 'Migrating to v0.5', link: '/migrating-to-0.5' },
          { text: 'Migrating from ts-archunit', link: '/migrating-from-ts-archunit' },
        ],
      },
      {
        text: 'Guide',
        items: [
          { text: 'Core Concepts', link: '/core-concepts' },
          { text: 'Module Rules', link: '/modules' },
          { text: 'Class Rules', link: '/classes' },
          { text: 'Function Rules', link: '/functions' },
          { text: 'Type Rules', link: '/types' },
          { text: 'Body Analysis', link: '/body-analysis' },
          { text: 'Call Rules', link: '/calls' },
          { text: 'JSX Element Rules', link: '/jsx' },
          { text: 'Pattern Templates', link: '/patterns' },
          { text: 'Slices & Layers', link: '/slices' },
          { text: 'Cross-Project Validation', link: '/cross-project' },
          { text: 'Cross-Layer Validation', link: '/cross-layer' },
          { text: 'Smell Detection', link: '/smell-detection' },
          { text: 'GraphQL Rules', link: '/graphql' },
          { text: 'Standard Rules', link: '/standard-rules' },
          { text: 'Architecture Presets', link: '/presets' },
          { text: 'Recipes', link: '/recipes' },
          { text: 'Metrics', link: '/metrics' },
          { text: 'Custom Rules', link: '/custom-rules' },
          { text: 'Violation Reporting', link: '/violation-reporting' },
        ],
      },
      {
        text: 'Reference',
        items: [
          { text: 'CLI', link: '/cli' },
          { text: 'Explain Command', link: '/explain' },
          { text: 'API Reference', link: '/api-reference' },
        ],
      },
      {
        text: 'The eess family',
        items: [
          { text: 'Mermaid dialect (eess-mermaid)', link: '/mermaid' },
          { text: 'Markdown dialect (eess-md)', link: '/markdown' },
          { text: 'Python dialect (eess-py), Beta', link: '/python' },
          { text: 'Cross-validation (eess-crossvalidate)', link: '/crossvalidate' },
          { text: 'eess validates eess', link: '/dogfooding' },
        ],
      },
    ],

    search: {
      provider: 'local',
    },

    footer: {
      message: 'Released under the MIT License.',
    },
  },
})
