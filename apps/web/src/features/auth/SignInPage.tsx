import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Navigate, useSearchParams } from "react-router";
import { LanguageSelect } from "../../i18n/LanguageSelect.tsx";
import { useLocale } from "../../i18n/locale.ts";
import { signInErrorMessage } from "../../lib/errors.ts";
import { usePlatform } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { TextField } from "../../ui/TextField.tsx";
import { ServerAddressField } from "./ServerAddressField.tsx";
import { safeReturnPath, sessionKey, sessionQuery, useConfig } from "./session.ts";

export function SignInPage() {
  const { t } = useLocale();
  const { api, serverAddress } = usePlatform();
  const queryClient = useQueryClient();
  const [params] = useSearchParams();
  const [connected, setConnected] = useState(() => !serverAddress || serverAddress.get() !== null);
  const session = useQuery({ ...sessionQuery(api), enabled: connected });
  const config = useConfig();

  const signIn = useMutation({
    mutationFn: (form: { username: string; password: string }) => api.login(form.username, form.password),
    onSuccess: (user) => {
      // Nothing cached for a previous account may be shown to the next one.
      queryClient.removeQueries({ queryKey: ["media"] });
      queryClient.setQueryData(sessionKey, user);
    },
  });

  if (session.data) return <Navigate to={safeReturnPath(params.get("next"))} replace />;

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    signIn.mutate({ username: String(form.get("username")).trim(), password: String(form.get("password")) });
  };

  const serverName = config.data?.serverName;
  return (
    <main className="grid min-h-dvh place-items-center p-6">
      <title>{`${t.signIn.title} - maggi-stream`}</title>
      <div className="w-full max-w-sm">
        <img src="/brand/maggi-logo-outline.webp" alt="" width={96} height={96} className="mx-auto size-24" />
        <h1 className="mt-5 text-center text-2xl font-semibold tracking-tight">
          {config.data?.productName ?? "maggi-stream"}
        </h1>
        <p className="mt-1.5 text-center text-sm text-muted">
          {serverName ? t.signIn.introFor(serverName) : t.signIn.intro}
        </p>
        <div className="mt-8 rounded-xl border border-line bg-surface p-6">
          {serverAddress && (
            <ServerAddressField
              address={serverAddress}
              onChange={(ready) => {
                setConnected(ready);
                if (ready) void queryClient.invalidateQueries({ queryKey: ["config"] });
              }}
            />
          )}
          <form onSubmit={submit} className="grid gap-4">
            <TextField label={t.signIn.username} name="username" autoComplete="username" autoCapitalize="none" required autoFocus />
            <TextField label={t.signIn.password} name="password" type="password" autoComplete="current-password" />
            {signIn.isError && (
              <p role="alert" className="text-sm text-danger-text">
                {signInErrorMessage(signIn.error, t)}
              </p>
            )}
            <Button type="submit" variant="primary" disabled={signIn.isPending || !connected} className="mt-1 h-10">
              {signIn.isPending ? t.signIn.submitting : t.signIn.submit}
            </Button>
          </form>
        </div>
        <LanguageSelect className="mx-auto mt-6 flex! w-fit" />
      </div>
    </main>
  );
}
