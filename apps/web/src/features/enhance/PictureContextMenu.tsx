import { BUILT_IN_PRESETS, type EnhanceControl, type EnhancePreset } from "@maggi-stream/core";
import { Check, ChevronRight } from "lucide-react";
import { ContextMenu } from "radix-ui";
import { useRef, type ReactNode } from "react";
import { useLocale } from "../../i18n/locale.ts";
import { menuContentClass, menuIndicatorClass, menuItemClass, menuLabelClass, menuSeparatorClass } from "../../ui/menuStyles.ts";
import {
  compareReason, disabledReason, formatValue, rangeStops, sharedReason, visibleGroups, type EnhanceValue,
} from "./controls.ts";
import { useOwnPresets } from "./pictureStore.ts";
import type { PictureControls } from "./usePicture.ts";

interface Props {
  picture: PictureControls;
  comparing: boolean;
  onCompare(on: boolean): void;
  statsShown: boolean;
  onStats(on: boolean): void;
  onOpenPanel(): void;
  onCopy(): void;
  onReset(): void;
  onOpenChange(open: boolean): void;
  /** The area that reacts to a right click or a long press. */
  children: ReactNode;
}

export function PictureContextMenu({
  picture, comparing, onCompare, statsShown, onStats, onOpenPanel, onCopy, onReset, onOpenChange, children,
}: Props) {
  const { t, pictureText } = useLocale();
  const own = useOwnPresets();
  const { settings, capabilities } = picture;
  const compareProblem = compareReason(settings, capabilities);
  const pressed = useRef(false);

  return (
    <ContextMenu.Root
      onOpenChange={(open) => {
        pressed.current = false;
        onOpenChange(open);
      }}
    >
      <ContextMenu.Trigger asChild>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content
          className={`menu-sheet ${menuContentClass}`}
          collisionPadding={8}
          aria-label={t.picture.title}
          onPointerDownCapture={() => {
            pressed.current = true;
          }}
          onClickCapture={(event) => {
            // Lifting the finger after a long press clicks the item that appeared below it.
            if (event.isTrusted && !pressed.current) event.stopPropagation();
          }}
        >
          <PresetRadios label={t.picture.preset} presets={BUILT_IN_PRESETS} picture={picture} />
          {own.length > 0 && (
            <Submenu label={t.picture.ownPresets} value={picture.preset && !picture.preset.builtIn ? picture.preset.name : ""}>
              <PresetRadios label={t.picture.ownPresets} presets={own} picture={picture} />
            </Submenu>
          )}
          <ContextMenu.Separator className={menuSeparatorClass} />
          {visibleGroups(capabilities).map((group) => {
            const reason = sharedReason(group.controls, settings, capabilities);
            return (
              <Submenu key={group.id} label={pictureText.group(group.id).label}>
                {reason && <ContextMenu.Label className={menuLabelClass}>{t.picture.reasons[reason]}</ContextMenu.Label>}
                {group.controls.map((control) => (
                  <ControlSubmenu key={control.key} control={control} picture={picture} />
                ))}
              </Submenu>
            );
          })}
          <ContextMenu.Separator className={menuSeparatorClass} />
          <CheckItem label={t.picture.compare} checked={comparing} onChange={onCompare} problem={compareProblem && t.picture.reasons[compareProblem]} />
          <CheckItem label={t.picture.statistics} checked={statsShown} onChange={onStats} problem={null} />
          <ContextMenu.Item className={menuItemClass} onSelect={onOpenPanel}>{t.picture.allSettings}</ContextMenu.Item>
          <ContextMenu.Separator className={menuSeparatorClass} />
          <ContextMenu.Item className={menuItemClass} onSelect={onCopy}>{t.picture.copySettings}</ContextMenu.Item>
          <ContextMenu.Item className={menuItemClass} onSelect={onReset}>{t.picture.reset}</ContextMenu.Item>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}

function Submenu({ label, value, disabled, children }: { label: string; value?: string; disabled?: boolean; children: ReactNode }) {
  return (
    <ContextMenu.Sub>
      <ContextMenu.SubTrigger className={menuItemClass} disabled={disabled}>
        <span className="flex-1">{label}</span>
        {/* The space separates label and value for screen readers. */}
        {value && <>{" "}<span className="text-muted tabular-nums">{value}</span></>}
        <ChevronRight aria-hidden className="-mr-1 text-muted" />
      </ContextMenu.SubTrigger>
      <ContextMenu.Portal>
        <ContextMenu.SubContent className={`menu-sheet ${menuContentClass}`} collisionPadding={8} sideOffset={2}>
          {children}
        </ContextMenu.SubContent>
      </ContextMenu.Portal>
    </ContextMenu.Sub>
  );
}

function RadioItem({ value, disabled, children }: { value: string; disabled?: boolean; children: ReactNode }) {
  return (
    <ContextMenu.RadioItem value={value} disabled={disabled} className={menuItemClass}>
      <ContextMenu.ItemIndicator className={menuIndicatorClass}><Check aria-hidden /></ContextMenu.ItemIndicator>
      {children}
    </ContextMenu.RadioItem>
  );
}

function PresetRadios({ label, presets, picture }: { label: string; presets: readonly EnhancePreset[]; picture: PictureControls }) {
  const { t, pictureText } = useLocale();
  return (
    <ContextMenu.RadioGroup
      value={picture.preset?.id ?? ""}
      onValueChange={(id) => {
        const preset = presets.find((candidate) => candidate.id === id);
        if (preset) picture.applyPreset(preset);
      }}
    >
      <ContextMenu.Label className={menuLabelClass}>{label}</ContextMenu.Label>
      {presets.map((preset) => (
        <RadioItem key={preset.id} value={preset.id}>
          <span className="flex-1">{pictureText.preset(preset).name}</span>
          {picture.changed && picture.preset?.id === preset.id && <span className="text-muted">{t.presets.changed}</span>}
        </RadioItem>
      ))}
    </ContextMenu.RadioGroup>
  );
}

function optionsFor(control: EnhanceControl, current: EnhanceValue): EnhanceValue[] {
  switch (control.type) {
    case "range":
      return rangeStops(control, Number(current));
    case "toggle":
      return [false, true];
    case "select":
      return control.options.map((option) => option.value as EnhanceValue);
  }
}

function ControlSubmenu({ control, picture }: { control: EnhanceControl; picture: PictureControls }) {
  const locale = useLocale();
  const { settings, capabilities, setValue } = picture;
  const current = settings[control.key];
  const values = optionsFor(control, current);
  return (
    <Submenu
      label={locale.pictureText.control(control.key).label}
      value={formatValue(control, current, locale)}
      disabled={disabledReason(control.key, settings, capabilities) !== null}
    >
      <ContextMenu.RadioGroup
        value={String(current)}
        onValueChange={(next) => {
          const value = values.find((candidate) => String(candidate) === next);
          if (value !== undefined) setValue(control.key, value);
        }}
      >
        {values.map((value) => (
          <RadioItem key={String(value)} value={String(value)}>{formatValue(control, value, locale)}</RadioItem>
        ))}
      </ContextMenu.RadioGroup>
    </Submenu>
  );
}

interface CheckItemProps {
  label: string;
  checked: boolean;
  onChange(checked: boolean): void;
  problem: string | null;
}

function CheckItem({ label, checked, onChange, problem }: CheckItemProps) {
  return (
    <ContextMenu.CheckboxItem className={menuItemClass} checked={checked} onCheckedChange={onChange} disabled={problem !== null}>
      <ContextMenu.ItemIndicator className={menuIndicatorClass}><Check aria-hidden /></ContextMenu.ItemIndicator>
      <span>
        {label}
        {problem && <span className="block text-xs">{problem}</span>}
      </span>
    </ContextMenu.CheckboxItem>
  );
}
