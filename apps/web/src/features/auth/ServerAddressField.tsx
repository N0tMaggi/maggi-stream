import { useMutation } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import type { Texts } from "../../i18n/en.ts";
import { useLocale } from "../../i18n/locale.ts";
import { AddressError, type ServerAddress } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { TextField } from "../../ui/TextField.tsx";

interface Props {
  address: ServerAddress;
  /** Reports whether a checked address is in place. */
  onChange(ready: boolean): void;
}

function addressMessage(error: Error, { serverAddress: { problems } }: Texts): string {
  return error instanceof AddressError ? problems[error.problem](error.address) : problems.unknown();
}

export function ServerAddressField({ address, onChange }: Props) {
  const { t } = useLocale();
  const [value, setValue] = useState(() => address.get() ?? "");
  const connect = useMutation({
    mutationFn: (next: string) => address.set(next),
    onSuccess: () => {
      // The platform may have completed what was typed.
      setValue(address.get() ?? "");
      onChange(true);
    },
  });
  const saved = value.trim() !== "" && value.trim() === address.get();

  const submit = (event: FormEvent) => {
    event.preventDefault();
    connect.mutate(value.trim());
  };

  return (
    <form onSubmit={submit} className="mb-5 border-b border-line pb-5">
      <div className="flex items-end gap-2">
        <TextField
          className="flex-1"
          label={t.serverAddress.label}
          inputMode="url"
          autoCapitalize="none"
          spellCheck={false}
          required
          placeholder="https://jellyfin.example.com"
          value={value}
          onChange={(event) => {
            setValue(event.target.value);
            onChange(event.target.value.trim() === address.get());
          }}
        />
        <Button type="submit" disabled={connect.isPending || saved} className="h-10">
          {saved ? t.serverAddress.connected : t.serverAddress.connect}
        </Button>
      </div>
      {connect.isError && (
        <p role="alert" className="mt-2 text-sm text-danger-text">
          {addressMessage(connect.error, t)}
        </p>
      )}
    </form>
  );
}
