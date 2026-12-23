import { BUILT_IN_PRESETS, DEFAULT_ENHANCE, presetSettings, type EnhancePreset } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Columns2, Copy, Download, Pencil, RotateCcw, Save, Trash2, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button, IconButton } from "../../ui/Button.tsx";
import { Select, type SelectOption } from "../../ui/Select.tsx";
import { WindowControlsSpace } from "../window/WindowControls.tsx";
import { ControlRow } from "./ControlRow.tsx";
import { compareReason, customEngineProblem, disabledReason, sharedReason, visibleGroups } from "./controls.ts";
import { ImportPresetsButton } from "./ImportPresetsButton.tsx";
import { changePreset, useOwnPresets, type PictureScope } from "./pictureStore.ts";
import { PresetDialogs, type PresetTask } from "./PresetDialogs.tsx";
import { downloadPresets } from "./presetFile.ts";
import type { PictureControls } from "./usePicture.ts";

interface Props {
  picture: PictureControls;
  comparing: boolean;
  onCompare(on: boolean): void;
  onCopy(): void;
  onReset(): void;
  onClose(): void;
}

export function PicturePanel({ picture, comparing, onCompare, onCopy, onReset, onClose }: Props) {
  const [task, setTask] = useState<PresetTask | null>(null);
  const { settings, capabilities } = picture;
  const compareProblem = compareReason(settings, capabilities);
  const panel = useRef<HTMLElement>(null);

  // Keyboard users continue inside the panel and get back to where they were.
  useEffect(() => {
    const previous = document.activeElement;
    panel.current?.focus();
    return () => {
      if (previous instanceof HTMLElement) previous.focus();
    };
  }, []);

  return (
    <aside
      ref={panel}
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key === "Escape" && event.currentTarget.contains(event.target as Node)) onClose();
      }}
      aria-label="Picture settings"
      className="absolute inset-y-0 right-0 z-30 flex w-(--panel-width) flex-col border-l border-line bg-surface outline-none max-sm:inset-x-0 max-sm:top-auto max-sm:h-[58dvh] max-sm:w-auto max-sm:rounded-t-xl max-sm:border-t max-sm:border-l-0"
    >
      <header className="flex h-14 shrink-0 items-center gap-1 border-b border-line pr-2 pl-4">
        <h2 className="flex-1 font-semibold tracking-tight">Picture</h2>
        <IconButton label={compareProblem ?? "Compare split view"} active={comparing} disabled={compareProblem !== null} onClick={() => onCompare(!comparing)}>
          <Columns2 />
        </IconButton>
        <IconButton label="Copy settings" onClick={onCopy}><Copy /></IconButton>
        <IconButton label="Reset picture" onClick={onReset}><RotateCcw /></IconButton>
        <IconButton label="Close picture settings" onClick={onClose}><X /></IconButton>
        <WindowControlsSpace className="-mr-2 ml-1 border-l border-line max-sm:hidden" />
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pb-6">
        <Presets picture={picture} onTask={setTask} />
        <EngineNotice picture={picture} />
        {visibleGroups(capabilities).map((group) => {
          const reason = sharedReason(group.controls, settings, capabilities);
          return (
            <section key={group.id} aria-label={group.label} className="border-t border-line pt-4 pb-2">
              <h3 className="text-sm font-semibold">{group.label}</h3>
              {reason && <p className="mt-1 text-xs text-muted">{reason}</p>}
              {group.controls.map((control) => {
                const problem = disabledReason(control.key, settings, capabilities);
                return (
                  <ControlRow
                    key={control.key}
                    control={control}
                    value={settings[control.key]}
                    resetValue={{ ...DEFAULT_ENHANCE, ...picture.preset?.settings }[control.key]}
                    disabled={problem !== null}
                    reason={reason ? null : problem}
                    onChange={(value) => picture.setValue(control.key, value)}
                  />
                );
              })}
            </section>
          );
        })}
      </div>
      <PresetDialogs task={task} onClose={() => setTask(null)} />
    </aside>
  );
}

