import { settingsStore, useSettings } from "../features/settings/store.ts";
import type { LanguageSetting } from "../features/settings/schema.ts";
import { Select, type SelectOption } from "../ui/Select.tsx";
import { useLocale } from "./locale.ts";

export function LanguageSelect({ className }: { className?: string }) {
  const { t } = useLocale();
  const language = useSettings((settings) => settings.language);
  // Every language is written the way its speakers know it.
  const options: SelectOption<LanguageSetting>[] = [
    { value: "system", label: t.language.system },
    { value: "de", label: "Deutsch" },
    { value: "en", label: "English" },
  ];
  return (
    <Select
      label={t.language.label}
      value={language}
      options={options}
      onChange={(next) => settingsStore.update(() => ({ language: next }))}
      className={className}
    />
  );
}
