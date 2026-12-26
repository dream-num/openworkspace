import amamo from "@amamo/oxlint-config";

const config = amamo({
  node: true,
  react: true,
  tailwindcss: { entryPoint: "modules/office/client/comparison/compare.css" },
  ignores: ["platform/client-core/src/ui/icons/**", "platform/{core,server-core}/src/license.ts"],
});

// Match the only @source in the comparison stylesheet without changing the preset's rules.
export default {
  ...config,
  extends: config.extends?.map((preset) =>
    preset.settings?.tailwindcss
      ? {
          overrides: [
            { files: ["modules/office/client/comparison/viewer/**"], jsPlugins: preset.jsPlugins, rules: preset.rules },
          ],
        }
      : preset,
  ),
};