const SCOPES: Record<PictureScope, string> = { title: "This title", series: "This series", everywhere: "All titles" };

function Presets({ picture, onTask }: { picture: PictureControls; onTask(task: PresetTask): void }) {
  const own = useOwnPresets();
  const selected = picture.preset && !picture.preset.builtIn ? picture.preset : null;
  const scopes: SelectOption<PictureScope>[] = (["title", "series", "everywhere"] as const)
    .filter((scope) => scope !== "series" || picture.hasSeries)
    .map((scope) => ({ value: scope, label: SCOPES[scope] }));

  return (
    <section aria-label="Presets" className="grid gap-3 py-4">
      <ul className="flex flex-wrap gap-1.5">
        {[...BUILT_IN_PRESETS, ...own].map((preset) => (
          <li key={preset.id}><PresetChip preset={preset} picture={picture} /></li>
        ))}
      </ul>
      <p className="text-xs text-muted">
        {picture.changed ? `Changed from ${picture.preset?.name}.` : (picture.preset?.description ?? "Your own values without a preset.")}
      </p>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => onTask({ kind: "create", settings: picture.settings, onCreated: picture.applyPreset })}>
          <Save />Save as preset
        </Button>
        <ImportPresetsButton
          onImported={([first, ...rest]) => {
            if (first && rest.length === 0) picture.applyPreset(first);
          }}
        />
      </div>
      {selected && (
        <div className="flex items-center gap-1">
          <span className="flex-1 truncate text-sm">{selected.name}</span>
          {picture.changed && (
            <IconButton label={`Save changes to ${selected.name}`} onClick={() => changePreset(selected.id, { settings: presetSettings(picture.settings) })}><Save /></IconButton>
          )}
          <IconButton label={`Rename ${selected.name}`} onClick={() => onTask({ kind: "rename", preset: selected })}><Pencil /></IconButton>
          <IconButton label={`Export ${selected.name}`} onClick={() => downloadPresets([selected])}><Download /></IconButton>
          <IconButton label={`Delete ${selected.name}`} onClick={() => onTask({ kind: "delete", preset: selected })}><Trash2 /></IconButton>
        </div>
      )}
      <div className="flex items-center justify-between gap-3">
        <span className="text-sm">Remember for</span>
        <Select label="Remember for" value={picture.scope} options={scopes} onChange={picture.setScope} />
      </div>
    </section>
  );
}

function PresetChip({ preset, picture }: { preset: EnhancePreset; picture: PictureControls }) {
  const selected = picture.preset?.id === preset.id;
  return (
    <button
      type="button"
      aria-pressed={selected}
      title={preset.description}
      onClick={() => picture.applyPreset(preset)}
      className={clsx(
        "h-8 rounded-full border px-3 text-sm transition-colors",
        selected ? "border-accent text-accent" : "border-border hover:bg-raised",
      )}
    >
      {preset.name}
    </button>
  );
}

/** What the viewer has to know about the engine and cannot see in the controls. */
function EngineNotice({ picture: { settings, capabilities, setValue } }: { picture: PictureControls }) {
  const problem = customEngineProblem(capabilities);
  if (problem) {
    return settings.engine === "custom" ? <Notice>{`${problem} Only the picture format still applies.`}</Notice> : null;
  }
  if (settings.engine === "custom") return null;
  return (
    <Notice>
      <p>
        {capabilities.target === "webgpu"
          ? "In Driver mode, RTX Video works only if you switch it on in the NVIDIA app, and this site cannot detect whether it is active."
          : "Cleanup, sharpening, film grain and color need the Custom engine."}
      </p>
      <Button onClick={() => setValue("engine", "custom")} className="mt-2.5">Switch to Custom</Button>
    </Notice>
  );
}

function Notice({ children }: { children: ReactNode }) {
  return <div className="mb-4 rounded-lg border border-border bg-bg p-3 text-xs leading-relaxed">{children}</div>;
}
