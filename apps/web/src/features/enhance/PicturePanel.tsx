import { BUILT_IN_PRESETS, DEFAULT_ENHANCE, presetSettings, type EnhancePreset, type PictureSize } from "@maggi-stream/core";
import { clsx } from "clsx";
import { Columns2, Copy, Download, Pencil, RotateCcw, Save, Trash2, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { Button, IconButton } from "../../ui/Button.tsx";
import { Select, type SelectOption } from "../../ui/Select.tsx";
import { WindowControlsSpace } from "../window/WindowControls.tsx";
import { ControlRow } from "./ControlRow.tsx";
import { compareReason, customEngineProblem, disabledReason, sharedReason, visibleGroups } from "./controls.ts";
import { ImportPresetsButton } from "./ImportPresetsButton.tsx";
import { changePreset, useOwnPresets, type PictureScope } from "./pictureStore.ts";
import { PictureSizeText } from "./PictureSizeText.tsx";
import { PresetDialogs, type PresetTask } from "./PresetDialogs.tsx";
import { downloadPresets } from "./presetFile.ts";
import type { PictureControls } from "./usePicture.ts";

interface Props {
  picture: PictureControls;
  /** What the picture is calculated to, `null` without one. */
  size: PictureSize | null;
  comparing: boolean;
  onCompare(on: boolean): void;
  onCopy(): void;
  onReset(): void;
  onClose(): void;
}

export function PicturePanel({ picture, size, comparing, onCompare, onCopy, onReset, onClose }: Props) {
  const { t, pictureText } = useLocale();
  const [task, setTask] = useState<PresetTask | null>(null);
  const { settings, capabilities } = picture;
  const compareProblem = compareReason(capabilities);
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
      aria-label={t.picture.settings}
      className="absolute inset-y-0 right-0 z-30 flex w-(--panel-width) flex-col border-l border-line bg-surface outline-none max-sm:inset-x-0 max-sm:top-auto max-sm:h-[58dvh] max-sm:w-auto max-sm:rounded-t-xl max-sm:border-t max-sm:border-l-0"
    >
      <header className="flex h-14 shrink-0 items-center gap-1 border-b border-line pr-2 pl-4">
        <h2 className="flex-1 font-semibold tracking-tight">{t.picture.title}</h2>
        <IconButton label={compareProblem ? t.picture.reasons[compareProblem] : t.picture.compare} active={comparing} disabled={compareProblem !== null} onClick={() => onCompare(!comparing)}>
          <Columns2 />
        </IconButton>
        <IconButton label={t.picture.copySettings} onClick={onCopy}><Copy /></IconButton>
        <IconButton label={t.picture.reset} onClick={onReset}><RotateCcw /></IconButton>
        <IconButton label={t.picture.closeSettings} onClick={onClose}><X /></IconButton>
        <WindowControlsSpace className="-mr-2 ml-1 border-l border-line max-sm:hidden" />
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pb-6">
        <Presets picture={picture} onTask={setTask} />
        <EngineNotice picture={picture} />
        {visibleGroups(capabilities).map((group) => {
          const reason = sharedReason(group.controls, settings, capabilities);
          const { label } = pictureText.group(group.id);
          return (
            <section key={group.id} aria-label={label} className="border-t border-line pt-4 pb-2">
              <div className="flex items-baseline justify-between gap-3">
                <h3 className="text-sm font-semibold">{label}</h3>
                {group.id === "scaling" && size && <PictureSizeText picture={size} />}
              </div>
              {reason && <p className="mt-1 text-xs text-muted">{t.picture.reasons[reason]}</p>}
              {group.controls.map((control) => {
                const problem = disabledReason(control.key, settings, capabilities);
                return (
                  <ControlRow
                    key={control.key}
                    control={control}
                    value={settings[control.key]}
                    resetValue={{ ...DEFAULT_ENHANCE, ...picture.preset?.settings }[control.key]}
                    disabled={problem !== null}
                    reason={reason || !problem ? null : t.picture.reasons[problem]}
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

function Presets({ picture, onTask }: { picture: PictureControls; onTask(task: PresetTask): void }) {
  const { t, pictureText } = useLocale();
  const own = useOwnPresets();
  const selected = picture.preset && !picture.preset.builtIn ? picture.preset : null;
  const scopes: SelectOption<PictureScope>[] = (["title", "series", "everywhere"] as const)
    .filter((scope) => scope !== "series" || picture.hasSeries)
    .map((scope) => ({ value: scope, label: t.picture.scopes[scope] }));

  const { preset } = picture;
  const { name, description } = preset ? pictureText.preset(preset) : { name: "", description: t.presets.ownValues };

  return (
    <section aria-label={t.presets.list} className="grid gap-3 py-4">
      <ul className="flex flex-wrap gap-1.5">
        {[...BUILT_IN_PRESETS, ...own].map((preset) => (
          <li key={preset.id}><PresetChip preset={preset} picture={picture} /></li>
        ))}
      </ul>
      <p className="text-xs text-muted">
        {picture.changed ? t.presets.changedFrom(name) : (description ?? t.presets.ownPreset)}
      </p>
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => onTask({ kind: "create", settings: picture.settings, onCreated: picture.applyPreset })}>
          <Save />{t.presets.save}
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
            <IconButton label={t.presets.saveChanges(selected.name)} onClick={() => changePreset(selected.id, { settings: presetSettings(picture.settings) })}><Save /></IconButton>
          )}
          <IconButton label={t.presets.renameOf(selected.name)} onClick={() => onTask({ kind: "rename", preset: selected })}><Pencil /></IconButton>
          <IconButton label={t.presets.exportOf(selected.name)} onClick={() => downloadPresets([selected])}><Download /></IconButton>
          <IconButton label={t.presets.deleteOf(selected.name)} onClick={() => onTask({ kind: "delete", preset: selected })}><Trash2 /></IconButton>
        </div>
      )}
      <div className="flex items-center justify-between gap-3">
        <span className="text-sm">{t.picture.rememberFor}</span>
        <Select label={t.picture.rememberFor} value={picture.scope} options={scopes} onChange={picture.setScope} />
      </div>
    </section>
  );
}

function PresetChip({ preset, picture }: { preset: EnhancePreset; picture: PictureControls }) {
  const { t, pictureText } = useLocale();
  const { name, description } = pictureText.preset(preset);
  const selected = picture.preset?.id === preset.id;
  return (
    <button
      type="button"
      aria-pressed={selected}
      title={description ?? t.presets.ownPreset}
      onClick={() => picture.applyPreset(preset)}
      className={clsx(
        "h-8 rounded-full border px-3 text-sm transition-colors",
        selected ? "border-accent text-accent" : "border-border hover:bg-raised",
      )}
    >
      {name}
    </button>
  );
}

/** What the viewer has to know about the engine and cannot see in the controls. */
function EngineNotice({ picture: { settings, capabilities, setValue } }: { picture: PictureControls }) {
  const { t } = useLocale();
  const problem = customEngineProblem(capabilities);
  if (problem) {
    return settings.engine === "custom" ? <Notice>{t.picture.onlyFormat(t.picture.reasons[problem])}</Notice> : null;
  }
  if (settings.engine === "custom") return null;
  return (
    <Notice>
      <p>
        {capabilities.target === "webgpu"
          ? t.picture.driverNoticeWeb
          : t.picture.driverNoticeDesktop}
      </p>
      <Button onClick={() => setValue("engine", "custom")} className="mt-2.5">{t.picture.switchToCustom}</Button>
    </Notice>
  );
}

function Notice({ children }: { children: ReactNode }) {
  return <div className="mb-4 rounded-lg border border-border bg-bg p-3 text-xs leading-relaxed">{children}</div>;
}
