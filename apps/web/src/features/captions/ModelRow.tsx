import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocale } from "../../i18n/locale.ts";
import type { CaptionModel } from "../../platform/platform.ts";
import { Button } from "../../ui/Button.tsx";
import { useToast } from "../../ui/Toast.tsx";
import { Row } from "../settings/Row.tsx";
import { captionModelKey } from "./modelKey.ts";

/** Frees the space of the model again. */
export function ModelRow({ model }: { model: CaptionModel }) {
  const { t, format } = useLocale();
  const toast = useToast();
  const client = useQueryClient();
  const { data: installed = false } = useQuery({
    queryKey: captionModelKey, queryFn: () => model.isInstalled(), networkMode: "always", staleTime: 0,
  });
  const { mutate: remove, isPending } = useMutation({
    mutationFn: () => model.remove(),
    onError: () => toast(t.captions.notRemoved),
    onSettled: () => client.invalidateQueries({ queryKey: captionModelKey }),
    networkMode: "always",
  });
  return (
    <Row
      title={t.captions.setting}
      description={installed ? t.captions.installed(format.size(model.bytes)) : t.captions.notInstalled(format.size(model.bytes))}
    >
      {installed && <Button disabled={isPending} onClick={() => remove()}>{t.captions.remove}</Button>}
    </Row>
  );
}
