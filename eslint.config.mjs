// ESLint for the TypeScript client code (ADR 0001): type-aware typescript-eslint, React hooks,
// and the brand rule from ADR 0004.
import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

const brandLiteral =
  "Literal[value=/Hushfire/], TemplateElement[value.raw=/Hushfire/], JSXText[value=/Hushfire/]";

// docs/coding-standards.md: the app's feature folders in layers. A folder imports only from those
// before it, so features never import each other in a circle. Types generated from Rust are exempt.
const layers = [
  "shared",
  "instance",
  "settings",
  "game",
  "table",
  "board",
  "role-sheet",
  "safety",
  "moderation",
  "account",
  "setups",
  "setup",
  "console",
  "packs",
  "report",
  "profile",
  "spaces",
  "friends",
  "room",
  "messages",
  "directory",
  "history",
  "person",
  "news",
  "in-person",
  "home",
  "shell",
];
const layerRules = layers.slice(0, -1).map((layer, index) => ({
  files: [`apps/web/src/${layer}/**/*.{ts,tsx}`],
  ignores: ["**/*.test.{ts,tsx}"],
  rules: {
    "no-restricted-imports": [
      "error",
      {
        patterns: [
          {
            regex: `^(\\.\\./)+(${layers.slice(index + 1).join("|")})(?!/generated/)(/|$)`,
            message: `${layer}/ can't import from a later layer. Move what's shared to shared/.`,
          },
        ],
      },
    ],
  },
}));

export default tseslint.config(
  {
    ignores: [
      "**/dist/**",
      "**/node_modules/**",
      "**/dev-dist/**",
      "**/test-results/**",
      "**/playwright-report/**",
      "**/pkg/**",
      // Cargo's output, which a build running at the same time changes under ESLint's feet.
      "target/**",
      // Coding agents' folders, including their sessions' worktrees, each checked from inside.
      ".claude/**",
      // The engine's build and its check that the build is current: Node scripts, like scripts/.
      "packages/engine/*.mjs",
      // Written from the Rust types; the type checker still covers it.
      "packages/engine/src/generated/**",
      "apps/web/src/room/generated/**",
      "docs/**",
      "scripts/**",
      "*.config.{js,mjs}",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  {
    files: ["apps/**/*.{ts,tsx}", "packages/**/*.{ts,tsx}"],
    languageOptions: {
      globals: globals.browser,
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
    plugins: { "react-hooks": reactHooks },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "@typescript-eslint/restrict-template-expressions": ["error", { allowNumber: true }],
      "@typescript-eslint/no-confusing-void-expression": ["error", { ignoreArrowShorthand: true }],
      // docs/coding-standards.md: named exports only, and no console in app code.
      "no-restricted-exports": ["error", { restrictDefaultExports: { direct: true } }],
      "no-console": "error",
      eqeqeq: ["error", "always"],
      // ADR 0004: the instance owns the brand. The name comes from config or i18n, never code.
      "no-restricted-syntax": [
        "error",
        {
          selector: brandLiteral,
          message:
            "User-facing text names the instance through config or i18n, not 'Hushfire' (ADR 0004).",
        },
      ],
    },
  },
  {
    // What's on screen. Messages for whoever runs an instance or reads the log are English.
    files: ["apps/**/*.tsx"],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector: brandLiteral,
          message:
            "User-facing text names the instance through config or i18n, not 'Hushfire' (ADR 0004).",
        },
        {
          selector: "CallExpression[callee.property.name='join'][arguments.0.value=', ']",
          message: "Languages join lists differently. Use useList or listIn from shared/formats.",
        },
      ],
    },
  },
  {
    files: [
      "**/*.test.{ts,tsx}",
      "**/e2e/**",
      "**/test/**",
      "**/vite.config.ts",
      "**/vitest.*.ts",
      "**/playwright*.config.ts",
    ],
    rules: {
      "no-restricted-syntax": "off",
      "no-restricted-exports": "off",
      "no-console": "off",
      "@typescript-eslint/no-non-null-assertion": "off",
      "@typescript-eslint/no-explicit-any": "off",
      "@typescript-eslint/no-unsafe-member-access": "off",
      "@typescript-eslint/no-unsafe-assignment": "off",
    },
  },
  ...layerRules,
);
