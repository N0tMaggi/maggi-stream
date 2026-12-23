import type { EnhancePreset } from "@maggi-stream/core";
import { Upload } from "lucide-react";
import { useRef } from "react";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { addPresets } from "./pictureStore.ts";
import { readPresetFile } from "./presetFile.ts";

export function ImportPresetsButton({ onImported }: { onImported?(presets: EnhancePreset[]): void }) {
  const input = useRef<HTMLInputElement>(null);
  const toast = useToast();

  const importFile = async (file: File) => {
    try {
      const presets = await readPresetFile(file);
      addPresets(presets);
      onImported?.(presets);
      toast(presets.length === 1 ? `Imported ${presets[0]?.name}` : `Imported ${presets.length} presets`);
    } catch (error) {
      toast(error instanceof Error ? error.message : "The file could not be read.");
    }
  };

  return (
    <>
      <input
        ref={input}
        type="file"
        accept="application/json,.json"
        aria-label="Preset file"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          // Allows choosing the same file again.
          event.target.value = "";
          if (file) void importFile(file);
        }}
      />
      <Button onClick={() => input.current?.click()}><Upload />Import</Button>
    </>
  );
}
