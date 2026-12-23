import type { EnhancePreset, EnhanceSettings } from "@maggi-stream/core";
import { useState, type FormEvent } from "react";
import { useLocale } from "../../i18n/locale.ts";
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
  const { t } = useLocale();
  const onOpenChange = (open: boolean) => {
    if (!open) onClose();
  };
  if (!task) return null;
  if (task.kind === "delete") {
    return (
      <Dialog open onOpenChange={onOpenChange} title={t.presets.deleteTitle(task.preset.name)} description={t.presets.deleteHint}>
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button
            className="border-danger! text-danger-text"
            onClick={() => {
              deletePreset(task.preset.id);
              onClose();
            }}
          >
            {t.presets.deleteSubmit}
          </Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog open onOpenChange={onOpenChange} title={task.kind === "create" ? t.presets.save : t.presets.rename}>
      <NameForm task={task} onClose={onClose} />
    </Dialog>
  );
}

function NameForm({ task, onClose }: { task: Exclude<PresetTask, { kind: "delete" }>; onClose(): void }) {
  const [name, setName] = useState(task.kind === "rename" ? task.preset.name : "");
  const toast = useToast();
  const { t } = useLocale();
  const label = task.kind === "create" ? t.presets.saveSubmit : t.presets.rename;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (task.kind === "rename") {
      changePreset(task.preset.id, { name: name.trim() });
    } else {
      const preset = createPreset(name, task.settings);
      if (!preset) return;
      task.onCreated(preset);
      toast(t.presets.saved(preset.name));
    }
    onClose();
  };

  return (
    <form onSubmit={submit} className="grid gap-4">
      <TextField label={t.presets.name} value={name} onChange={(event) => setName(event.target.value)} maxLength={MAX_PRESET_NAME} required autoFocus />
      <div className="flex justify-end gap-2">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button type="submit" variant="primary" disabled={!name.trim()}>{label}</Button>
      </div>
    </form>
  );
}
