import type { EnhancePreset } from "@maggi-stream/core";
import { Upload } from "lucide-react";
import { useRef } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { addPresets } from "./pictureStore.ts";
import { PresetFileError, readPresetFile } from "./presetFile.ts";

export function ImportPresetsButton({ onImported }: { onImported?(presets: EnhancePreset[]): void }) {
  const input = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const { t } = useLocale();

  const importFile = async (file: File) => {
    try {
      const presets = await readPresetFile(file);
      addPresets(presets);
      onImported?.(presets);
      const [first, ...others] = presets;
      toast(first && others.length === 0 ? t.presets.importedOne(first.name) : t.presets.importedMany(presets.length));
    } catch (error) {
      toast(t.presets.fileProblems[error instanceof PresetFileError ? error.problem : "unreadable"]);
    }
  };

  return (
    <>
      <input
        ref={input}
        type="file"
        accept="application/json,.json"
        aria-label={t.presets.file}
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          // Allows choosing the same file again.
          event.target.value = "";
          if (file) void importFile(file);
        }}
      />
      <Button onClick={() => input.current?.click()}><Upload />{t.presets.import}</Button>
    </>
  );
}
