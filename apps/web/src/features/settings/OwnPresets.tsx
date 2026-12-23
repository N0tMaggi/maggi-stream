import { Download, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button, IconButton } from "../../ui/Button.tsx";
import { ImportPresetsButton } from "../enhance/ImportPresetsButton.tsx";
import { useOwnPresets } from "../enhance/pictureStore.ts";
import { PresetDialogs, type PresetTask } from "../enhance/PresetDialogs.tsx";
import { downloadPresets } from "../enhance/presetFile.ts";

export function OwnPresets() {
  const presets = useOwnPresets();
  const [task, setTask] = useState<PresetTask | null>(null);
  return (
    <div className="p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="text-sm font-medium">Own presets</h3>
        <div className="flex gap-2">
          <ImportPresetsButton />
          {presets.length > 0 && <Button onClick={() => downloadPresets(presets)}><Download />Export all</Button>}
        </div>
      </div>
      {presets.length === 0 ? (
        <p className="mt-2 text-sm text-muted">None yet. Change the picture while a title plays, then choose Save as preset.</p>
      ) : (
        <ul className="mt-3 divide-y divide-line rounded-lg border border-line bg-bg">
          {presets.map((preset) => (
            <li key={preset.id} className="flex items-center gap-1 py-1.5 pr-1.5 pl-3">
              <span className="min-w-0 flex-1 truncate text-sm">{preset.name}</span>
              <IconButton label={`Rename ${preset.name}`} onClick={() => setTask({ kind: "rename", preset })}><Pencil /></IconButton>
              <IconButton label={`Export ${preset.name}`} onClick={() => downloadPresets([preset])}><Download /></IconButton>
              <IconButton label={`Delete ${preset.name}`} onClick={() => setTask({ kind: "delete", preset })}><Trash2 /></IconButton>
            </li>
          ))}
        </ul>
      )}
      <PresetDialogs task={task} onClose={() => setTask(null)} />
    </div>
  );
}
