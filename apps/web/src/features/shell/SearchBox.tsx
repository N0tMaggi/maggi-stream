import { Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useLocation, useNavigate, useSearchParams } from "react-router";
import { useLocale } from "../../i18n/locale.ts";
import { fieldClass } from "../../ui/TextField.tsx";

const DELAY_MS = 300;

/** Searches while typing. The search page reads the term from the URL. */
export function SearchBox() {
  const { t } = useLocale();
  const navigate = useNavigate();
  const onSearchPage = useLocation().pathname === "/search";
  const [params] = useSearchParams();
  const term = onSearchPage ? (params.get("q") ?? "") : "";
  const [value, setValue] = useState(term);
  const [syncedTerm, setSyncedTerm] = useState(term);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  // The URL changed from outside, for example with the back button.
  if (term !== syncedTerm) {
    setSyncedTerm(term);
    if (term !== value.trim()) setValue(term);
  }

  useEffect(() => () => clearTimeout(timer.current), []);

  const search = (text: string) => {
    clearTimeout(timer.current);
    const query = text.trim();
    if (query || onSearchPage) {
      void navigate(query ? `/search?q=${encodeURIComponent(query)}` : "/search", { replace: onSearchPage });
    }
  };

  return (
    <form
      role="search"
      onSubmit={(event) => {
        event.preventDefault();
        search(value);
      }}
      className="relative w-full max-w-md"
    >
      <Search aria-hidden className="absolute top-2.5 left-3 size-4 text-muted" />
      <input
        type="search"
        aria-label={t.shell.searchTitles}
        placeholder={t.shell.searchTitles}
        value={value}
        onChange={(event) => {
          const text = event.target.value;
          setValue(text);
          clearTimeout(timer.current);
          timer.current = setTimeout(() => search(text), DELAY_MS);
        }}
        className={`${fieldClass} h-9! bg-surface pl-9`}
      />
    </form>
  );
}
