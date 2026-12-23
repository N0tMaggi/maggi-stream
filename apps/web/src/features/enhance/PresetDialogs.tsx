import type { EnhancePreset, EnhanceSettings } from "@maggi-stream/core";
import { useState, type FormEvent } from "react";
import { Button } from "../../ui/Button.tsx";
import { Dialog } from "../../ui/Dialog.tsx";
import { TextField } from "../../ui/TextField.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { MAX_PRESET_NAME } from "../settings/schema.ts";
import { changePreset, createPreset, deletePreset } from "./pictureStore.ts";

export type PresetTask =
  | { kind: "create"; settings: EnhanceSettings; onCreated(preset: EnhancePreset): void }
  | { kind: "rename"; preset: EnhancePreset }
  | { kind: "delete"; preset: EnhancePreset };

interface Props {
  task: PresetTask | null;
  onClose(): void;
}

/** The dialogs for own presets, used by the player panel and the settings page. */
export function PresetDialogs({ task, onClose }: Props) {
  const onOpenChange = (open: boolean) => {
    if (!open) onClose();
  };
  if (!task) return null;
  if (task.kind === "delete") {
    return (
      <Dialog open onOpenChange={onOpenChange} title={`Delete ${task.preset.name}?`} description="Titles that use it keep their picture. This cannot be undone.">
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Cancel</Button>
          <Button
            className="border-danger! text-danger-text"
            onClick={() => {
              deletePreset(task.preset.id);
              onClose();
            }}
          >
            Delete preset
          </Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog open onOpenChange={onOpenChange} title={task.kind === "create" ? "Save as preset" : "Rename preset"}>
      <NameForm task={task} onClose={onClose} />
    </Dialog>
  );
}

function NameForm({ task, onClose }: { task: Exclude<PresetTask, { kind: "delete" }>; onClose(): void }) {
  const [name, setName] = useState(task.kind === "rename" ? task.preset.name : "");
  const toast = useToast();
  const label = task.kind === "create" ? "Save preset" : "Rename preset";

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (task.kind === "rename") {
      changePreset(task.preset.id, { name: name.trim() });
    } else {
      const preset = createPreset(name, task.settings);
      if (!preset) return;
      task.onCreated(preset);
      toast(`Saved ${preset.name}`);
    }
    onClose();
  };

  return (
    <form onSubmit={submit} className="grid gap-4">
      <TextField label="Name" value={name} onChange={(event) => setName(event.target.value)} maxLength={MAX_PRESET_NAME} required autoFocus />
      <div className="flex justify-end gap-2">
        <Button onClick={onClose}>Cancel</Button>
        <Button type="submit" variant="primary" disabled={!name.trim()}>{label}</Button>
      </div>
    </form>
  );
}
